import { useEffect, useMemo, useRef, useState } from "react";
import { companionApi } from "../companion/api";
import { LIMITS, type VoiceChoice, type VoiceDescriptor, type VoiceSettings } from "../companion/contract";
import { CONVERSATION_LANGUAGE, speak, type SpeechJob } from "../companion/speech";
import { useSpeechCapabilities } from "../companion/useVoice";

interface Props {
  /** The companion's name, for the sample sentence. */
  name: string;
  /** What is saved on this device. */
  saved: VoiceSettings;
  busy: boolean;
  /** Saves; resolves `true` when it worked (the parent shows the error otherwise). */
  onSave: (next: VoiceSettings) => Promise<boolean>;
}

const isFrench = (voice: VoiceDescriptor) =>
  voice.language.toLowerCase().replace("_", "-").split("-")[0] === "fr";

const voiceLabel = (voice: VoiceDescriptor) =>
  [
    voice.language ? `${voice.name} (${voice.language})` : voice.name,
    voice.processing === "cloud" ? "en ligne" : null,
    voice.quality === "enhanced" ? "haute qualité" : null,
  ]
    .filter(Boolean)
    .join(" · ");

function describeChoice(choice: VoiceChoice | null | undefined, voices: VoiceDescriptor[]): string {
  if (choice === undefined) return "Recherche de la voix…";
  if (choice === null) {
    return "Aucune voix disponible pour le français : installe-en une dans les paramètres de ton système.";
  }
  const label = voices.find((voice) => voice.id === choice.voice_id)?.name ?? choice.voice_id;
  if (choice.basis === "fallback") return `Ta voix précédente n’est plus disponible : ${label} la remplace.`;
  return choice.basis === "saved" ? `Voix utilisée : ${label}.` : `Voix choisie automatiquement : ${label}.`;
}

interface SliderProps {
  label: string;
  value: number;
  min: number;
  max: number;
  onChange: (value: number) => void;
}
function Slider({ label, value, min, max, onChange }: SliderProps) {
  return (
    <label>
      <span className="voice-slider-head">
        {label}
        <output>{value} %</output>
      </span>
      <input
        type="range"
        min={min}
        max={max}
        step={5}
        value={value}
        aria-valuetext={`${value} %`}
        onChange={(event) => onChange(Number(event.target.value))}
      />
    </label>
  );
}

