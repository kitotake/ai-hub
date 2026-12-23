// The voice controller against fake engines, fake timers, and the REAL transition table of the shared contract
// (`contract/companion/voice-transitions.json`): the rules are the core's, so they are read, not re-implemented.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import type { InputMode, VoiceEventWire, VoiceState, VoiceStep } from "../src/companion/contract.ts";
import type { ListenHandlers, ListenJob, SpeakOptions, SpeechJob, SpeechOutcome } from "../src/companion/speech.ts";
import {
  VOICE_MESSAGES,
  createVoiceController,
  type ControllerDeps,
  type VoiceView,
} from "../src/companion/voiceController.ts";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
type Row = { state: string; event: string; mode: string; may_start: boolean | string; outcome: string; next?: string; actions?: string[] };
const rows: Row[] = JSON.parse(readFileSync(join(root, "contract/companion/voice-transitions.json"), "utf8")).rows;

function stepFromContract(state: VoiceState, event: VoiceEventWire, mode: InputMode, mayStart: boolean): VoiceStep | null {
  const row = rows.find(
    (r) =>
      r.state === state &&
      r.event === event &&
      (r.mode === "any" || r.mode === mode) &&
      (r.may_start === "any" || r.may_start === mayStart),
  );
  if (!row) throw `Unknown voice event: ${event}`;
  return row.outcome === "moved" ? ({ next: row.next, actions: row.actions } as VoiceStep) : null;
}

type FakeListen = ListenJob & { handlers: ListenHandlers; finishCalls: number; aborted: boolean };
type FakeSpeech = SpeechJob & { chunks: readonly string[]; options: SpeakOptions; cancelled: boolean; complete(outcome?: SpeechOutcome): void };

interface HarnessOptions {
  mode?: InputMode;
  mayStart?: boolean;
  noRecognition?: boolean;
  reply?: (transcript: string) => Promise<string>;
  speakable?: (text: string) => Promise<{ chunks: string[]; truncated: boolean }>;
  slowStep?: boolean;
  /** A reading engine that ignores `cancel` and reports its end later. */
  stubbornCancel?: boolean;
}

function harness(options: HarnessOptions = {}) {
  const listens: FakeListen[] = [];
  const speeches: FakeSpeech[] = [];
  const timers = new Map<number, { callback: () => void; ms: number }>();
  const views: VoiceView[] = [];
  const stepLog: string[] = [];
  const replies: string[] = [];
  const listenLanguages: string[] = [];
  let timerSeq = 1;
  let mode: InputMode = options.mode ?? "push_to_talk";

  const deps: ControllerDeps = {
    options: () => ({
      mode,
      mayStart: options.mayStart ?? true,
      language: "fr-FR",
      speak: { voiceId: "voix-1", language: "fr-FR", ratePercent: 110, pitchPercent: 100, volumePercent: 90 },
    }),
    step: async (state, event, m, may) => {
      stepLog.push(`${state} <- ${event}`);
      if (options.slowStep) for (let i = 0; i < 5; i += 1) await Promise.resolve();
      return stepFromContract(state, event, m, may);
    },
    speakable: options.speakable ?? (async (text) => ({ chunks: text.split("\n").filter(Boolean), truncated: false })),
    reply:
      options.reply ??
      (async (transcript) => {
        replies.push(transcript);
        return `Réponse à : ${transcript}`;
      }),
    listen: (language, handlers) => {
      listenLanguages.push(language);
      if (options.noRecognition) return null;
      const job: FakeListen = {
        handlers,
        finishCalls: 0,
        aborted: false,
        finish() {
          job.finishCalls += 1;
        },
        abort() {
          job.aborted = true;
        },
      };
      listens.push(job);
      return job;
    },
    speak: (chunks, speakOptions) => {
      let resolve: (outcome: SpeechOutcome) => void = () => {};
      const done = new Promise<SpeechOutcome>((r) => {
        resolve = r;
      });
      const job: FakeSpeech = {
        chunks,
        options: speakOptions,
        cancelled: false,
        done,
        cancel() {
          job.cancelled = true;
          if (!options.stubbornCancel) resolve("cancelled");
        },
        complete(outcome = "finished") {
          resolve(outcome);
        },
      };
      speeches.push(job);
      return job;
    },
    timeouts: { silenceMs: 8000, utteranceMs: 60000, idleMs: 300000 },
    setTimer: (callback, ms) => {
      const id = timerSeq++;
      timers.set(id, { callback, ms });
      return id;
    },
    clearTimer: (id) => {
      timers.delete(id as number);
    },
    describeError: (error) => `ERR:${String(error)}`,
    onChange: (view) => views.push(view),
  };

  const controller = createVoiceController(deps);
  // Engine callbacks and follow-up events travel through microtasks: let them all run.
  const settle = async () => {
    for (let i = 0; i < 3; i += 1) {
      await new Promise((resolve) => setImmediate(resolve));
      await controller.idle();
    }
  };
  const send = async (event: VoiceEventWire) => {
    await controller.dispatch(event);
    await settle();
  };
  const fire = async (ms: number) => {
    const entry = [...timers.entries()].find(([, timer]) => timer.ms === ms);
    assert.ok(entry, `aucun minuteur de ${ms} ms armé (armés : ${[...timers.values()].map((t) => t.ms)})`);
    timers.delete(entry[0]);
    entry[1].callback();
    await settle();
  };
  return {
    controller,
    listens,
    speeches,
    timers,
    views,
    stepLog,
    replies,
    listenLanguages,
    send,
    fire,
    settle,
    setMode: (next: InputMode) => {
      mode = next;
    },
    state: () => controller.view().state,
    timerDurations: () => [...timers.values()].map((t) => t.ms).sort((a, b) => a - b),
  };
}

