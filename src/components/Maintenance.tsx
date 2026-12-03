import { useCallback, useEffect, useRef, useState } from "react";
import type { Hub } from "../hooks/useHub";
import type { Snapshot } from "../api";
import { UNLOAD_CHOICES } from "../lib/format";

const PURGE_CONFIRM_MS = 4_000;

interface Props {
  hub: Hub;
  snap: Snapshot;
}

export function Maintenance({ hub, snap }: Props) {
  const known = UNLOAD_CHOICES.some((c) => c.secs === snap.unload_after_secs);
  const [confirmingPurge, setConfirmingPurge] = useState(false);
  const purgeTimer = useRef<number | undefined>(undefined);

  const cancelPurgeConfirmation = useCallback(() => {
    window.clearTimeout(purgeTimer.current);
    setConfirmingPurge(false);
  }, []);

  useEffect(() => {
    cancelPurgeConfirmation();
  }, [hub.orphans, cancelPurgeConfirmation]);

  useEffect(() => () => window.clearTimeout(purgeTimer.current), []);

  const requestPurge = () => {
    if (!confirmingPurge) {
      setConfirmingPurge(true);
      purgeTimer.current = window.setTimeout(() => setConfirmingPurge(false), PURGE_CONFIRM_MS);
      return;
    }
    cancelPurgeConfirmation();
    void hub.purgeOrphans();
  };

  return (
    <details className="maintenance">
      <summary>Memory and maintenance</summary>

      <label className="field">
        <span>Unload hidden instances</span>
        <select value={snap.unload_after_secs} onChange={(e) => void hub.setUnloadPolicy(Number(e.target.value))}>
          {UNLOAD_CHOICES.map((c) => (
            <option key={c.secs} value={c.secs}>
              {c.label}
            </option>
          ))}
          {!known && <option value={snap.unload_after_secs}>Custom ({snap.unload_after_secs} s)</option>}
        </select>
      </label>
      <p className="hint">
        Unloading frees RAM but a page that is still generating an answer is lost from view (the conversation
        itself stays on claude.ai). Login survives: it lives in the profile on disk.
      </p>

      <div className="field">
        <span>Orphaned browser profiles</span>
        <div className="tools">
          <button onClick={() => {
            cancelPurgeConfirmation();
            void hub.scanOrphans();
          }}>Scan</button>
          <button
            className="danger"
            disabled={snap.degraded || !hub.orphans || hub.orphans.length === 0}
            onClick={requestPurge}
            title="Deletes browsing data of profiles that belong to no instance"
          >
            {confirmingPurge ? "Confirm purge" : "Purge"}
            {hub.orphans && hub.orphans.length > 0 ? ` (${hub.orphans.length})` : ""}
          </button>
        </div>
        {snap.degraded && (
          <p className="hint" role="status">
            Saved state was recovered or sanitized. Purging is disabled to protect browser profiles.
          </p>
        )}
        {hub.orphans && (
          <p className="hint">
            {hub.orphans.length === 0
              ? "None found."
              : `${hub.orphans.length} found. On a clean install the expected count is 0: if so, do not purge and report it.`}
          </p>
        )}
      </div>

      <div className="field">
        <span>Support</span>
        <button onClick={() => void hub.collectDiagnostics()} title="Versions, settings and recent events. Instance names are not included.">
          Copy diagnostics
        </button>
        {hub.diagnostics !== null && (
          <textarea readOnly rows={8} value={hub.diagnostics} aria-label="Diagnostics report" spellCheck={false} />
        )}
      </div>
    </details>
  );
}
