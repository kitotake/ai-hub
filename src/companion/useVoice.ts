import { useEffect, useRef, useState } from "react";
import { companionApi } from "./api";
import { LIMITS, type VoiceCapabilities, type VoiceEventWire, type VoiceSettings } from "./contract";
import { explainReplyError } from "./reply";
import { listen, onVoicesChanged, readCapabilities, speak } from "./speech";
import { VOICE_MESSAGES, createVoiceController, type VoiceController, type VoiceView } from "./voiceController";

/** What this web view can do with speech, kept up to date: voices often finish loading after the page does. */
export function useSpeechCapabilities(): VoiceCapabilities {
  const [capabilities, setCapabilities] = useState(readCapabilities);
  useEffect(() => onVoicesChanged(() => setCapabilities(readCapabilities())), []);
  return capabilities;
}

export interface ConversationOptions {
  settings: VoiceSettings;
  /** The voice the core chose for this conversation; `null`: the engine's default. */
  voiceId: string | null;
  language: string;
  /** The core allows a conversation to start. */
  mayStart: boolean;
  /** Answers what the user said. Rejects when it cannot. */
  reply: (transcript: string) => Promise<string>;
}

const OFF: VoiceView = { state: "off", transcript: "", reply: "", message: null };

export interface VoiceConversation {
  view: VoiceView;
  start(): void;
  /** Starts listening, or sends what was said when already listening. */
  toggleMic(): void;
  /** Cuts whatever is happening (listening, waiting, reading) and hands the turn back. */
  interrupt(): void;
  end(): void;
}

/** A voice conversation. The microphone and the reading are closed when the screen is left or hidden. */
export function useVoiceConversation(options: ConversationOptions): VoiceConversation {
  const [view, setView] = useState<VoiceView>(OFF);
  const optionsRef = useRef(options);
  useEffect(() => {
    optionsRef.current = options;
  });
  const controller = useRef<VoiceController | null>(null);

  useEffect(() => {
    const created = createVoiceController({
      options: () => {
        const { settings, voiceId, language, mayStart } = optionsRef.current;
        return {
          mode: settings.input_mode,
          mayStart,
          language,
          speak: {
            voiceId,
            language,
            ratePercent: settings.rate_percent,
            pitchPercent: settings.pitch_percent,
            volumePercent: settings.volume_percent,
          },
        };
      },
      step: (state, event, mode, mayStart) => companionApi.voiceStep(state, event, mode, mayStart),
      speakable: (text) => companionApi.speakable(text),
      reply: (transcript) => optionsRef.current.reply(transcript),
      listen,
      speak,
      timeouts: {
        silenceMs: LIMITS.voice_silence_timeout_secs * 1000,
        utteranceMs: LIMITS.voice_utterance_limit_secs * 1000,
        idleMs: LIMITS.voice_idle_timeout_secs * 1000,
      },
      setTimer: (callback, ms) => window.setTimeout(callback, ms),
      clearTimer: (id) => window.clearTimeout(id as number),
      describeError: explainReplyError,
      onChange: setView,
    });
    controller.current = created;

    // The microphone does not stay open behind the user's back: if the window is hidden while listening, it closes.
    const onVisibility = () => {
      if (document.visibilityState === "hidden" && created.view().state === "listening") {
        void created.dispatch("user.interrupt", VOICE_MESSAGES.hidden);
      }
    };
    document.addEventListener("visibilitychange", onVisibility);
    return () => {
      document.removeEventListener("visibilitychange", onVisibility);
      created.dispose();
      controller.current = null;
    };
  }, []);

  const send = (event: VoiceEventWire) => void controller.current?.dispatch(event);
  return {
    view,
    start: () => send("user.start_voice"),
    toggleMic: () => send(view.state === "listening" ? "user.stop_listening" : "user.start_listening"),
    interrupt: () => send("user.interrupt"),
    end: () => send("user.end_voice"),
  };
}