/** Plays a push-to-talk turn up to the moment the companion starts reading. */
async function reachSpeaking(h: ReturnType<typeof harness>, said = "Salut") {
  await h.send("user.start_voice");
  await h.send("user.start_listening");
  h.listens.at(-1)!.handlers.onTranscript(said);
  await h.settle();
}

test("a push-to-talk turn, from opening to the end of the reading", async () => {
  const h = harness();
  await h.send("user.start_voice");
  assert.equal(h.state(), "ready");
  assert.equal(h.listens.length, 0, "le micro n'est pas ouvert à l'ouverture");
  assert.deepEqual(h.timerDurations(), [300000], "seule l'expiration pour inactivité est armée");

  await h.send("user.start_listening");
  assert.equal(h.state(), "listening");
  assert.equal(h.listens.length, 1);
  assert.deepEqual(h.listenLanguages, ["fr-FR"]);
  assert.deepEqual(h.timerDurations(), [8000]);

  h.listens[0].handlers.onSpeechStart();
  assert.deepEqual(h.timerDurations(), [60000], "la parole a commencé : plus de silence, mais une limite de durée");

  await h.send("user.stop_listening");
  assert.equal(h.state(), "transcribing");
  assert.equal(h.listens[0].finishCalls, 1);
  assert.equal(h.listens[0].aborted, false);

  h.listens[0].handlers.onTranscript("Salut toi");
  await h.settle();
  assert.deepEqual(h.replies, ["Salut toi"]);
  assert.equal(h.state(), "speaking");
  assert.deepEqual(h.controller.view().transcript, "Salut toi");
  assert.equal(h.controller.view().reply, "Réponse à : Salut toi");
  assert.equal(h.speeches.length, 1);
  assert.deepEqual(h.speeches[0].chunks, ["Réponse à : Salut toi"]);
  assert.deepEqual(h.speeches[0].options.voiceId, "voix-1");
  assert.equal(h.speeches[0].options.ratePercent, 110);

  h.speeches[0].complete();
  await h.settle();
  assert.equal(h.state(), "ready");
  assert.equal(h.listens.length, 1, "en appuyer-pour-parler, rien ne rouvre le micro");
  assert.deepEqual(h.timerDurations(), [300000]);

  await h.send("user.end_voice");
  assert.equal(h.state(), "off");
  assert.deepEqual(h.controller.view(), { state: "off", transcript: "", reply: "", message: null });
  assert.equal(h.timers.size, 0);
});

