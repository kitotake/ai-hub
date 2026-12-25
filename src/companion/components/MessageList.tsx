import { useEffect, useRef } from "react";
import type { Chat } from "../hooks/useChat";
import { explainFailure } from "../errors";
import { clock, displayName } from "../labels";
import { Avatar } from "./Avatar";

interface Props {
  chat: Chat;
  companionId: string;
  name: string | null;
  canRetry: boolean;
}

export function MessageList({ chat, companionId, name, canRetry }: Props) {
  const { conversation, waiting, lastIssue, retry } = chat;
  const end = useRef<HTMLDivElement>(null);
  const messages = conversation?.messages ?? [];
  const lastUserId = [...messages].reverse().find((m) => m.role === "user")?.id;

  useEffect(() => {
    end.current?.scrollIntoView?.({ block: "end" });
  }, [messages.length, waiting]);

  if (messages.length === 0 && !waiting) {
    return (
      <div className="cp-log cp-log-empty" role="log" aria-label="Conversation">
        <p className="cp-empty">
          {displayName(name)} vous écoute. Dites bonjour, ou racontez votre journée.
        </p>
      </div>
    );
  }

  return (
    <div className="cp-log" role="log" aria-label="Conversation" aria-live="polite">
      {messages.map((m) => {
        const mine = m.role === "user";
        const isLast = mine && m.id === lastUserId;
        const stuck = isLast && !waiting && (m.status === "failed" || m.status === "cancelled" || m.status === "pending");
        return (
          <div key={m.id} className={`cp-msg ${mine ? "mine" : "theirs"}`} data-status={m.status}>
            {!mine && <Avatar id={companionId} name={name} size={26} />}
            <div className="cp-msg-body">
              <p className="cp-text">{m.text}</p>
              <span className="cp-time">{clock(m.created_at)}</span>
              {stuck && (
                <div className="cp-issue" role="status">
                  <p>
                    {m.status === "cancelled" && "Envoi annulé : le fournisseur n'a rien reçu de plus."}
                    {m.status === "pending" && "Envoi interrompu : ce message n'a pas reçu de réponse."}
                    {m.status === "failed" &&
                      explainFailure(m.failure, lastIssue?.messageId === m.id ? lastIssue.retryAfter : null, lastIssue?.messageId === m.id ? lastIssue.detail : null)}
                  </p>
                  {canRetry && (
                    <button type="button" onClick={() => void retry(m.id)}>
                      Réessayer
                    </button>
                  )}
                </div>
              )}
            </div>
          </div>
        );
      })}
      {waiting?.text && (
        <div className="cp-msg mine" data-status="pending">
          <div className="cp-msg-body">
            <p className="cp-text">{waiting.text}</p>
          </div>
        </div>
      )}
      {waiting && (
        <div className="cp-msg theirs cp-thinking" role="status" aria-label={`${displayName(name)} réfléchit`}>
          <Avatar id={companionId} name={name} size={26} />
          <div className="cp-msg-body">
            <span className="cp-dots" aria-hidden="true">
              <i />
              <i />
              <i />
            </span>
          </div>
        </div>
      )}
      <div ref={end} />
    </div>
  );
}
