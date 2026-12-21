// Platform adapter for speech: reads aloud and listens through the Web Speech API of the web view.
//
// This file only talks to the engines. It decides nothing: which voice is used, whether a conversation may start,
// and what follows each event are decided by `ai-companion-core` and reached through `src/api.ts`.
import type { VoiceCapabilities, VoiceDescriptor } from "./contract";

/**
 * Language of the conversations. The interface only exists in French; derive it from the application's language
 * the day it is translated.
 */
export const CONVERSATION_LANGUAGE = "fr-FR";

// Speech recognition is missing from lib.dom: describe only what is used.
interface RecognitionAlternativeLike {
  readonly transcript: string;
}
interface RecognitionResultLike {
  readonly isFinal: boolean;
  readonly length: number;
  readonly [index: number]: RecognitionAlternativeLike;
}
interface RecognitionEventLike {
  readonly results: { readonly length: number; readonly [index: number]: RecognitionResultLike };
}
interface RecognitionErrorLike {
  readonly error: string;
}
interface RecognitionLike {
  lang: string;
  continuous: boolean;
  interimResults: boolean;
  maxAlternatives: number;
  onspeechstart: (() => void) | null;
  onresult: ((event: RecognitionEventLike) => void) | null;
  onerror: ((event: RecognitionErrorLike) => void) | null;
  onend: (() => void) | null;
  start(): void;
  stop(): void;
  abort(): void;
}
type RecognitionConstructor = new () => RecognitionLike;

function recognitionConstructor(): RecognitionConstructor | null {
  const scope = globalThis as unknown as {
    SpeechRecognition?: RecognitionConstructor;
    webkitSpeechRecognition?: RecognitionConstructor;
  };
  return scope.SpeechRecognition ?? scope.webkitSpeechRecognition ?? null;
}

function synthesis(): SpeechSynthesis | null {
  return typeof globalThis.speechSynthesis === "undefined" ? null : globalThis.speechSynthesis;
}

const ENHANCED_NAME = /natural|neural|enhanced|premium/i;

function describe(voice: SpeechSynthesisVoice): VoiceDescriptor {
  return {
    id: voice.voiceURI,
    name: voice.name,
    language: voice.lang,
    // A voice that is not local sends the text to read to an online service.
    processing: voice.localService ? "on_device" : "cloud",
    quality: ENHANCED_NAME.test(voice.name) ? "enhanced" : "standard",
  };
}

/** What this web view can do. The browser's recognition goes through an online service: never presented as local. */
export function readCapabilities(): VoiceCapabilities {
  const synth = synthesis();
  return {
    speech_output: synth !== null && typeof SpeechSynthesisUtterance !== "undefined",
    speech_input: recognitionConstructor() === null ? null : "cloud",
    voices: synth === null ? [] : synth.getVoices().map(describe),
  };
}

/** Voices often load after the page does: the listener is called when the list changes. Returns the unsubscribe. */
export function onVoicesChanged(listener: () => void): () => void {
  const synth = synthesis();
  if (synth === null) return () => {};
  synth.addEventListener("voiceschanged", listener);
  return () => synth.removeEventListener("voiceschanged", listener);
}

export interface SpeakOptions {
  /** The platform's identifier of the voice; `null`: the engine's default. */
  voiceId: string | null;
  language: string;
  ratePercent: number;
  pitchPercent: number;
  volumePercent: number;
}
export type SpeechOutcome = "finished" | "cancelled" | "failed";
export interface SpeechJob {
  /** Stops reading. Does nothing once the job is over, so it can never cut a later job short. */
  cancel(): void;
  done: Promise<SpeechOutcome>;
}

