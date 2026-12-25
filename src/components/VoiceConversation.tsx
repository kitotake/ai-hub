import { useEffect, useState } from "react";
import { companionApi } from "../companion/api";
import type { VoiceBlock, VoiceChoice, VoiceSettings, VoiceState } from "../companion/contract";
import { CONVERSATION_LANGUAGE } from "../companion/speech";
import { useSpeechCapabilities, useVoiceConversation } from "../companion/useVoice";

interface Props {
  companionId: string;
  /** The companion's name. */
  name: string;
  settings: VoiceSettings;
  onOpenSettings: () => void;
}

/** Why a conversation cannot start, in the user's words, and whether the voice settings can fix it. */
const BLOCKS: Record<VoiceBlock, { text: string; settings: boolean }> = {
  notice_not_acknowledged: { text: "Lis d’abord l’information sur la voix, dans les réglages.", settings: true },
  call_in_progress: { text: "Un appel est en cours : termine-le avant de lancer une conversation vocale.", settings: false },
  no_speech_output: { text: "Cet appareil ne sait pas lire à voix haute.", settings: false },
  no_speech_input: {
    text: "La reconnaissance vocale n’est pas disponible dans cette fenêtre pour l’instant. Tu peux déjà choisir la voix de ton compagnon.",
    settings: true,
  },
  cloud_not_allowed: {
    text: "La reconnaissance vocale passe ici par un service en ligne. Autorise-le dans les réglages de la voix pour l’utiliser.",
    settings: true,
  },
  no_voice: { text: "Aucune voix disponible pour le français. Installe-en une dans les paramètres de ton système.", settings: false },
};

const STATUS: Record<VoiceState, string> = {
  off: "",
  ready: "Prête. Touche le micro pour parler.",
  listening: "Je t’écoute…",
  transcribing: "Je termine d’écouter…",
  thinking: "Je réfléchis…",
  speaking: "Je parle…",
};

export function VoiceConversation({ companionId, name, settings, onOpenSettings }: Props) {
  const capabilities = useSpeechCapabilities();
  const [choice, setChoice] = useState<VoiceChoice | null>(null);
  // `undefined`: the core has not answered yet; `null`: a conversation may start.
  const [block, setBlock] = useState<VoiceBlock | null | undefined>(undefined);
  const [failed, setFailed] = useState(false);

  // The core decides which voice and whether a conversation may start; this panel only shows it.
  useEffect(() => {
    let current = true;
    setFailed(false);
    Promise.all([
      companionApi.chooseVoice(settings, capabilities, CONVERSATION_LANGUAGE),
      // No call exists in the application yet: the calls phase will provide this value.
      companionApi.voiceReadiness(settings, capabilities, CONVERSATION_LANGUAGE, false),
    ])
      .then(([picked, blocked]) => {
        if (!current) return;
        setChoice(picked);
        setBlock(blocked);
      })
      .catch(() => current && setFailed(true));
    return () => {
      current = false;
    };
  }, [settings, capabilities]);

  const conversation = useVoiceConversation({
    settings,
    voiceId: choice?.voice_id ?? null,
    language: CONVERSATION_LANGUAGE,
    mayStart: block === null,
    reply: (transcript) => companionApi.companionReply(companionId, transcript, true),
  });
  const { view } = conversation;
  const open = view.state !== "off";
  const listening = view.state === "listening";
  const working = view.state === "transcribing" || view.state === "thinking";
  const blocked = block ? BLOCKS[block] : null;

  return (
    <section className="voice-panel" aria-labelledby="voice-panel-title">
      <h3 id="voice-panel-title">Conversation vocale</h3>

      {!open && blocked && (
        <>
          <p className="voice-message">{blocked.text}</p>
          {blocked.settings && (
            <div className="voice-buttons">
              <button type="button" onClick={onOpenSettings}>
                Ouvrir les réglages de la voix
              </button>
            </div>
          )}
        </>
      )}
      {!open && failed && <p className="voice-message">Impossible de vérifier la voix pour le moment.</p>}
      {!open && !blocked && (
        <div className="voice-buttons">
          <button type="button" disabled={block !== null} onClick={conversation.start}>
            Démarrer la conversation vocale
          </button>
        </div>
      )}

      {open && (
        <>
          <p className="voice-status" role="status">
            {STATUS[view.state]}
          </p>
          <p className="voice-mic" data-open={listening}>
            <span className="voice-dot" aria-hidden="true" />
            {listening ? "Micro ouvert" : "Micro fermé"}
          </p>
          <div className="voice-buttons">
            <button type="button" disabled={working} onClick={conversation.toggleMic}>
              {listening ? "Envoyer" : "Parler"}
            </button>
            {view.state !== "ready" && (
              <button type="button" onClick={conversation.interrupt}>
                {view.state === "speaking" ? "Interrompre" : "Annuler"}
              </button>
            )}
            <button type="button" onClick={conversation.end}>
              Quitter
            </button>
          </div>
          {view.transcript && (
            <p className="voice-line">
              <b>Toi</b>
              {view.transcript}
            </p>
          )}
          {view.reply && (
            <p className="voice-line">
              <b>{name.trim() || "Ton compagnon"}</b>
              {view.reply}
            </p>
          )}
        </>
      )}
      {view.message && (
        <p role="alert" className="voice-message">
          {view.message}
        </p>
      )}
    </section>
  );
}
