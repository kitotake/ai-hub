import { useState } from "react";
import type { CompanionOverview, CompanionSummary } from "../api-types";
import type { Chat } from "../hooks/useChat";
import { displayName, formatWhen } from "../labels";
import { Avatar } from "./Avatar";

interface Props {
  overview: CompanionOverview;
  active: CompanionSummary;
  chat: Chat;
  onActivate: (id: string) => void;
  onNew: () => void;
}

export function Rail({ overview, active, chat, onActivate, onNew }: Props) {
  const [confirmId, setConfirmId] = useState<string | null>(null);
  const currentId = chat.conversation?.id ?? null;

  return (
    <nav className="cp-rail" aria-label="Compagnons et conversations">
      <h1 className="cp-brand">AI Companion</h1>

      <ul className="cp-companions" aria-label="Compagnons">
        {overview.companions.map((c) => (
          <li key={c.id}>
            <button type="button" className={c.id === active.id ? "on" : ""} aria-current={c.id === active.id ? "true" : undefined} onClick={() => onActivate(c.id)}>
              <Avatar id={c.id} name={c.name} size={28} />
              <span className="cp-companion-name">{displayName(c.name)}</span>
              {c.needs_repair && <em title="Ce compagnon doit être réparé">à réparer</em>}
            </button>
          </li>
        ))}
      </ul>
      <button type="button" className="cp-new" onClick={onNew} disabled={overview.companions.length >= 10}>
        + Nouveau compagnon
      </button>

      <h2 className="cp-rail-title">Conversations</h2>
      <button type="button" className="cp-new" onClick={chat.startNew}>
        + Nouvelle conversation
      </button>
      <ul className="cp-convs" aria-label="Conversations">
        {chat.summaries.map((s) => (
          <li key={s.id} className={s.id === currentId ? "on" : ""}>
            {confirmId === s.id ? (
              <span className="cp-confirm-inline">
                Supprimer ?
                <button type="button" className="danger" onClick={() => void chat.deleteConversation(s.id).then(() => setConfirmId(null))}>
                  Oui
                </button>
                <button type="button" onClick={() => setConfirmId(null)}>
                  Non
                </button>
              </span>
            ) : (
              <>
                <button type="button" className="cp-conv" aria-current={s.id === currentId ? "true" : undefined} onClick={() => void chat.openConversation(s.id)}>
                  <span className="cp-conv-title">{s.title ?? "Sans titre"}</span>
                  <small>{formatWhen(s.updated_at)}</small>
                </button>
                <button type="button" className="cp-conv-delete" aria-label={`Supprimer la conversation : ${s.title ?? "Sans titre"}`} onClick={() => setConfirmId(s.id)}>
                  ×
                </button>
              </>
            )}
          </li>
        ))}
        {chat.summaries.length === 0 && <li className="cp-muted cp-none">Aucune conversation.</li>}
      </ul>
    </nav>
  );
}