test("the microphone never opens without the user, and a failure is never retried", async () => {
  const h = harness();
  await h.send("user.start_voice");
  // Tout ce que le système ou l'assistante peuvent dire, depuis le repos : le micro reste fermé.
  for (const event of [
    "assistant.reply_ready",
    "system.transcript_ready",
    "system.speech_finished",
    "system.silence_timeout",
    "system.permission_denied",
    "system.engine_failed",
  ] as VoiceEventWire[]) {
    await h.send(event);
    assert.equal(h.state(), "ready", event);
    assert.equal(h.listens.length, 0, event);
  }
  await h.send("user.start_listening");
  assert.equal(h.listens.length, 1);

  // Une panne ferme le micro et rend la main : aucune relance automatique, même en mains libres.
  h.setMode("hands_free");
  h.listens[0].handlers.onFailure();
  await h.settle();
  assert.equal(h.state(), "ready");
  assert.equal(h.listens[0].aborted, true);
  assert.equal(h.listens.length, 1);
  assert.equal(h.controller.view().message, VOICE_MESSAGES.micFailed);
});

test("a reply that arrives after the user interrupted is neither shown nor read", async () => {
  let release: (text: string) => void = () => {};
  const h = harness({ reply: () => new Promise<string>((resolve) => (release = resolve)) });
  await reachSpeaking(h, "Dis-moi");
  assert.equal(h.state(), "thinking");

  await h.send("user.interrupt");
  assert.equal(h.state(), "ready");
  release("Trop tard");
  await h.settle();
  assert.equal(h.state(), "ready");
  assert.equal(h.controller.view().reply, "");
  assert.equal(h.speeches.length, 0);
});

test("an error from the reply is explained and hands control back", async () => {
  const h = harness({ reply: () => Promise.reject("AI access is not configured yet.") });
  await reachSpeaking(h);
  assert.equal(h.state(), "ready");
  assert.equal(h.controller.view().message, "ERR:AI access is not configured yet.");
  assert.equal(h.speeches.length, 0);
  assert.equal(h.listens.length, 1);
});

test("talking over the companion cuts the reading and reopens the microphone", async () => {
  const h = harness();
  await reachSpeaking(h);
  assert.equal(h.state(), "speaking");
  await h.send("user.start_listening");
  assert.equal(h.speeches[0].cancelled, true);
  assert.equal(h.state(), "listening");
  assert.equal(h.listens.length, 2);
  // La lecture annulée ne rapporte rien : l'état ne bouge pas tout seul.
  await h.settle();
  assert.equal(h.state(), "listening");
});

test("the interrupt button stops the reading and gives the turn back", async () => {
  const h = harness();
  await reachSpeaking(h);
  await h.send("user.interrupt");
  assert.equal(h.state(), "ready");
  assert.equal(h.speeches[0].cancelled, true);
  assert.equal(h.listens.length, 1);
});

test("hands-free: the microphone reopens after each reading, a silence closes it, then the conversation expires", async () => {
  const h = harness({ mode: "hands_free" });
  await h.send("user.start_voice");
  assert.equal(h.state(), "listening", "le mode mains libres ouvre le micro à l'ouverture voulue par l'utilisateur");
  assert.equal(h.listens.length, 1);

  h.listens[0].handlers.onTranscript("Bonjour");
  await h.settle();
  assert.equal(h.state(), "speaking");
  assert.equal(h.listens[0].finishCalls, 1);

  h.speeches[0].complete();
  await h.settle();
  assert.equal(h.state(), "listening", "la lecture est finie : le micro se rouvre");
  assert.equal(h.listens.length, 2);

  // Personne ne parle : le micro se referme et on attend l'utilisateur.
  await h.fire(8000);
  assert.equal(h.state(), "ready");
  assert.equal(h.listens[1].aborted, true);
  assert.equal(h.listens.length, 2, "pas de boucle d'écoute");
  assert.equal(h.controller.view().message, VOICE_MESSAGES.silence);

  await h.fire(300000);
  assert.equal(h.state(), "off");
  assert.equal(h.controller.view().message, VOICE_MESSAGES.idle);
  assert.equal(h.timers.size, 0);
});

test("the length limit of a turn sends what was said so far", async () => {
  const h = harness();
  await h.send("user.start_voice");
  await h.send("user.start_listening");
  h.listens[0].handlers.onSpeechStart();
  await h.fire(60000);
  assert.equal(h.state(), "transcribing");
  assert.equal(h.listens[0].finishCalls, 1);
  assert.equal(h.listens[0].aborted, false);
});

