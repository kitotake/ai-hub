import { useEffect, useRef, useState, type CSSProperties, type KeyboardEvent as ReactKeyboardEvent } from "react";
import type { Account } from "../api";
import { initial, type StatusView } from "../lib/format";
import { providerName } from "../providers";
import { Icon } from "./Icon";

interface Props {
  account: Account;
  active: boolean;
  compact: boolean;
  canMoveUp: boolean;
  canMoveDown: boolean;
  status: StatusView;
  loaded: boolean;
  busy: boolean;
  onSelect: () => void;
  /** Resolves true when the backend accepted the new name. */
  onRename: (name: string) => Promise<boolean>;
  onRecolor: (hue: number) => void;
  onMove: (direction: -1 | 1) => void;
  onDelete: () => void;
}

const CONFIRM_MS = 4000;
const COLOR_OPTIONS = [
  { label: "Red", hue: 0 },
  { label: "Orange", hue: 30 },
  { label: "Yellow", hue: 60 },
  { label: "Lime", hue: 90 },
  { label: "Green", hue: 120 },
  { label: "Mint", hue: 150 },
  { label: "Teal", hue: 180 },
  { label: "Sky", hue: 210 },
  { label: "Blue", hue: 240 },
  { label: "Violet", hue: 270 },
  { label: "Purple", hue: 300 },
  { label: "Pink", hue: 330 },
] as const;

const hueVars = (hue: number): CSSProperties & { "--hue": number } => ({ "--hue": hue });

export function AccountItem({
  account,
  active,
  compact,
  canMoveUp,
  canMoveDown,
  status,
  loaded,
  busy,
  onSelect,
  onRename,
  onRecolor,
  onMove,
  onDelete,
}: Props) {
  const [editing, setEditing] = useState(false);
  const [draft, setDraft] = useState(account.name);
  const [confirming, setConfirming] = useState(false);
  const [menuOpen, setMenuOpen] = useState(false);
  const inputRef = useRef<HTMLInputElement>(null);
  const cancelled = useRef(false);
  const rowRef = useRef<HTMLLIElement>(null);
  const wasEditing = useRef(false);
  const moreRef = useRef<HTMLButtonElement>(null);
  const restoreFocus = useRef(false);

  useEffect(() => {
    if (editing) inputRef.current?.select();
  }, [editing]);

  // Leaving rename mode (save or cancel) puts keyboard focus back on the instance button.
  useEffect(() => {
    if (wasEditing.current && !editing) rowRef.current?.querySelector<HTMLButtonElement>("button.pick")?.focus();
    wasEditing.current = editing;
  }, [editing]);

  // Closing the options menu from the keyboard (Escape) or after a choice puts focus back on its "More options"
  // button: the focused menu item disappears with the menu, and focus would otherwise fall back to <body>.
  useEffect(() => {
    if (menuOpen || !restoreFocus.current) return;
    restoreFocus.current = false;
    moreRef.current?.focus();
  }, [menuOpen]);

  const closeMenu = () => {
    restoreFocus.current = true;
    setMenuOpen(false);
  };

  // The delete confirmation expires by itself so a stray second click cannot wipe an account.
  useEffect(() => {
    if (!confirming) return undefined;
    const t = window.setTimeout(() => setConfirming(false), CONFIRM_MS);
    return () => window.clearTimeout(t);
  }, [confirming]);

  useEffect(() => {
    if (!menuOpen) return undefined;
    const closeOnEscape = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        restoreFocus.current = true;
        setMenuOpen(false);
        setConfirming(false);
      }
    };
    const closeOnOutsideClick = (event: PointerEvent) => {
      if (event.target instanceof Node && !rowRef.current?.contains(event.target)) {
        setMenuOpen(false);
        setConfirming(false);
      }
    };
    window.addEventListener("keydown", closeOnEscape);
    document.addEventListener("pointerdown", closeOnOutsideClick);
    return () => {
      window.removeEventListener("keydown", closeOnEscape);
      document.removeEventListener("pointerdown", closeOnOutsideClick);
    };
  }, [menuOpen]);

  const startEdit = () => {
    cancelled.current = false;
    setDraft(account.name);
    setMenuOpen(false);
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

  const onEditKey = (e: ReactKeyboardEvent<HTMLInputElement>) => {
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
    <li ref={rowRef} data-account-id={account.id} className={`account${active ? " active" : ""}${busy ? " busy" : ""}`}>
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
        <button
          className="pick"
          onClick={() => {
            setMenuOpen(false);
            onSelect();
          }}
          disabled={busy}
          title={title}
          aria-current={active ? "true" : undefined}
        >
          {avatar}
          <span className="text">
            <span className="name">{account.name}</span>
            <span className="provider">{service}</span>
            <span className={`sub tone-${status.tone}`}>{status.label}</span>
          </span>
        </button>
      )}

      {!editing && (
        <>
          <button
            ref={moreRef}
            type="button"
            className="icon more"
            onClick={() => setMenuOpen((open) => !open)}
            title={`Options for ${account.name}`}
            aria-label={`More options for ${account.name}`}
            aria-expanded={menuOpen}
            aria-controls={`account-options-${account.id}`}
          >
            <Icon name="more" size={16} />
          </button>
          {menuOpen && (
            <div className="options-menu" id={`account-options-${account.id}`} role="group" aria-label={`Options for ${account.name}`}>
              <button type="button" onClick={startEdit} aria-label={`Rename ${account.name}`}>
                <Icon name="pencil" size={14} /> Rename
              </button>
              <button type="button" onClick={() => { closeMenu(); onMove(-1); }} disabled={!canMoveUp || busy}>
                Move up
              </button>
              <button type="button" onClick={() => { closeMenu(); onMove(1); }} disabled={!canMoveDown || busy}>
                Move down
              </button>
              <div className="color-options" role="group" aria-label={`Color for ${account.name}`}>
                {COLOR_OPTIONS.map((color) => (
                  <button
                    key={color.hue}
                    type="button"
                    className={`color-swatch${account.hue === color.hue ? " selected" : ""}`}
                    style={hueVars(color.hue)}
                    onClick={() => { closeMenu(); onRecolor(color.hue); }}
                    title={color.label}
                    aria-label={`Set ${account.name} color to ${color.label}`}
                    aria-pressed={account.hue === color.hue}
                  />
                ))}
              </div>
              {confirming ? (
                <button
                  type="button"
                  className="danger confirm"
                  onClick={() => {
                    setConfirming(false);
                    setMenuOpen(false);
                    onDelete();
                  }}
                  title="Delete this instance and its saved session"
                  aria-label={`Confirm deletion of ${account.name}`}
                >
                  <Icon name="check" size={14} /> Delete?
                </button>
              ) : (
                <button
                  type="button"
                  className="danger"
                  onClick={() => setConfirming(true)}
                  title="Delete instance and its saved session"
                  aria-label={`Delete ${account.name}`}
                >
                  <Icon name="trash" size={14} /> Delete
                </button>
              )}
            </div>
          )}
        </>
      )}
    </li>
  );
}
