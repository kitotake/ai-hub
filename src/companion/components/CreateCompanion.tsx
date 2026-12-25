import { useState, type FormEvent } from "react";
import type { CompanionOverview } from "../api-types";
import { LIMITS, type CompanionProfile, type Relationship } from "../contract";
import { explain } from "../errors";
import { PersonalityPicker } from "./PersonalityPicker";

export function defaultProfile(name: string, relationship: Relationship): CompanionProfile {
  return {
    name,
    backstory: null,
    relationship,
    traits: [],
    affection: "low",
    style: "warm",
    nicknames: [],
    interests: [],
    conversation: { reply_length: "medium", use_emoji: false },
  };
}

interface Props {
  overview: CompanionOverview;
  onCreate: (profile: CompanionProfile) => Promise<void>;
  onCancel?: () => void;
}

/** Name and personality: the two choices that make a companion. Everything else is in the Profil tab. */
export function CreateCompanion({ overview, onCreate, onCancel }: Props) {
  const [name, setName] = useState("");
  const [relationship, setRelationship] = useState<Relationship>("friend");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const submit = async (event: FormEvent) => {
    event.preventDefault();
    if (busy || !name.trim()) return;
    setBusy(true);
    setError(null);
    try {
      await onCreate(defaultProfile(name.trim(), relationship));
    } catch (e) {
      setError(explain(e));
      setBusy(false);
    }
  };

  return (
    <form className="cp-form" onSubmit={(e) => void submit(e)}>
      <label className="cp-field">
        <span>Son prénom</span>
        <input value={name} maxLength={LIMITS.name_chars} onChange={(e) => setName(e.target.value)} autoFocus autoComplete="off" />
      </label>
      <div className="cp-field">
        <span id="cp-personality-title">Sa personnalité</span>
        <PersonalityPicker value={relationship} allowed={overview.allowed_relationships} onChange={setRelationship} />
      </div>
      {error && (
        <p className="cp-banner bad" role="alert">
          {error}
        </p>
      )}
      <div className="cp-actions">
        {onCancel && (
          <button type="button" onClick={onCancel}>
            Annuler
          </button>
        )}
        <button type="submit" className="primary" disabled={busy || !name.trim()}>
          Créer ce compagnon
        </button>
      </div>
    </form>
  );
}
