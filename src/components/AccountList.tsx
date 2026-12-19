import { useEffect, useRef, type KeyboardEvent } from "react";
import type { Hub } from "../hooks/useHub";
import type { Account } from "../api";
import { AccountItem } from "./AccountItem";

interface Props {
  hub: Hub;
  accounts: Account[];
  active: string | null;
  compact: boolean;
}

export function AccountList({ hub, accounts, active, compact }: Props) {
  const listRef = useRef<HTMLUListElement>(null);
  const previousCount = useRef(accounts.length);
  const refocusMore = useRef<{ id: string; at: number } | null>(null);
  const order = accounts.map((a) => a.id).join(",");

  // A deleted row takes the focused button with it: hand focus to the list (or "Add") instead of <body>.
  useEffect(() => {
    const shrunk = accounts.length < previousCount.current;
    previousCount.current = accounts.length;
    if (!shrunk) return;
    const lost = document.activeElement === null || document.activeElement === document.body;
    if (!lost) return;
    const target =
      listRef.current?.querySelector<HTMLButtonElement>("button.pick:not(:disabled)") ??
      document.querySelector<HTMLButtonElement>("button.add");
    target?.focus();
  }, [accounts.length]);

  // Moving an instance down makes React move its DOM node, which drops keyboard focus on <body>: give focus back
  // to the options button of the instance that was just moved (only when focus is really lost, and only briefly).
  useEffect(() => {
    const pending = refocusMore.current;
    if (!pending) return;
    refocusMore.current = null;
    if (Date.now() - pending.at > 3000 || !document.hasFocus()) return;
    const lost = document.activeElement === null || document.activeElement === document.body;
    if (!lost) return;
    listRef.current?.querySelector<HTMLButtonElement>(`li[data-account-id="${pending.id}"] button.more`)?.focus();
  }, [order]);

  // Arrow keys move between instances; Enter/Space activate (native button behaviour).
  // Only keys pressed on an instance button count: the rename field and the options menu live inside this list
  // too and keep their own keys (a focus jump out of the rename field would also blur it, and so save it).
  const onKeyDown = (e: KeyboardEvent<HTMLUListElement>) => {
    if (e.key !== "ArrowDown" && e.key !== "ArrowUp") return;
    if (!(e.target instanceof HTMLElement) || !e.target.matches("button.pick")) return;
    const picks = Array.from(listRef.current?.querySelectorAll<HTMLButtonElement>("button.pick:not(:disabled)") ?? []);
    if (picks.length === 0) return;
    const at = picks.findIndex((b) => b === document.activeElement);
    const next = e.key === "ArrowDown" ? (at + 1) % picks.length : (at - 1 + picks.length) % picks.length;
    picks[next]?.focus();
    e.preventDefault();
  };

  if (accounts.length === 0) {
    return <p className="empty">No instance yet. Add one to start.</p>;
  }

  return (
    <ul className="accounts" ref={listRef} onKeyDown={onKeyDown} aria-label="AI instances">
      {accounts.map((a, index) => (
        <AccountItem
          key={a.id}
          account={a}
          active={a.id === active}
          compact={compact}
          canMoveUp={index > 0}
          canMoveDown={index < accounts.length - 1}
          status={hub.statusOf(a.id)}
          loaded={hub.isLoaded(a.id)}
          busy={hub.pending === a.id}
          onSelect={() => void hub.select(a.id)}
          onRename={(name) => hub.rename(a.id, name)}
          onRecolor={(hue) => void hub.recolor(a.id, hue)}
          onMove={(direction) => {
            refocusMore.current = { id: a.id, at: Date.now() };
            void hub.move(a.id, direction);
          }}
          onDelete={() => void hub.remove(a.id)}
        />
      ))}
    </ul>
  );
}
