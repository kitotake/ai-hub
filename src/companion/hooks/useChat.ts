import { useCallback, useEffect, useRef, useState } from "react";
import { companionApi } from "../api";
import type { ConversationSummary, SendResult } from "../api-types";
import type { Conversation } from "../conversation";
import { explain } from "../errors";

export interface Waiting {
  requestId: string;
  /** Text shown while the answer is awaited (absent when retrying a message already in the history). */
  text: string | null;
}

/** What the provider said about the last failed message (the history only keeps the kind of failure). */
export interface LastIssue {
  messageId: string;
  detail: string | null;
  retryAfter: number | null;
}

/**
 * One companion's conversations. Instantiate with `key={companionId}`: switching companion resets everything, and a
 * request still running for the previous one keeps going in the backend (it is stored there, not here).
 */
export function useChat(companionId: string) {
  const [summaries, setSummaries] = useState<ConversationSummary[]>([]);
  const [conversation, setConversation] = useState<Conversation | null>(null);
  const [loading, setLoading] = useState(true);
  const [waiting, setWaiting] = useState<Waiting | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const [lastIssue, setLastIssue] = useState<LastIssue | null>(null);
  const alive = useRef(true);
  const conversationRef = useRef<Conversation | null>(null);
  conversationRef.current = conversation;

  const refreshSummaries = useCallback(async () => {
    const list = await companionApi.conversations(companionId);
    if (alive.current) setSummaries(list);
    return list;
  }, [companionId]);

  useEffect(() => {
    alive.current = true;
    (async () => {
      try {
        const list = await refreshSummaries();
        if (list.length > 0) {
          const latest = await companionApi.conversation(companionId, list[0].id);
          if (alive.current) setConversation(latest);
        }
      } catch (e) {
        if (alive.current) setProblem(explain(e));
      } finally {
        if (alive.current) setLoading(false);
      }
    })();
    return () => {
      alive.current = false;
    };
  }, [companionId, refreshSummaries]);

  const openConversation = useCallback(
    async (id: string) => {
      try {
        setProblem(null);
        setLastIssue(null);
        const c = await companionApi.conversation(companionId, id);
        if (alive.current) setConversation(c);
      } catch (e) {
        if (alive.current) setProblem(explain(e));
      }
    },
    [companionId],
  );

  const startNew = useCallback(() => {
    setConversation(null);
    setProblem(null);
    setLastIssue(null);
  }, []);

  const deleteConversation = useCallback(
    async (id: string) => {
      try {
        await companionApi.deleteConversation(companionId, id);
        if (conversationRef.current?.id === id) setConversation(null);
        await refreshSummaries();
      } catch (e) {
        if (alive.current) setProblem(explain(e));
      }
    },
    [companionId, refreshSummaries],
  );

  const apply = useCallback(
    async (result: SendResult) => {
      // The list is fetched first so the conversation and the rail update in the same render.
      const list = await companionApi.conversations(companionId).catch(() => null);
      if (!alive.current) return;
      if (list) setSummaries(list);
      setConversation(result.conversation);
      const lastUserId = [...result.conversation.messages].reverse().find((m) => m.role === "user")?.id ?? null;
      setLastIssue(result.status === "failed" && lastUserId ? { messageId: lastUserId, detail: result.detail, retryAfter: result.retry_after } : null);
    },
    [companionId],
  );

  /** Resolves `true` once the message left (answered, failed or cancelled), `false` if the backend refused it. */
  const send = useCallback(
    async (text: string): Promise<boolean> => {
      if (waiting) return false;
      const requestId = crypto.randomUUID();
      setProblem(null);
      setWaiting({ requestId, text });
      try {
        await apply(await companionApi.send(requestId, companionId, conversationRef.current?.id ?? null, text));
        return true;
      } catch (e) {
        if (alive.current) setProblem(explain(e));
        return false;
      } finally {
        if (alive.current) setWaiting(null);
      }
    },
    [apply, companionId, waiting],
  );

  const retry = useCallback(
    async (messageId: string): Promise<void> => {
      const current = conversationRef.current;
      if (waiting || !current) return;
      const requestId = crypto.randomUUID();
      setProblem(null);
      setWaiting({ requestId, text: null });
      try {
        await apply(await companionApi.retry(requestId, companionId, current.id, messageId));
      } catch (e) {
        if (alive.current) setProblem(explain(e));
      } finally {
        if (alive.current) setWaiting(null);
      }
    },
    [apply, companionId, waiting],
  );

  /** Really cancels: the backend drops the HTTP request. The pending `send` then resolves with `cancelled`. */
  const cancel = useCallback(async () => {
    if (!waiting) return;
    try {
      await companionApi.cancel(waiting.requestId);
    } catch (e) {
      if (alive.current) setProblem(explain(e));
    }
  }, [waiting]);

  return { summaries, conversation, loading, waiting, problem, lastIssue, setProblem, openConversation, startNew, deleteConversation, send, retry, cancel, refreshSummaries };
}

export type Chat = ReturnType<typeof useChat>;
