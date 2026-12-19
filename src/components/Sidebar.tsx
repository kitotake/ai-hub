import { useRef, useState } from "react";
import type { Hub } from "../hooks/useHub";
import type { Snapshot } from "../api";
import type { ProviderId } from "../providers";
import { AccountList } from "./AccountList";
import { Icon } from "./Icon";
import { Maintenance } from "./Maintenance";
import { ProviderPicker } from "./ProviderPicker";
import { StatusPanel } from "./StatusPanel";

interface Props {
  hub: Hub;
  snap: Snapshot;
}

export function Sidebar({ hub, snap }: Props) {
  const [pickingProvider, setPickingProvider] = useState(false);
  const addRef = useRef<HTMLButtonElement>(null);
  const active = snap.accounts.find((a) => a.id === snap.active) ?? null;
  const compact = snap.compact;

  // Closing the provider picker (Escape, Cancel or a choice) returns keyboard focus to "Add instance".
  const closePicker = () => {
    setPickingProvider(false);
    addRef.current?.focus();
  };

  return (
    <div className={`sidebar${compact ? " compact" : ""}`}>
      <header>
        <span className="logo" aria-hidden="true" />
        {!compact && (
          <h1>
            AI Hub 
          </h1>
        )}
        <button
          className="icon"
          onClick={() => void hub.setCompact(!compact)}
          title={compact ? "Expand sidebar" : "Collapse sidebar"}
          aria-label={compact ? "Expand sidebar" : "Collapse sidebar"}
        >
          <Icon name="panel" />
        </button>
      </header>

      <nav className="scroll">
        <AccountList hub={hub} accounts={snap.accounts} active={snap.active} compact={compact} />
        <div className="add-wrap">
          <button
            ref={addRef}
            className="add"
            onClick={() => {
              if (compact) void hub.setCompact(false);
              setPickingProvider((open) => !open);
            }}
            title="Add instance"
            aria-label="Add instance"
            aria-expanded={pickingProvider}
            aria-controls="provider-picker"
          >
            <Icon name="plus" />
            {!compact && " Add instance"}
          </button>
          {pickingProvider && (
            <ProviderPicker
              busy={hub.pending !== null}
              onClose={closePicker}
              onPick={(provider: ProviderId) => {
                closePicker();
                void hub.create(provider);
              }}
            />
          )}
        </div>
      </nav>

      {compact ? (
        <footer className="quick">
          {(hub.error || hub.notice) && (
            <button
              className={`icon alert ${hub.error ? "bad" : "info"}`}
              onClick={hub.error ? hub.dismissError : hub.dismissNotice}
              title={hub.error ?? hub.notice ?? ""}
              aria-label={`${hub.error ?? hub.notice ?? ""} (click to dismiss)`}
            >
              !
            </button>
          )}
          {active && (
            <>
              <button className="icon" onClick={() => void hub.reload(active.id)} title="Refresh" aria-label="Refresh">
                <Icon name="refresh" />
              </button>
              <button className="icon" onClick={() => void hub.home(active.id)} title="Home" aria-label="Home">
                <Icon name="home" />
              </button>
              <button className="icon" onClick={() => void hub.openExternal(active.id)} title="Open in browser" aria-label="Open in browser">
                <Icon name="external" />
              </button>
            </>
          )}
        </footer>
      ) : (
        <footer>
          <StatusPanel hub={hub} snap={snap} active={active} />
          <Maintenance hub={hub} snap={snap} />
        </footer>
      )}
    </div>
  );
}
