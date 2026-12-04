import { useEffect, useRef, useState, type CSSProperties, type KeyboardEvent } from "react";
import type { Account } from "../api";
import { initial, type StatusView } from "../lib/format";
import { providerName } from "../providers";
import { Icon } from "./Icon";

interface Props {
  account: Account;
  active: boolean;
  compact: boolean;
  status: StatusView;
  loaded: boolean;
  busy: boolean;
  onSelect: () => void;
  /** Resolves true when the backend accepted the new name. */
  onRename: (name: string) => Promise<boolean>;
  onRecolor: () => void;
  onDelete: () => void;
}

const CONFIRM_MS = 4000;

const hueVars = (hue: number): CSSProperties => ({ "--hue": hue }) as unknown as CSSProperties;

export function AccountItem({ account, active, compact, status, loaded, busy, onSelect, onRename, onRecolor, onDelete }: Props) {
  const [editing, setEditing] = useState(false);
  const [draft, setDraft] = useState(account.name);
  const [confirming, setConfirming] = useState(false);
  const inputRef = useRef<HTMLInputElement>(null);
  const cancelled = useRef(false);
  const rowRef = useRef<HTMLLIElement>(null);
  const wasEditing = useRef(false);

  useEffect(() => {
    if (editing) inputRef.current?.select();
  }, [editing]);

  // Leaving rename mode (save or cancel) puts keyboard focus back on the instance button.
  useEffect(() => {
    if (wasEditing.current && !editing) rowRef.current?.querySelector<HTMLButtonElement>("button.pick")?.focus();
    wasEditing.current = editing;
  }, [editing]);

  // The delete confirmation expires by itself so a stray second click cannot wipe an account.
  useEffect(() => {
    if (!confirming) return undefined;
    const t = window.setTimeout(() => setConfirming(false), CONFIRM_MS);
    return () => window.clearTimeout(t);
  }, [confirming]);

  const startEdit = () => {
    cancelled.current = false;
    setDraft(account.name);
    setEditing(true);
  };

  const commit = async () => {
    if (cancelled.current) return; // Escape was pressed: the blur that follows must not save
    const name = draft.trim();
    if (name && name !== account.name) {
      const ok = await onRename(name);
      if (!ok) return; // keep the field open so the error shown in the footer can be fixed
    }
    setEditing(false);
  };

  const onEditKey = (e: KeyboardEvent<HTMLInputElement>) => {
    if (e.key === "Enter") void commit();
    if (e.key === "Escape") {
      cancelled.current = true;
      setEditing(false);
    }
  };

  const dotClass = `badge tone-${status.tone}${loaded ? " live" : ""}`;
  const service = providerName(account.provider);
  const title = `${account.name} (${service}): ${status.label}`;

  const avatar = (
    <span className="avatar" style={hueVars(account.hue)} aria-hidden="true">
      {initial(account.name)}
      <i className={dotClass} />
    </span>
  );

  if (compact) {
    return (
      <li className={`account compact${active ? " active" : ""}`}>
        <button className="pick" onClick={onSelect} disabled={busy} title={title} aria-label={title} aria-current={active ? "true" : undefined}>
          {avatar}
        </button>
      </li>
    );
  }

  return (
    <li ref={rowRef} className={`account${active ? " active" : ""}${busy ? " busy" : ""}`}>
      {editing ? (
        <div className="rename">
          {avatar}
          <input
            ref={inputRef}
            value={draft}
            maxLength={40}
            aria-label={`New name for ${account.name}`}
            onChange={(e) => setDraft(e.target.value)}
            onKeyDown={onEditKey}
            onBlur={() => void commit()}
          />
        </div>
      ) : (
        <button className="pick" onClick={onSelect} disabled={busy} title={title} aria-current={active ? "true" : undefined}>
          {avatar}
          <span className="text">
            <span className="name">{account.name}</span>
            <span className="provider">{service}</span>
            <span className={`sub tone-${status.tone}`}>{status.label}</span>
          </span>
        </button>
      )}

      {!editing && (
        <div className="row-actions">
          <button className="icon" onClick={startEdit} title="Rename" aria-label={`Rename ${account.name}`}>
            <Icon name="pencil" size={14} />
          </button>
          <button className="icon" onClick={onRecolor} title="Change colour" aria-label={`Change colour of ${account.name}`}>
            <Icon name="palette" size={14} />
          </button>
          {confirming ? (
            <button
              className="icon danger confirm"
              onClick={() => {
                setConfirming(false);
                onDelete();
              }}
              title="Click again to delete this instance and its saved session"
              aria-label={`Confirm deletion of ${account.name}`}
            >
              <Icon name="check" size={14} /> Delete?
            </button>
          ) : (
            <button
              className="icon"
              onClick={() => setConfirming(true)}
              title="Delete instance and its saved session"
              aria-label={`Delete ${account.name}`}
            >
              <Icon name="trash" size={14} />
            </button>
          )}
        </div>
      )}
    </li>
  );
}
