import { useEffect, useState, type FormEvent } from "react";
import { companionApi } from "../api";
import type { CompanionOverview, CompanionSummary } from "../api-types";
import { AFFECTION_LEVELS, LIMITS, REPLY_LENGTHS, SPEAKING_STYLES, TRAITS, type CompanionProfile } from "../contract";
import { explain } from "../errors";
import { AFFECTION_LABEL, LENGTH_LABEL, STYLE_LABEL, TRAIT_LABEL } from "../labels";
import { defaultProfile } from "./CreateCompanion";
import { PersonalityPicker } from "./PersonalityPicker";
import { TagInput } from "./TagInput";

interface Props {
  companion: CompanionSummary;
  overview: CompanionOverview;
  onSaved: () => Promise<void>;
}

export function ProfileView({ companion, overview, onSaved }: Props) {
  const [draft, setDraft] = useState<CompanionProfile | null>(null);
  const [saved, setSaved] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    let alive = true;
    companionApi
      .state(companion.id)
      .then((data) => alive && setDraft(data.profile ?? defaultProfile("", "friend")))
      .catch((e) => alive && setError(explain(e)));
    return () => {
      alive = false;
    };
  }, [companion.id]);

  if (!draft) {
    return <p className="cp-muted">{error ?? "Chargement du profil…"}</p>;
  }

  const set = (patch: Partial<CompanionProfile>) => {
    setDraft({ ...draft, ...patch });
    setSaved(false);
  };

  const save = async (event: FormEvent) => {
    event.preventDefault();
    setBusy(true);
    setError(null);
    try {
      await companionApi.saveProfile(companion.id, { ...draft, backstory: draft.backstory?.trim() ? draft.backstory.trim() : null });
      setSaved(true);
      await onSaved();
    } catch (e) {
      setError(explain(e));
    } finally {
      setBusy(false);
    }
  };

  const toggleTrait = (trait: (typeof TRAITS)[number]) => {
    const has = draft.traits.includes(trait);
    if (!has && draft.traits.length >= LIMITS.traits) return;
    set({ traits: has ? draft.traits.filter((t) => t !== trait) : [...draft.traits, trait] });
  };

  const maxAffection = AFFECTION_LEVELS.indexOf(overview.max_affection);

  return (
    <form className="cp-form cp-profile" onSubmit={(e) => void save(e)}>
      <label className="cp-field">
        <span>Prénom</span>
        <input value={draft.name} maxLength={LIMITS.name_chars} onChange={(e) => set({ name: e.target.value })} autoComplete="off" />
      </label>

      <div className="cp-field">
        <span>Personnalité</span>
        <PersonalityPicker value={draft.relationship} allowed={overview.allowed_relationships} onChange={(relationship) => set({ relationship })} />
      </div>

      <fieldset className="cp-field">
        <legend>
          Traits de caractère <small>({draft.traits.length}/{LIMITS.traits})</small>
        </legend>
        <div className="cp-toggles">
          {TRAITS.map((t) => {
            const on = draft.traits.includes(t);
            return (
              <button key={t} type="button" className={on ? "toggle on" : "toggle"} aria-pressed={on} disabled={!on && draft.traits.length >= LIMITS.traits} onClick={() => toggleTrait(t)}>
                {TRAIT_LABEL[t]}
              </button>
            );
          })}
        </div>
      </fieldset>

      <fieldset className="cp-field">
        <legend>Attachement</legend>
        <div className="cp-segments" role="radiogroup" aria-label="Niveau d'attachement">
          {AFFECTION_LEVELS.map((level, index) => {
            const open = index <= maxAffection;
            return (
              <label key={level} className={`${draft.affection === level ? "on" : ""}${open ? "" : " locked"}`} title={open ? undefined : "Réservé aux adultes : l'âge n'est pas vérifié."}>
                <input type="radio" name="affection" value={level} checked={draft.affection === level} disabled={!open} onChange={() => set({ affection: level })} />
                {AFFECTION_LABEL[level]}
              </label>
            );
          })}
        </div>
        {maxAffection < AFFECTION_LEVELS.length - 1 && <small className="cp-muted">Le niveau le plus élevé est réservé aux adultes : l'âge n'est pas vérifié, il reste fermé.</small>}
      </fieldset>

      <div className="cp-row">
        <label className="cp-field">
          <span>Manière de parler</span>
          <select value={draft.style} onChange={(e) => set({ style: e.target.value as CompanionProfile["style"] })}>
            {SPEAKING_STYLES.map((s) => (
              <option key={s} value={s}>
                {STYLE_LABEL[s]}
              </option>
            ))}
          </select>
        </label>
        <label className="cp-field">
          <span>Longueur des réponses</span>
          <select value={draft.conversation.reply_length} onChange={(e) => set({ conversation: { ...draft.conversation, reply_length: e.target.value as CompanionProfile["conversation"]["reply_length"] } })}>
            {REPLY_LENGTHS.map((l) => (
              <option key={l} value={l}>
                {LENGTH_LABEL[l]}
              </option>
            ))}
          </select>
        </label>
      </div>

      <label className="cp-check">
        <input type="checkbox" checked={draft.conversation.use_emoji} onChange={(e) => set({ conversation: { ...draft.conversation, use_emoji: e.target.checked } })} />
        Autoriser les émojis
      </label>

      <label className="cp-field">
        <span>
          Son histoire <small>({(draft.backstory ?? "").length}/{LIMITS.backstory_chars})</small>
        </span>
        <textarea rows={3} value={draft.backstory ?? ""} maxLength={LIMITS.backstory_chars} placeholder="Facultatif : qui est-elle, d'où vient-elle ?" onChange={(e) => set({ backstory: e.target.value })} />
      </label>

      <TagInput label="Surnoms qu'elle vous donne" values={draft.nicknames} max={LIMITS.nicknames} maxChars={LIMITS.nickname_chars} placeholder="Ajouter un surnom, puis Entrée" onChange={(nicknames) => set({ nicknames })} />
      <TagInput label="Centres d'intérêt" values={draft.interests} max={LIMITS.interests} maxChars={LIMITS.interest_chars} placeholder="Ajouter un centre d'intérêt, puis Entrée" onChange={(interests) => set({ interests })} />

      {error && (
        <p className="cp-banner bad" role="alert">
          {error}
        </p>
      )}
      {saved && (
        <p className="cp-banner ok" role="status">
          Profil enregistré.
        </p>
      )}
      <div className="cp-actions">
        <button type="submit" className="primary" disabled={busy || !draft.name.trim()}>
          Enregistrer le profil
        </button>
      </div>
    </form>
  );
}
