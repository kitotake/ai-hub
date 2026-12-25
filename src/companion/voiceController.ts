// Drives a voice conversation: sends events to the core, then does what the core says, and nothing else.
//
// The rules are not here. `ai-companion-core` decides, for each state and event, the next state and the actions
// (open or close the microphone, send the transcript, speak, stop speaking, end the session). This controller
//   * handles one event at a time, in order, so that two quick events never see the same state;
//   * performs the actions it is given, and keeps no state of its own about what is allowed;
//   * turns what the engines report (a transcript, a silence, an error, the end of a reading) into events;
//   * drops what no longer matters: a reply that arrives after the user interrupted is neither shown nor read.
//
// No React and no browser API here: the engines, the backend and the timers are injected, which is what lets the
// tests (`tests/voice-controller.test.ts`) play every scenario with fakes.
import type { InputMode, Speakable, VoiceEventWire, VoiceState, VoiceStep } from "./contract";
import type { ListenHandlers, ListenJob, SpeakOptions, SpeechJob } from "./speech";

export const VOICE_MESSAGES = {
  denied: "Le micro est bloqué : autorise-le dans les paramètres de confidentialité de ton système.",
  micFailed: "Le micro ou la reconnaissance vocale a rencontré un problème.",
  noRecognition: "La reconnaissance vocale n’est pas disponible dans cette fenêtre.",
  speechFailed: "La lecture à voix haute a échoué.",
  heardNothing: "Je n’ai rien entendu.",
  silence: "Je n’ai rien entendu : le micro s’est refermé.",
  idle: "Conversation vocale fermée après un moment sans activité.",
  hidden: "Le micro s’est coupé : la fenêtre n’est plus visible.",
} as const;

const EVENT_NOTES: Partial<Record<VoiceEventWire, string>> = {
  "system.transcript_empty": VOICE_MESSAGES.heardNothing,
  "system.silence_timeout": VOICE_MESSAGES.silence,
  "system.idle_timeout": VOICE_MESSAGES.idle,
};

export interface VoiceView {
  state: VoiceState;
  /** What the user said last. */
  transcript: string;
  /** What the companion answered last. */
  reply: string;
  message: string | null;
}

export interface ControllerOptions {
  mode: InputMode;
  /** The core allows a conversation to start (its readiness check passed). */
  mayStart: boolean;
  language: string;
  speak: SpeakOptions;
}

export interface ControllerDeps {
  /** Read each time it is needed: settings can change while the conversation is open. */
  options(): ControllerOptions;
  step(state: VoiceState, event: VoiceEventWire, mode: InputMode, mayStart: boolean): Promise<VoiceStep | null>;
  speakable(text: string): Promise<Speakable>;
  /** Answers what the user said. Rejects when it cannot. */
  reply(transcript: string): Promise<string>;
  listen(language: string, handlers: ListenHandlers): ListenJob | null;
  speak(chunks: readonly string[], options: SpeakOptions): SpeechJob;
  timeouts: { silenceMs: number; utteranceMs: number; idleMs: number };
  setTimer(callback: () => void, ms: number): unknown;
  clearTimer(id: unknown): void;
  /** A sentence for the user from an error of the backend. */
  describeError(error: unknown): string;
  onChange(view: VoiceView): void;
}

export interface VoiceController {
  /** `note`: a sentence to show with this event, when the core accepts it. */
  dispatch(event: VoiceEventWire, note?: string): Promise<void>;
  view(): VoiceView;
  /** Resolves when the events dispatched so far have been handled. Meant for tests. */
  idle(): Promise<void>;
  /** Closes the microphone and the reading, and ignores everything the engines say afterwards. */
  dispose(): void;
}