test("sending without having said anything does not leave the controller waiting", async () => {
  const h = harness();
  await h.send("user.start_voice");
  await h.send("user.start_listening");
  await h.send("user.stop_listening");
  assert.equal(h.state(), "transcribing");
  // Le moteur dit « aucune parole » alors que le micro est déjà fermé : c'est une transcription vide.
  h.listens[0].handlers.onSilence();
  await h.settle();
  assert.equal(h.state(), "ready");
  assert.equal(h.controller.view().message, VOICE_MESSAGES.heardNothing);
  assert.equal(h.replies.length, 0);
});

test("a transcription that never comes is given up after a silence-long wait", async () => {
  const h = harness();
  await h.send("user.start_voice");
  await h.send("user.start_listening");
  await h.send("user.stop_listening");
  assert.deepEqual(h.timerDurations(), [8000]);
  await h.fire(8000);
  assert.equal(h.state(), "ready");
});

test("a silence while listening closes the microphone", async () => {
  const h = harness();
  await h.send("user.start_voice");
  await h.send("user.start_listening");
  h.listens[0].handlers.onSilence();
  await h.settle();
  assert.equal(h.state(), "ready");
  assert.equal(h.listens[0].aborted, true);
  assert.equal(h.controller.view().message, VOICE_MESSAGES.silence);
});

test("a refused microphone, an absent recognizer and a failed reading all hand control back with a message", async () => {
  const denied = harness();
  await denied.send("user.start_voice");
  await denied.send("user.start_listening");
  denied.listens[0].handlers.onDenied();
  await denied.settle();
  assert.equal(denied.state(), "ready");
  assert.equal(denied.controller.view().message, VOICE_MESSAGES.denied);

  const absent = harness({ noRecognition: true });
  await absent.send("user.start_voice");
  await absent.send("user.start_listening");
  assert.equal(absent.state(), "ready");
  assert.equal(absent.controller.view().message, VOICE_MESSAGES.noRecognition);

  const broken = harness();
  await reachSpeaking(broken);
  broken.speeches[0].complete("failed");
  await broken.settle();
  assert.equal(broken.state(), "ready");
  assert.equal(broken.controller.view().message, VOICE_MESSAGES.speechFailed);
});

test("an empty reading goes straight to the end of the turn", async () => {
  const h = harness({ speakable: async () => ({ chunks: [], truncated: false }) });
  await reachSpeaking(h);
  assert.equal(h.state(), "ready");
  assert.equal(h.speeches.length, 0);
});

test("quitting during the reading or the listening closes everything", async () => {
  const speaking = harness();
  await reachSpeaking(speaking);
  await speaking.send("user.end_voice");
  assert.equal(speaking.state(), "off");
  assert.equal(speaking.speeches[0].cancelled, true);
  assert.equal(speaking.timers.size, 0);

  const listening = harness();
  await listening.send("user.start_voice");
  await listening.send("user.start_listening");
  await listening.send("user.end_voice");
  assert.equal(listening.state(), "off");
  assert.equal(listening.listens[0].aborted, true);
  assert.equal(listening.timers.size, 0);
});

test("disposing closes the microphone and the reading, and ignores what the engines say afterwards", async () => {
  const listening = harness();
  await listening.send("user.start_voice");
  await listening.send("user.start_listening");
  const before = listening.views.length;
  listening.controller.dispose();
  assert.equal(listening.listens[0].aborted, true);
  assert.equal(listening.timers.size, 0);
  listening.listens[0].handlers.onTranscript("trop tard");
  await listening.settle();
  assert.equal(listening.views.length, before, "rien n'est publié après la fermeture");
  assert.equal(listening.replies.length, 0);

  const speaking = harness();
  await reachSpeaking(speaking);
  speaking.controller.dispose();
  assert.equal(speaking.speeches[0].cancelled, true);
});

test("events are handled one at a time, in order, even when the core answers slowly", async () => {
  const h = harness({ slowStep: true });
  await Promise.all([h.controller.dispatch("user.start_voice"), h.controller.dispatch("user.start_listening")]);
  await h.settle();
  assert.deepEqual(h.stepLog.slice(0, 2), ["off <- user.start_voice", "ready <- user.start_listening"]);
  assert.equal(h.state(), "listening");
  assert.equal(h.listens.length, 1);
});

test("the conversation does not open when the core says it may not", async () => {
  const h = harness({ mayStart: false });
  await h.send("user.start_voice");
  assert.equal(h.state(), "off");
  assert.equal(h.listens.length, 0);
  assert.equal(h.timers.size, 0);
});

