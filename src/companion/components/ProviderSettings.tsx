import { useEffect, useState, type FormEvent } from "react";
import { companionApi } from "../api";
import type { CompanionOverview, CompanionSummary, ConnectionTest, ProviderView } from "../api-types";
import { explain, explainFailure } from "../errors";
import { displayName, hostOf } from "../labels";

interface Props {
  companion: CompanionSummary;
  providers: ProviderView[];
  overview: CompanionOverview;
  onChanged: () => Promise<void>;
}

const PRESETS = [
  { id: "openai", label: "OpenAI", base_url: "https://api.openai.com/v1", model: "", hint: "Une clé d'API OpenAI est nécessaire." },
  { id: "ollama", label: "Ollama", base_url: "http://localhost:11434/v1", model: "llama3.2", hint: "Modèle local : aucune clé, rien ne quitte cet ordinateur." },
];

export function ProviderSettings({ companion, providers, overview, onChanged }: Props) {
  const bound = providers.find((p) => p.id === companion.provider_id) ?? null;
  const [selected, setSelected] = useState<string>(bound?.id ?? providers[0]?.id ?? "new");
  const current = selected === "new" ? null : (providers.find((p) => p.id === selected) ?? null);

  const [label, setLabel] = useState(current?.label ?? "");
  const [baseUrl, setBaseUrl] = useState(current?.base_url ?? "");
  const [model, setModel] = useState(current?.model ?? "");
  const [key, setKey] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [test, setTest] = useState<ConnectionTest | null>(null);
  const [testing, setTesting] = useState(false);
  const [confirmDelete, setConfirmDelete] = useState(false);
  const [hint, setHint] = useState<string | null>(null);

  // Seul le choix d'un autre profil recharge le formulaire : une sauvegarde ne doit pas effacer ce qui est tapé.
  const currentId = current?.id ?? null;
  useEffect(() => {
    const p = providers.find((x) => x.id === currentId) ?? null;
    setLabel(p?.label ?? "");
    setBaseUrl(p?.base_url ?? "");
    setModel(p?.model ?? "");
    setKey("");
    setError(null);
    setNotice(null);
    setTest(null);
    setConfirmDelete(false);
    setHint(null);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [selected]);

  const act = async (action: () => Promise<void>) => {
    setError(null);
    setNotice(null);
    try {
      await action();
    } catch (e) {
      setError(explain(e));
    }
  };

  const save = (event: FormEvent) => {
    event.preventDefault();
    void act(async () => {
      const saved = await companionApi.saveProvider({ id: current?.id ?? null, label, base_url: baseUrl, model });
      if (key.trim()) {
        await companionApi.setProviderKey(saved.id, key);
        setKey("");
      }
      if (selected === "new" || !companion.provider_id) await companionApi.bindProvider(companion.id, saved.id);
      setSelected(saved.id);
      await onChanged();
      setNotice("Fournisseur enregistré.");
    });
  };

  const runTest = async () => {
    if (!current) return;
    setTesting(true);
    setTest(null);
    await act(async () => setTest(await companionApi.testProvider(current.id)));
    setTesting(false);
  };

  const host = current ? hostOf(current.base_url) : null;

  return (
    <div className="cp-provider">
      <p className="cp-muted">
        {displayName(companion.name)} répond grâce à une IA que vous choisissez. Vos conversations et vos souvenirs restent sur cet ordinateur ; seuls les messages que vous envoyez partent
        vers ce fournisseur.
      </p>

      <label className="cp-field">
        <span>Fournisseur de {displayName(companion.name)}</span>
        <select value={selected} onChange={(e) => setSelected(e.target.value)}>
          {providers.map((p) => (
            <option key={p.id} value={p.id}>
              {p.label}
              {p.id === companion.provider_id ? " (utilisé)" : ""}
            </option>
          ))}
          <option value="new">Nouveau fournisseur…</option>
        </select>
      </label>

      {current && current.id !== companion.provider_id && (
        <p className="cp-confirm">
          Ce fournisseur n'est pas utilisé par {displayName(companion.name)}.{" "}
          <button type="button" className="primary" onClick={() => void act(async () => { await companionApi.bindProvider(companion.id, current.id); await onChanged(); })}>
            L'utiliser pour {displayName(companion.name)}
          </button>
        </p>
      )}
      {current && current.id === companion.provider_id && (
        <p>
          <button type="button" onClick={() => void act(async () => { await companionApi.bindProvider(companion.id, null); await onChanged(); })}>
            Ne plus utiliser pour {displayName(companion.name)}
          </button>
        </p>
      )}

      {selected === "new" && (
        <div className="cp-presets" role="group" aria-label="Préréglages">
          {PRESETS.map((preset) => (
            <button
              key={preset.id}
              type="button"
              onClick={() => {
                setLabel(preset.label);
                setBaseUrl(preset.base_url);
                setModel(preset.model);
                setHint(preset.hint);
              }}
            >
              {preset.label}
            </button>
          ))}
        </div>
      )}
      {hint && <p className="cp-muted">{hint}</p>}

      <form className="cp-form" onSubmit={save}>
        <label className="cp-field">
          <span>Nom</span>
          <input value={label} maxLength={40} onChange={(e) => setLabel(e.target.value)} autoComplete="off" />
        </label>
        <label className="cp-field">
          <span>Adresse de l'API</span>
          <input value={baseUrl} onChange={(e) => setBaseUrl(e.target.value)} placeholder="https://api.openai.com/v1" spellCheck={false} autoComplete="off" />
          <small className="cp-muted">API compatible OpenAI. Le HTTP en clair n'est accepté que vers cet ordinateur (localhost).</small>
        </label>
        <label className="cp-field">
          <span>Modèle</span>
          <input value={model} onChange={(e) => setModel(e.target.value)} placeholder="par exemple llama3.2" spellCheck={false} autoComplete="off" />
        </label>

        {overview.secret_store ? (
          <div className="cp-field">
            <label htmlFor="cp-key">Clé d'API</label>
            <input
              id="cp-key"
              type="password"
              value={key}
              onChange={(e) => setKey(e.target.value)}
              autoComplete="off"
              spellCheck={false}
              placeholder={current?.has_key ? "Une clé est enregistrée : saisissez-en une pour la remplacer" : "Facultative pour un modèle local (Ollama)"}
            />
            {current?.has_key ? (
              <small className="cp-muted">
                Clé enregistrée dans le Gestionnaire d'identification de Windows, jamais dans un fichier de l'application.{" "}
                <button type="button" className="link danger" onClick={() => void act(async () => { await companionApi.clearProviderKey(current.id); await onChanged(); setNotice("Clé supprimée."); })}>
                  Supprimer la clé
                </button>
              </small>
            ) : (
              <small className="cp-muted">Elle sera rangée dans le Gestionnaire d'identification de Windows, jamais dans un fichier de l'application.</small>
            )}
          </div>
        ) : (
          <p className="cp-banner warn">Les clés d'API ne peuvent être enregistrées que sous Windows. Un modèle local (Ollama) fonctionne sans clé.</p>
        )}

        {error && (
          <p className="cp-banner bad" role="alert">
            {error}
          </p>
        )}
        {notice && (
          <p className="cp-banner ok" role="status">
            {notice}
          </p>
        )}
        <div className="cp-actions">
          <button type="submit" className="primary" disabled={!label.trim() || !baseUrl.trim() || !model.trim()}>
            Enregistrer
          </button>
        </div>
      </form>

      {current && host && (
        <section className="cp-block" aria-label="Consentement et test">
          <h3>Envoi vers {host}</h3>
          {current.consent_valid ? (
            <p>
              Vous avez autorisé l'envoi de vos messages vers {host}.{" "}
              <button type="button" onClick={() => void act(async () => { await companionApi.revokeConsent(current.id); await onChanged(); })}>
                Retirer mon consentement
              </button>
            </p>
          ) : (
            <p>
              Rien n'est envoyé tant que vous n'avez pas autorisé cet hôte.{" "}
              <button type="button" className="primary" onClick={() => void act(async () => { await companionApi.grantConsent(current.id); await onChanged(); })}>
                J'autorise l'envoi vers {host}
              </button>
            </p>
          )}
          <button type="button" disabled={!current.consent_valid || testing} onClick={() => void runTest()}>
            {testing ? "Test en cours…" : "Tester la connexion"}
          </button>
          {test && (
            <p className={`cp-banner ${test.ok ? "ok" : "bad"}`} role="status">
              {test.ok ? `Connexion réussie (${test.latency_ms} ms).` : explainFailure(test.failure, test.retry_after, test.detail)}
            </p>
          )}
        </section>
      )}

      {current && (
        <section className="cp-block danger-zone">
          {confirmDelete ? (
            <p className="cp-confirm">
              Supprimer « {current.label} » ? Les compagnons qui l'utilisent seront déliés et sa clé sera effacée.{" "}
              <button type="button" className="danger" onClick={() => void act(async () => { await companionApi.deleteProvider(current.id); setSelected("new"); await onChanged(); })}>
                Oui, supprimer ce fournisseur
              </button>{" "}
              <button type="button" onClick={() => setConfirmDelete(false)}>
                Non
              </button>
            </p>
          ) : (
            <button type="button" className="danger" onClick={() => setConfirmDelete(true)}>
              Supprimer ce fournisseur
            </button>
          )}
        </section>
      )}
    </div>
  );
}
