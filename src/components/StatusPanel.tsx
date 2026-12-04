import { useState, type FormEvent } from "react";
import type { Account, Snapshot } from "../api";
import type { Hub } from "../hooks/useHub";
import { formatMs } from "../lib/format";
import { providerName } from "../providers";
import { Icon } from "./Icon";

interface Props {
  hub: Hub;
  snap: Snapshot;
  active: Account | null;
}

export function StatusPanel({ hub, snap, active }: Props) {
  const [link, setLink] = useState("");
  const status = active ? hub.statusOf(active.id) : null;
  const loadedCount = snap.loaded.length;

  const submitLink = async (e: FormEvent) => {
    e.preventDefault();
    if (!active || !link.trim()) return;
    if (await hub.navigate(active.id, link)) setLink("");
  };

  return (
    <section className="status" aria-label="Active instance">
      {hub.error && (
        <div className="banner bad" role="alert">
          <span>{hub.error}</span>
          <button className="icon" onClick={hub.dismissError} aria-label="Dismiss error">
            <Icon name="x" size={14} />
          </button>
        </div>
      )}
      {hub.notice && (
        <div className="banner info" role="status">
          <span>{hub.notice}</span>
          <button className="icon" onClick={hub.dismissNotice} aria-label="Dismiss message">
            <Icon name="x" size={14} />
          </button>
        </div>
      )}

      {active && status ? (
        <>
          <div className="current" aria-live="polite">
            <strong>{active.name}</strong>
            <span className={`pill tone-${status.tone}`}>{status.label}</span>
          </div>

          <div className="tools">
            <button onClick={() => void hub.reload(active.id)}>
              <Icon name="refresh" /> Refresh
            </button>
            <button onClick={() => void hub.home(active.id)}>
              <Icon name="home" /> Home
            </button>
            <button onClick={() => void hub.openExternal(active.id)} title="Open the current page in your default browser (separate session)">
              <Icon name="external" /> Browser
            </button>
          </div>

          <form className="link" onSubmit={(e) => void submitLink(e)}>
            <input
              value={link}
              onChange={(e) => setLink(e.target.value)}
              placeholder={`Paste a ${providerName(active.provider)} link…`}
              aria-label={`Open a ${providerName(active.provider)} link inside this instance`}
              spellCheck={false}
              autoComplete="off"
            />
            <button type="submit" className="icon" disabled={!link.trim()} aria-label="Open link in this instance" title="Open in this instance">
              <Icon name="link" />
            </button>
          </form>
        </>
      ) : (
        <p className="hint">Select an instance to load its AI service.</p>
      )}

      <dl className="metrics">
        <div>
          <dt>Switch</dt>
          <dd>{formatMs(snap.last_switch_ms)}</dd>
        </div>
        <div>
          <dt>Load</dt>
          <dd>{active ? formatMs(hub.loadMs(active.id)) : "n/a"}</dd>
        </div>
        <div>
          <dt>Views</dt>
          <dd>
            {loadedCount}/{snap.accounts.length}
          </dd>
        </div>
      </dl>
    </section>
  );
}