test("an error from the core is explained and changes nothing", async () => {
  const h = harness();
  await h.send("user.start_voice");
  // « user.dance » n'existe pas : le natif répond par une erreur, l'état reste celui d'avant.
  await h.send("user.dance" as VoiceEventWire);
  assert.equal(h.state(), "ready");
  assert.match(h.controller.view().message ?? "", /^ERR:Unknown voice event: user\.dance$/);
});

test("a late transcript after an interruption is not shown", async () => {
  const h = harness();
  await h.send("user.start_voice");
  await h.send("user.start_listening");
  await h.send("user.interrupt");
  h.listens[0].handlers.onTranscript("fantôme");
  await h.settle();
  assert.equal(h.state(), "ready");
  assert.equal(h.controller.view().transcript, "");
  assert.equal(h.replies.length, 0);
});

test("the message of a failure disappears as soon as the user acts again", async () => {
  const h = harness({ reply: () => Promise.reject("boom") });
  await reachSpeaking(h);
  assert.match(h.controller.view().message ?? "", /boom/);
  await h.send("user.start_listening");
  assert.equal(h.controller.view().message, null);
});

test("a reading prepared after an interruption is never started", async () => {
  let release: (value: { chunks: string[]; truncated: boolean }) => void = () => {};
  const h = harness({ speakable: () => new Promise((resolve) => (release = resolve)) });
  await reachSpeaking(h);
  assert.equal(h.state(), "speaking");
  await h.send("user.interrupt");
  assert.equal(h.state(), "ready");
  release({ chunks: ["trop tard"], truncated: false });
  await h.settle();
  assert.equal(h.speeches.length, 0);
  assert.equal(h.state(), "ready");
});

test("a failure while preparing the reading is explained and hands control back", async () => {
  const h = harness({ speakable: () => Promise.reject("no engine") });
  await reachSpeaking(h);
  assert.equal(h.state(), "ready");
  assert.equal(h.controller.view().message, "ERR:no engine");
  assert.equal(h.speeches.length, 0);
});

test("quitting while the transcription is pending aborts the recognizer, so it stops processing the audio", async () => {
  const h = harness();
  await h.send("user.start_voice");
  await h.send("user.start_listening");
  await h.send("user.stop_listening");
  assert.equal(h.state(), "transcribing");
  assert.equal(h.listens[0].aborted, false);
  await h.send("user.end_voice");
  assert.equal(h.state(), "off");
  assert.equal(h.listens[0].aborted, true);
  assert.equal(h.timers.size, 0);
});

test("a reading that was cancelled but still reports its end cannot end the next one", async () => {
  const h = harness({ stubbornCancel: true });
  await reachSpeaking(h, "Un"); // première lecture
  await h.send("user.start_listening"); // on lui parle par-dessus : elle est annulée, mais son moteur n'en dit rien
  assert.equal(h.speeches[0].cancelled, true);
  h.listens[1].handlers.onTranscript("Deux");
  await h.settle();
  assert.equal(h.state(), "speaking");
  assert.equal(h.speeches.length, 2);

  h.speeches[0].complete("finished"); // l'ancienne lecture rapporte enfin sa fin
  await h.settle();
  assert.equal(h.state(), "speaking", "la lecture en cours n'est pas coupée par la fin d'une lecture annulée");
  assert.equal(h.speeches[1].cancelled, false);

  h.speeches[1].complete();
  await h.settle();
  assert.equal(h.state(), "ready");
});

test("a note given with an accepted event is shown, and dropped with an ignored one", async () => {
  const h = harness();
  await h.send("user.start_voice");
  await h.send("user.start_listening");
  await h.controller.dispatch("user.interrupt", VOICE_MESSAGES.hidden);
  await h.settle();
  assert.equal(h.state(), "ready");
  assert.equal(h.controller.view().message, VOICE_MESSAGES.hidden);
  assert.equal(h.listens[0].aborted, true);
  // Déjà au repos : « interrupt » est ignoré, sa note ne s'affiche pas.
  await h.send("user.start_listening");
  await h.send("user.stop_listening");
  await h.controller.dispatch("user.start_voice", "note perdue");
  await h.settle();
  assert.notEqual(h.controller.view().message, "note perdue");
});