export function createVoiceController(deps: ControllerDeps): VoiceController {
  let state: VoiceState = "off";
  let transcript = "";
  let replyText = "";
  let message: string | null = null;
  let disposed = false;
  let queue: Promise<void> = Promise.resolve();
  const jobs: { listen: ListenJob | null; speech: SpeechJob | null } = { listen: null, speech: null };
  const timers: { silence?: unknown; utterance?: unknown; idle?: unknown } = {};

  const view = (): VoiceView => ({ state, transcript, reply: replyText, message });
  const publish = () => deps.onChange(view());

  const clearTimers = () => {
    for (const key of ["silence", "utterance", "idle"] as const) {
      if (timers[key] !== undefined) deps.clearTimer(timers[key]);
      timers[key] = undefined;
    }
  };
  const armTimers = () => {
    if (state === "listening") {
      timers.silence = deps.setTimer(() => void dispatch("system.silence_timeout"), deps.timeouts.silenceMs);
    } else if (state === "transcribing") {
      // Garde-fou : le moteur a eu autant de temps qu'un silence pour rendre sa transcription ; sinon on abandonne.
      timers.silence = deps.setTimer(() => void dispatch("system.transcript_empty"), deps.timeouts.silenceMs);
    } else if (state === "ready") {
      timers.idle = deps.setTimer(() => void dispatch("system.idle_timeout"), deps.timeouts.idleMs);
    }
  };

  const closeEngines = () => {
    jobs.listen?.abort();
    jobs.listen = null;
    jobs.speech?.cancel();
    jobs.speech = null;
  };

  function startCapture() {
    const job = deps.listen(deps.options().language, {
      onSpeechStart: () => {
        if (disposed || state !== "listening") return;
        if (timers.silence !== undefined) deps.clearTimer(timers.silence);
        timers.silence = undefined;
        timers.utterance ??= deps.setTimer(
          () => void dispatch("system.utterance_limit"),
          deps.timeouts.utteranceMs,
        );
      },
      onTranscript: (text) => {
        if (disposed || (state !== "listening" && state !== "transcribing")) return;
        transcript = text;
        publish();
        void dispatch("system.transcript_ready");
      },
      onEmpty: () => void dispatch("system.transcript_empty"),
      // « Aucune parole » après qu'on a déjà fermé le micro (l'utilisateur a envoyé sans rien dire) : le noyau ne
      // connaît pas de silence à ce stade, c'est simplement une transcription vide.
      onSilence: () =>
        void dispatch(state === "transcribing" ? "system.transcript_empty" : "system.silence_timeout"),
      onDenied: () => {
        message = VOICE_MESSAGES.denied;
        publish();
        void dispatch("system.permission_denied");
      },
      onFailure: () => {
        message = VOICE_MESSAGES.micFailed;
        publish();
        void dispatch("system.engine_failed");
      },
    });
    if (job === null) {
      message = VOICE_MESSAGES.noRecognition;
      publish();
      void dispatch("system.engine_failed");
      return;
    }
    jobs.listen = job;
  }

  async function sendTranscript(): Promise<void> {
    let answer: string;
    try {
      answer = await deps.reply(transcript);
    } catch (error) {
      if (disposed || state !== "thinking") return;
      message = deps.describeError(error);
      publish();
      return dispatch("system.engine_failed");
    }
    // The user interrupted or left meanwhile: the reply is neither shown nor read.
    if (disposed || state !== "thinking") return;
    replyText = answer;
    publish();
    return dispatch("assistant.reply_ready");
  }

  async function speakReply(): Promise<void> {
    let chunks: readonly string[];
    try {
      chunks = (await deps.speakable(replyText)).chunks;
    } catch (error) {
      if (disposed || state !== "speaking") return;
      message = deps.describeError(error);
      publish();
      return dispatch("system.engine_failed");
    }
    if (disposed || state !== "speaking") return; // interrupted while the text was being prepared
    if (chunks.length === 0) return dispatch("system.speech_finished");
    const job = deps.speak(chunks, deps.options().speak);
    jobs.speech = job;
    const outcome = await job.done;
    if (jobs.speech !== job || disposed) return; // cancelled by an action, or replaced
    jobs.speech = null;
    if (outcome === "finished") return dispatch("system.speech_finished");
    if (outcome === "failed") {
      message = VOICE_MESSAGES.speechFailed;
      publish();
      return dispatch("system.engine_failed");
    }
  }

  async function process(event: VoiceEventWire, note?: string): Promise<void> {
    if (disposed) return;
    const { mode, mayStart } = deps.options();
    let step: VoiceStep | null;
    try {
      step = await deps.step(state, event, mode, mayStart);
    } catch (error) {
      message = deps.describeError(error);
      publish();
      return;
    }
    if (disposed || step === null) return;

    if (event.startsWith("user.")) message = null;
    message = note ?? EVENT_NOTES[event] ?? message;
    state = step.next;
    clearTimers();
    armTimers();
    for (const action of step.actions) {
      switch (action) {
        case "start_capture":
          startCapture();
          break;
        case "finish_capture":
          jobs.listen?.finish();
          break;
        case "abort_capture":
          jobs.listen?.abort();
          jobs.listen = null;
          break;
        case "send_transcript":
          void sendTranscript();
          break;
        case "speak":
          void speakReply();
          break;
        case "stop_speaking":
          jobs.speech?.cancel();
          jobs.speech = null;
          break;
        case "end_session":
          closeEngines();
          clearTimers();
          transcript = "";
          replyText = "";
          break;
      }
    }
    publish();
  }

  function dispatch(event: VoiceEventWire, note?: string): Promise<void> {
    const run = queue.then(() => process(event, note));
    queue = run.catch(() => undefined);
    return run;
  }

  return {
    dispatch,
    view,
    idle: () => queue,
    dispose: () => {
      disposed = true;
      closeEngines();
      clearTimers();
    },
  };
}
