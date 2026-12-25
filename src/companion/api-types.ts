/**
 * Shapes returned by the Companion Tauri commands (see src-tauri/src/companion.rs and the store crate).
 * Field names are the Rust ones (snake_case), exactly as serialised: the UI never renames them.
 */
import type {
  AffectionLevel,
  AgeStatus,
  CompanionProfile,
  MemoryItem,
  MemoryKind,
  MemoryState,
  Relationship,
  VoiceSettings,
} from "./contract";
import type { Conversation, FailureKind } from "./conversation";

export interface CompanionData {
  profile: CompanionProfile | null;
  memory: MemoryState;
  voice: VoiceSettings;
}

export interface CompanionSummary {
  id: string;
  name: string | null;
  relationship: Relationship | null;
  provider_id: string | null;
  active: boolean;
  /** Reason code when the file cannot be read; it is never overwritten. */
  needs_repair: string | null;
}

export interface CompanionOverview {
  companions: CompanionSummary[];
  active_id: string | null;
  /** Warning codes from the startup recovery (a key that could not be erased, an unfinished deletion…). */
  notices: string[];
  /** Can API keys be stored on this system (Windows Credential Manager)? */
  secret_store: boolean;
  /** Known age and what it allows: the UI displays these rules, it never re-implements them. */
  age_status: AgeStatus;
  allowed_relationships: Relationship[];
  max_affection: AffectionLevel;
}

export interface Consent {
  host: string;
  at: number;
}

/** A provider profile as the UI sees it: never the key, only whether one is stored. */
export interface ProviderView {
  id: string;
  label: string;
  kind: "openai_compatible";
  base_url: string;
  model: string;
  consent: Consent | null;
  has_key: boolean;
  /** The user agreed to send messages to the CURRENT host of this profile. */
  consent_valid: boolean;
}

export interface ProviderInput {
  id: string | null;
  label: string;
  base_url: string;
  model: string;
}

export interface ConversationSummary {
  id: string;
  title: string | null;
  updated_at: number;
  message_count: number;
}

/** A provider failure is a result, not an error: the message is stored (`failed`) and can be retried. */
export interface SendResult {
  conversation: Conversation;
  status: "answered" | "failed" | "cancelled";
  failure: FailureKind | null;
  detail: string | null;
  retry_after: number | null;
}

export interface ConnectionTest {
  ok: boolean;
  failure: FailureKind | null;
  detail: string | null;
  retry_after: number | null;
  latency_ms: number;
}

export interface ProviderImpact {
  id: string;
  label: string;
  /** No other companion uses this provider: its key is erased with the companion. */
  secret_deleted: boolean;
  shared_with: number;
}

export interface DeletionPreview {
  id: string;
  name: string | null;
  conversations: number;
  messages: number;
  memories: number;
  provider: ProviderImpact | null;
}

export interface DeletionReport {
  already_deleted: boolean;
  conversations_removed: number;
  messages_removed: number;
  memories_removed: number;
  secrets_removed: number;
  provider_removed: string | null;
  provider_kept: string | null;
  /** Codes: secret_delete_failed, trash_move_failed, purge_failed, meta_unreadable. */
  warnings: string[];
  residual: string[];
}

export type { MemoryItem, MemoryKind, MemoryState };
