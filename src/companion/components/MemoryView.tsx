import { useEffect, useState, type FormEvent } from "react";
import { companionApi } from "../api";
import { LIMITS, MEMORY_KINDS, type MemoryItem, type MemoryKind, type MemoryState } from "../contract";
import { explain } from "../errors";
import { MEMORY_KIND_LABEL } from "../labels";

export function MemoryView({ companionId, name }: { companionId: string; name: string | null }) {
  const [memory, setMemory] = useState<MemoryState | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [kind, setKind] = useState<MemoryKind>("preference");
  const [text, setText] = useState("");
  const [confirmClear, setConfirmClear] = useState(false);

  useEffect(() => {
    let alive = true;
    companionApi
      .state(companionId)
      .then((d) => alive && setMemory(d.memory))
      .catch((e) => alive && setError(explain(e)));
    return () => {
      alive = false;
    };
  }, [companionId]);

  if (!memory) return <p className="cp-muted">{error ?? "Chargement de la mémoire…"}</p>;

  const apply = (result: MemoryState | MemoryItem[]) =>
    setMemory((current) => (Array.isArray(result) ? (current ? { ...current, items: result } : current) : result));

  const run = async (action: () => Promise<MemoryState | MemoryItem[]>) => {
    setError(null);
    try {
      apply(await action());
    } catch (e) {
      setError(explain(e));
    }
  };

  /** Switches show their new position at once; the backend's answer confirms it, an error puts it back. */
  const optimistic = async (patch: (m: MemoryState) => MemoryState, action: () => Promise<MemoryState>) => {
    const previous = memory;
    setMemory(patch(memory));
    setError(null);
    try {
      apply(await action());
    } catch (e) {
      setMemory(previous);
      setError(explain(e));
    }
  };

  const allowed = MEMORY_KINDS.filter((k) => memory.settings.allowed_kinds.includes(k));
  const effectiveKind = allowed.includes(kind) ? kind : allowed[0];

  const add = async (event: FormEvent) => {
    event.preventDefault();
    if (!text.trim() || !effectiveKind) return;
    await run(() => companionApi.addMemory(companionId, effectiveKind, text));
    setText("");
  };

  return (
    <div className="cp-memory">
      <label className="cp-switch">
        <input type="checkbox" role="switch" checked={memory.settings.enabled} onChange={(e) => {
            const enabled = e.target.checked;
            void optimistic((m) => ({ ...m, settings: { ...m.settings, enabled } }), () => companionApi.setMemoryEnabled(companionId, enabled));
          }}
        />
        <span>Utiliser la mémoire dans les conversations</span>
      </label>
      <p className="cp-muted">
        {memory.settings.enabled
          ? `Les souvenirs ci-dessous, dans les catégories autorisées, sont ajoutés à chaque message envoyé au fournisseur d'IA pour que ${name ?? "votre compagnon"} s'en souvienne.`
          : "La mémoire est désactivée : aucun souvenir n'est envoyé au fournisseur d'IA. Vos souvenirs restent enregistrés sur cet ordinateur."}
      </p>

      <fieldset className="cp-field">
        <legend>Catégories autorisées</legend>
        <div className="cp-toggles">
          {MEMORY_KINDS.map((k) => {
            const on = memory.settings.allowed_kinds.includes(k);
            return (
              <button key={k} type="button" className={on ? "toggle on" : "toggle"} aria-pressed={on} onClick={() =>
                  void optimistic(
                    (m) => ({ ...m, settings: { ...m.settings, allowed_kinds: on ? m.settings.allowed_kinds.filter((x) => x !== k) : [...m.settings.allowed_kinds, k] } }),
                    () => companionApi.setMemoryKindAllowed(companionId, k, !on),
                  )
                }
              >
                {MEMORY_KIND_LABEL[k]}
              </button>
            );
          })}
        </div>
      </fieldset>

      <form className="cp-add" onSubmit={(e) => void add(e)}>
        <label className="cp-sr" htmlFor="cp-mem-kind">
          Catégorie du souvenir
        </label>
        <select id="cp-mem-kind" value={effectiveKind} onChange={(e) => setKind(e.target.value as MemoryKind)} disabled={allowed.length === 0}>
          {allowed.map((k) => (
            <option key={k} value={k}>
              {MEMORY_KIND_LABEL[k]}
            </option>
          ))}
        </select>
        <label className="cp-sr" htmlFor="cp-mem-text">
          Nouveau souvenir
        </label>
        <input id="cp-mem-text" value={text} maxLength={LIMITS.memory_text_chars} placeholder="Ce que votre compagnon doit retenir…" onChange={(e) => setText(e.target.value)} />
        <button type="submit" disabled={!text.trim() || !effectiveKind || !memory.settings.enabled}>
          Ajouter
        </button>
      </form>

      {error && (
        <p className="cp-banner bad" role="alert">
          {error}
        </p>
      )}

      {memory.items.length === 0 ? (
        <p className="cp-muted">Aucun souvenir pour l'instant.</p>
      ) : (
        <ul className="cp-memories" aria-label="Souvenirs">
          {memory.items.map((item) => (
            <li key={`${item.id}-${item.updated_at}`}>
              <span className="cp-kind">{MEMORY_KIND_LABEL[item.kind]}</span>
              <input
                defaultValue={item.text}
                maxLength={LIMITS.memory_text_chars}
                aria-label={`Souvenir (${MEMORY_KIND_LABEL[item.kind]}) : ${item.text}`}
                onBlur={(e) => e.target.value.trim() !== item.text && void run(() => companionApi.updateMemory(companionId, item.id, e.target.value))}
                onKeyDown={(e) => e.key === "Enter" && (e.target as HTMLInputElement).blur()}
              />
              <button type="button" className="danger" aria-label={`Supprimer le souvenir : ${item.text}`} onClick={() => void run(() => companionApi.deleteMemory(companionId, item.id))}>
                Supprimer
              </button>
            </li>
          ))}
        </ul>
      )}

      {memory.items.length > 0 &&
        (confirmClear ? (
          <p className="cp-confirm">
            Effacer les {memory.items.length} souvenirs ?{" "}
            <button type="button" className="danger" onClick={() => void run(() => companionApi.clearMemory(companionId)).then(() => setConfirmClear(false))}>
              Oui, tout effacer
            </button>{" "}
            <button type="button" onClick={() => setConfirmClear(false)}>
              Non
            </button>
          </p>
        ) : (
          <button type="button" className="danger" onClick={() => setConfirmClear(true)}>
            Effacer tous les souvenirs
          </button>
        ))}
    </div>
  );
}
