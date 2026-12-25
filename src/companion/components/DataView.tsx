import { useEffect, useState } from "react";
import { companionApi } from "../api";
import type { CompanionSummary, DeletionPreview, DeletionReport } from "../api-types";
import { explain } from "../errors";
import { displayName } from "../labels";
import { Dialog } from "./Dialog";

interface Props {
  companion: CompanionSummary;
  onHistoryCleared: () => void;
  onDeleted: (report: DeletionReport) => void;
}

const WIPE = "SUPPRIMER";

export function DataView({ companion, onHistoryCleared, onDeleted }: Props) {
  const [confirmHistory, setConfirmHistory] = useState(false);
  const [message, setMessage] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [dialog, setDialog] = useState<"companion" | "all" | null>(null);

  const clearHistory = async () => {
    setError(null);
    try {
      const n = await companionApi.clearHistory(companion.id);
      setMessage(n === 0 ? "Il n'y avait aucune conversation." : `${n} conversation${n > 1 ? "s" : ""} effacée${n > 1 ? "s" : ""}.`);
      setConfirmHistory(false);
      onHistoryCleared();
    } catch (e) {
      setError(explain(e));
    }
  };

  return (
    <div className="cp-data">
      <section className="cp-block">
        <h3>Historique</h3>
        <p className="cp-muted">Efface toutes les conversations de {displayName(companion.name)}. Son profil et ses souvenirs sont conservés.</p>
        {confirmHistory ? (
          <p className="cp-confirm">
            Effacer tout l'historique ?{" "}
            <button type="button" className="danger" onClick={() => void clearHistory()}>
              Oui, effacer l'historique
            </button>{" "}
            <button type="button" onClick={() => setConfirmHistory(false)}>
              Non
            </button>
          </p>
        ) : (
          <button type="button" className="danger" onClick={() => setConfirmHistory(true)}>
            Effacer l'historique
          </button>
        )}
        {message && (
          <p className="cp-banner ok" role="status">
            {message}
          </p>
        )}
        {error && (
          <p className="cp-banner bad" role="alert">
            {error}
          </p>
        )}
      </section>

      <section className="cp-block danger-zone">
        <h3>Supprimer {displayName(companion.name)}</h3>
        <p className="cp-muted">Supprime le profil, les souvenirs et les conversations de ce compagnon, et la clé du fournisseur si plus personne ne l'utilise. C'est définitif.</p>
        <button type="button" className="danger" onClick={() => setDialog("companion")}>
          Supprimer ce compagnon…
        </button>
      </section>

      <section className="cp-block danger-zone">
        <h3>Toutes les données Companion</h3>
        <p className="cp-muted">Supprime tous les compagnons, toutes les conversations, tous les fournisseurs et toutes les clés d'API enregistrées par Companion.</p>
        <button type="button" className="danger" onClick={() => setDialog("all")}>
          Tout supprimer…
        </button>
      </section>

      <section className="cp-block">
        <h3>Vos données</h3>
        <p className="cp-muted">
          Tout reste sur cet ordinateur, dans le dossier de données d'AI Hub. L'export de vos données n'est pas encore disponible. Les messages déjà envoyés à un fournisseur d'IA ne peuvent pas être
          rappelés : consultez sa politique de conservation.
        </p>
      </section>

      {dialog === "companion" && <DeleteCompanionDialog companion={companion} onClose={() => setDialog(null)} onDeleted={onDeleted} />}
      {dialog === "all" && <DeleteAllDialog onClose={() => setDialog(null)} onDeleted={onDeleted} />}
    </div>
  );
}