/** Reads the chunks aloud, one utterance after the other, so that stopping is immediate and exact. */
export function speak(chunks: readonly string[], options: SpeakOptions): SpeechJob {
  const synth = synthesis();
  if (synth === null) return { cancel: () => {}, done: Promise.resolve("failed") };

  const voice =
    options.voiceId === null ? undefined : synth.getVoices().find((candidate) => candidate.voiceURI === options.voiceId);
  let settled = false;
  let cancelled = false;
  let finish: (outcome: SpeechOutcome) => void = () => {};
  const done = new Promise<SpeechOutcome>((resolve) => {
    finish = (outcome) => {
      settled = true;
      resolve(outcome);
    };
  });

  let index = 0;
  const next = () => {
    if (settled) return;
    if (cancelled) return finish("cancelled");
    if (index >= chunks.length) return finish("finished");
    const utterance = new SpeechSynthesisUtterance(chunks[index]);
    index += 1;
    if (voice) utterance.voice = voice;
    utterance.lang = voice?.lang ?? options.language;
    utterance.rate = options.ratePercent / 100;
    utterance.pitch = options.pitchPercent / 100;
    utterance.volume = options.volumePercent / 100;
    utterance.onend = next;
    utterance.onerror = (event) => {
      const interrupted = event.error === "interrupted" || event.error === "canceled";
      finish(cancelled || interrupted ? "cancelled" : "failed");
    };
    synth.speak(utterance);
  };

  synth.cancel(); // starts from an empty queue
  next();
  return {
    cancel: () => {
      if (settled) return;
      cancelled = true;
      synth.cancel();
      finish("cancelled");
    },
    done,
  };
}

export interface ListenHandlers {
  /** The first sound that looks like speech was detected. */
  onSpeechStart(): void;
  /** The final, non-empty transcript. */
  onTranscript(text: string): void;
  /** The engine stopped without recognising anything. */
  onEmpty(): void;
  /** The engine heard no speech at all. */
  onSilence(): void;
  /** The system refused access to the microphone. */
  onDenied(): void;
  onFailure(): void;
}
export interface ListenJob {
  /** Closes the microphone and delivers what was recognised. */
  finish(): void;
  /** Closes the microphone and drops what was recognised. */
  abort(): void;
}

/** Opens the microphone and starts recognising. `null`: this web view cannot recognise speech. */
export function listen(language: string, handlers: ListenHandlers): ListenJob | null {
  const Recognition = recognitionConstructor();
  if (Recognition === null) return null;

  const recognition = new Recognition();
  recognition.lang = language;
  recognition.continuous = false;
  recognition.interimResults = true;
  recognition.maxAlternatives = 1;

  let transcript = "";
  let heard = false;
  let settled = false;
  const settle = (outcome: () => void) => {
    if (settled) return;
    settled = true;
    outcome();
  };
  const heardSomething = () => {
    if (heard) return;
    heard = true;
    handlers.onSpeechStart();
  };

  recognition.onspeechstart = () => {
    if (!settled) heardSomething();
  };
  recognition.onresult = (event) => {
    if (settled) return;
    heardSomething();
    let finals = "";
    for (let i = 0; i < event.results.length; i += 1) {
      const result = event.results[i];
      if (result.isFinal && result.length > 0) finals += result[0].transcript;
    }
    transcript = finals;
  };
  recognition.onerror = (event) => {
    switch (event.error) {
      case "not-allowed":
      case "service-not-allowed":
        return settle(handlers.onDenied);
      case "no-speech":
        return settle(handlers.onSilence);
      case "aborted":
        return; // ours: already settled by `abort`
      default:
        return settle(handlers.onFailure);
    }
  };
  recognition.onend = () => {
    settle(() => {
      const text = transcript.trim();
      if (text === "") handlers.onEmpty();
      else handlers.onTranscript(text);
    });
  };

  try {
    recognition.start();
  } catch {
    settle(handlers.onFailure);
  }
  return {
    finish: () => {
      try {
        recognition.stop();
      } catch {
        /* already stopped */
      }
    },
    abort: () => {
      settled = true;
      try {
        recognition.abort();
      } catch {
        /* already stopped */
      }
    },
  };
}