export function VoiceSettingsSection({ name, saved, busy, onSave }: Props) {
  const capabilities = useSpeechCapabilities();
  const [draft, setDraft] = useState(saved);
  const [choice, setChoice] = useState<VoiceChoice | null | undefined>(undefined);
  const [previewing, setPreviewing] = useState(false);
  const preview = useRef<SpeechJob | null>(null);

  useEffect(() => {
    setDraft(saved);
  }, [saved]);
  useEffect(() => () => preview.current?.cancel(), []);

  // The core picks the voice (saved, automatic or replacement); the screen only shows what it decided.
  useEffect(() => {
    let current = true;
    companionApi
      .chooseVoice(draft, capabilities, CONVERSATION_LANGUAGE)
      .then((picked) => current && setChoice(picked))
      .catch(() => current && setChoice(null));
    return () => {
      current = false;
    };
  }, [draft, capabilities]);

  const acknowledged = saved.acknowledged_notice === LIMITS.voice_notice_version;
  const dirty = JSON.stringify(draft) !== JSON.stringify(saved);
  const voices = useMemo(
    () => [...capabilities.voices].sort((a, b) => a.name.localeCompare(b.name, "fr")),
    [capabilities.voices],
  );
  const french = voices.filter(isFrench);
  const others = voices.filter((voice) => !isFrench(voice));
  const option = (voice: VoiceDescriptor) => (
    <option key={voice.id} value={voice.id} disabled={voice.processing === "cloud" && !draft.allow_cloud}>
      {voiceLabel(voice)}
    </option>
  );

  const togglePreview = () => {
    if (previewing) {
      preview.current?.cancel();
      return;
    }
    const sample = name.trim() ? `Bonjour, je suis ${name.trim()}. Voici ma voix.` : "Bonjour, voici ma voix.";
    const job = speak([sample], {
      voiceId: choice?.voice_id ?? null,
      language: CONVERSATION_LANGUAGE,
      ratePercent: draft.rate_percent,
      pitchPercent: draft.pitch_percent,
      volumePercent: draft.volume_percent,
    });
    preview.current = job;
    setPreviewing(true);
    void job.done.then(() => {
      if (preview.current === job) {
        preview.current = null;
        setPreviewing(false);
      }
    });
  };

  return (
    <section aria-labelledby="voice-title" className="voice">
      <h2 id="voice-title">Voix</h2>

      {!acknowledged ? (
        <div className="voice-notice" role="note">
          <h3>Avant d’utiliser la voix</h3>
          <ul>
            <li>Tu parles à une intelligence artificielle, et sa voix est synthétique.</li>
            <li>
              Le micro ne s’ouvre que lorsque tu le demandes, et un témoin le montre. AI Hub ne conserve aucun
              enregistrement.
            </li>
            <li>
              Par défaut, la voix reste sur cet appareil. Les services en ligne ne sont utilisés que si tu les
              autorises plus bas : ce que tu dis, ou le texte lu, peut alors être traité par un service tiers.
            </li>
          </ul>
          <button
            type="button"
            disabled={busy}
            onClick={() => void onSave({ ...draft, acknowledged_notice: LIMITS.voice_notice_version })}
          >
            J’ai compris
          </button>
        </div>
      ) : (
        <>
          <p className="hint">
            Lecture à voix haute :{" "}
            {capabilities.speech_output
              ? `disponible (${capabilities.voices.length} voix)`
              : "non disponible dans cette fenêtre"}
            . Reconnaissance vocale :{" "}
            {capabilities.speech_input === null
              ? "non disponible dans cette fenêtre pour l’instant"
              : "disponible, par le service en ligne du navigateur"}
            .
          </p>

          <label>
            Voix
            <select
              value={draft.voice_id ?? ""}
              disabled={!capabilities.speech_output}
              onChange={(event) => setDraft({ ...draft, voice_id: event.target.value || null })}
            >
              <option value="">Automatique (la meilleure pour le français)</option>
              {french.length > 0 && <optgroup label="Français">{french.map(option)}</optgroup>}
              {others.length > 0 && <optgroup label="Autres langues">{others.map(option)}</optgroup>}
            </select>
          </label>
          <p className="hint">{describeChoice(choice, capabilities.voices)}</p>
          <div className="voice-buttons">
            <button type="button" disabled={!capabilities.speech_output || choice == null} onClick={togglePreview}>
              {previewing ? "Arrêter" : "Écouter un exemple"}
            </button>
          </div>

          <Slider
            label="Vitesse"
            value={draft.rate_percent}
            min={LIMITS.voice_rate_min_percent}
            max={LIMITS.voice_rate_max_percent}
            onChange={(rate_percent) => setDraft({ ...draft, rate_percent })}
          />
          <Slider
            label="Hauteur"
            value={draft.pitch_percent}
            min={LIMITS.voice_pitch_min_percent}
            max={LIMITS.voice_pitch_max_percent}
            onChange={(pitch_percent) => setDraft({ ...draft, pitch_percent })}
          />
          <Slider
            label="Volume"
            value={draft.volume_percent}
            min={LIMITS.voice_volume_min_percent}
            max={LIMITS.voice_volume_max_percent}
            onChange={(volume_percent) => setDraft({ ...draft, volume_percent })}
          />

          <label className="check">
            <input
              type="checkbox"
              checked={draft.read_replies_aloud}
              onChange={(event) => setDraft({ ...draft, read_replies_aloud: event.target.checked })}
            />
            Lire à voix haute les réponses dans la discussion écrite
          </label>

          <fieldset className="voice-modes">
            <legend>Prise de parole</legend>
            <label className="voice-choice">
              <input
                type="radio"
                name="voice-mode"
                checked={draft.input_mode === "push_to_talk"}
                onChange={() => setDraft({ ...draft, input_mode: "push_to_talk" })}
              />
              <span>
                Appuyer pour parler
                <small>Tu touches le micro pour parler, puis pour envoyer. Recommandé.</small>
              </span>
            </label>
            <label className="voice-choice">
              <input
                type="radio"
                name="voice-mode"
                checked={draft.input_mode === "hands_free"}
                onChange={() => setDraft({ ...draft, input_mode: "hands_free" })}
              />
              <span>
                Mains libres
                <small>
                  Le micro se rouvre après chaque réponse, tant que la conversation vocale est ouverte. Il se referme
                  après {LIMITS.voice_silence_timeout_secs} secondes de silence.
                </small>
              </span>
            </label>
          </fieldset>

          <label className="check">
            <input
              type="checkbox"
              checked={draft.allow_cloud}
              onChange={(event) => setDraft({ ...draft, allow_cloud: event.target.checked })}
            />
            Autoriser les services en ligne
          </label>
          <p className="hint">
            La reconnaissance vocale de cette fenêtre passe par un service en ligne : sans cette autorisation, tu peux
            choisir une voix et l’écouter, mais pas lui parler. Les voix « en ligne » envoient aussi le texte lu à un
            service tiers.
          </p>

          <div className="voice-buttons">
            <button type="button" disabled={!dirty || busy} onClick={() => void onSave(draft)}>
              Enregistrer la voix
            </button>
          </div>
        </>
      )}
    </section>
  );
}
