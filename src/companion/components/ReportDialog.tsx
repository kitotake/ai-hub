import type { DeletionReport } from "../api-types";
import { explainWarning } from "../errors";
import { Dialog } from "./Dialog";

/** What a deletion really did, in the words of the report: nothing hidden, limits included. */
export function ReportDialog({ report, onClose }: { report: DeletionReport; onClose: () => void }) {
  const plural = (n: number, one: string, many: string) => `${n} ${n > 1 ? many : one}`;
  return (
    <Dialog title="Suppression terminée" onClose={onClose}>
      {report.already_deleted ? (
        <p>Il n'y avait plus rien à supprimer.</p>
      ) : (
        <ul className="cp-list">
          <li>{plural(report.conversations_removed, "conversation supprimée", "conversations supprimées")}</li>
          <li>{plural(report.messages_removed, "message supprimé", "messages supprimés")}</li>
          <li>{plural(report.memories_removed, "souvenir supprimé", "souvenirs supprimés")}</li>
          {report.provider_removed && <li>Fournisseur « {report.provider_removed} » supprimé{report.secrets_removed > 0 ? ", clé d'API effacée du coffre de Windows" : ""}</li>}
          {report.provider_kept && <li>Fournisseur « {report.provider_kept} » conservé (un autre compagnon l'utilise)</li>}
        </ul>
      )}
      {report.warnings.map((code) => (
        <p key={code} className="cp-banner warn" role="status">
          {explainWarning(code)}
        </p>
      ))}
      {report.residual.length > 0 && (
        <p className="cp-banner warn" role="status">
          Des traces ont été trouvées après la suppression ({report.residual.length}) : relancez la suppression.
        </p>
      )}
      <p className="cp-muted">
        Limites : l'effacement physique n'est pas garanti sur un disque SSD, les sauvegardes de Windows ou d'un antivirus échappent à l'application, et les messages déjà envoyés à un fournisseur d'IA
        ne peuvent pas être rappelés.
      </p>
      <div className="cp-actions">
        <button type="button" className="primary" onClick={onClose}>
          Fermer
        </button>
      </div>
    </Dialog>
  );
}