function DeleteCompanionDialog({ companion, onClose, onDeleted }: { companion: CompanionSummary; onClose: () => void; onDeleted: (r: DeletionReport) => void }) {
  const [preview, setPreview] = useState<DeletionPreview | null>(null);
  const [typed, setTyped] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const expected = companion.name?.trim() ? companion.name.trim() : WIPE;

  useEffect(() => {
    let alive = true;
    companionApi
      .previewDeletion(companion.id)
      .then((p) => alive && setPreview(p))
      .catch((e) => alive && setError(explain(e)));
    return () => {
      alive = false;
    };
  }, [companion.id]);

  const matches = typed.trim().toLocaleLowerCase("fr-FR") === expected.toLocaleLowerCase("fr-FR");

  const confirm = async () => {
    setBusy(true);
    setError(null);
    try {
      onDeleted(await companionApi.deleteCompanion(companion.id, typed));
    } catch (e) {
      setError(explain(e));
      setBusy(false);
    }
  };

  return (
    <Dialog title={`Supprimer ${displayName(companion.name)} ?`} onClose={onClose}>
      {preview ? (
        <>
          <p>Cette suppression est définitive. Elle emportera :</p>
          <ul className="cp-list">
            <li>
              {preview.conversations} conversation{preview.conversations > 1 ? "s" : ""} ({preview.messages} message{preview.messages > 1 ? "s" : ""})
            </li>
            <li>
              {preview.memories} souvenir{preview.memories > 1 ? "s" : ""}
            </li>
            <li>son profil</li>
            {preview.provider &&
              (preview.provider.secret_deleted ? (
                <li>
                  le fournisseur « {preview.provider.label} » et sa clé d'API (aucun autre compagnon ne l'utilise)
                </li>
              ) : (
                <li>
                  rien du fournisseur « {preview.provider.label} » : {preview.provider.shared_with} autre{preview.provider.shared_with > 1 ? "s" : ""} compagnon{preview.provider.shared_with > 1 ? "s" : ""} l'utilise
                  {preview.provider.shared_with > 1 ? "nt" : ""}
                </li>
              ))}
          </ul>
          <label className="cp-field">
            <span>
              Pour confirmer, saisissez <strong>{expected}</strong>
            </span>
            <input value={typed} onChange={(e) => setTyped(e.target.value)} autoComplete="off" spellCheck={false} />
          </label>
        </>
      ) : (
        !error && <p className="cp-muted">Calcul de ce qui sera supprimé…</p>
      )}
      {error && (
        <p className="cp-banner bad" role="alert">
          {error}
        </p>
      )}
      <div className="cp-actions">
        <button type="button" onClick={onClose} data-close>
          Annuler
        </button>
        <button type="button" className="danger" disabled={!matches || !preview || busy} onClick={() => void confirm()}>
          Supprimer définitivement
        </button>
      </div>
    </Dialog>
  );
}

function DeleteAllDialog({ onClose, onDeleted }: { onClose: () => void; onDeleted: (r: DeletionReport) => void }) {
  const [typed, setTyped] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const matches = typed.trim().toLocaleLowerCase("fr-FR") === WIPE.toLocaleLowerCase("fr-FR");

  const confirm = async () => {
    setBusy(true);
    setError(null);
    try {
      onDeleted(await companionApi.deleteAll(typed));
    } catch (e) {
      setError(explain(e));
      setBusy(false);
    }
  };

  return (
    <Dialog title="Supprimer toutes les données Companion ?" onClose={onClose}>
      <p>Tous les compagnons, toutes les conversations, tous les souvenirs, tous les fournisseurs et toutes les clés d'API enregistrées par Companion seront supprimés. C'est définitif.</p>
      <label className="cp-field">
        <span>
          Pour confirmer, saisissez <strong>{WIPE}</strong>
        </span>
        <input value={typed} onChange={(e) => setTyped(e.target.value)} autoComplete="off" spellCheck={false} />
      </label>
      {error && (
        <p className="cp-banner bad" role="alert">
          {error}
        </p>
      )}
      <div className="cp-actions">
        <button type="button" onClick={onClose} data-close>
          Annuler
        </button>
        <button type="button" className="danger" disabled={!matches || busy} onClick={() => void confirm()}>
          Tout supprimer définitivement
        </button>
      </div>
    </Dialog>
  );
}
