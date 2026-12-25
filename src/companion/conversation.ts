/**
 * AI Companion conversation contract: names, limits and JSON shapes shared with the Rust core
 * (`crates/ai-companion-core/src/conversation.rs`). `contract/companion/conversation-cases.json` is the reference;
 * `tests/companion-contract.test.ts` fails when this file drifts from it. The rules (cleaning, limits, which messages
 * are sent as context) live in the core: the UI shows what the backend decides and never re-implements it.
 */

export const ROLES = ["user", "companion"] as const;
export const MESSAGE_STATUSES = ["pending", "answered", "failed", "cancelled"] as const;
export const FAILURE_KINDS = [
  "invalid_config",
  "auth",
  "rate_limited",
  "network",
  "timeout",
  "server",
  "bad_response",
] as const;
export const CONVERSATION_ERRORS = [
  "empty_message",
  "message_too_long",
  "conversation_full",
  "message_not_found",
  "invalid_id",
] as const;

/** Every enumeration of the conversation contract, under the key it has in `conversation-cases.json`. */
export const CONVERSATION_VOCABULARY = {
  role: ROLES,
  message_status: MESSAGE_STATUSES,
  failure_kind: FAILURE_KINDS,
  conversation_error: CONVERSATION_ERRORS,
} as const;

/** Limits shared with the core (`limits` in `conversation-cases.json`), for the composer and counters. */
export const CONVERSATION_LIMITS = {
  message_chars: 4000,
  reply_chars: 16000,
  conversation_messages: 2000,
  context_messages: 40,
  context_chars: 24000,
  title_chars: 60,
} as const;

export type Role = (typeof ROLES)[number];
export type MessageStatus = (typeof MESSAGE_STATUSES)[number];
export type FailureKind = (typeof FAILURE_KINDS)[number];
export type ConversationError = (typeof CONVERSATION_ERRORS)[number];

/** Mirrors `Message` in `ai-companion-core`. `created_at`: Unix seconds. */
export interface Message {
  id: string;
  role: Role;
  text: string;
  created_at: number;
  status: MessageStatus;
  failure: FailureKind | null;
}

/** Mirrors `Conversation` in `ai-companion-core`. */
export interface Conversation {
  id: string;
  companion_id: string;
  title: string | null;
  created_at: number;
  updated_at: number;
  messages: Message[];
}

type KeyTable<T> = { [K in keyof T]-?: true };
function keysOf<T>(table: KeyTable<T>): (keyof T)[] {
  return Object.keys(table) as (keyof T)[];
}

export const MESSAGE_KEYS = keysOf<Message>({
  id: true,
  role: true,
  text: true,
  created_at: true,
  status: true,
  failure: true,
});
export const CONVERSATION_KEYS = keysOf<Conversation>({
  id: true,
  companion_id: true,
  title: true,
  created_at: true,
  updated_at: true,
  messages: true,
});
