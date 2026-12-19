/**
 * AI Companion wire contract: the names, limits and JSON shapes shared with the Rust core
 * (`crates/ai-companion-core`) and the Kotlin mirror (`android/.../core/companion`).
 *
 * `contract/companion/vocabulary.json` is the reference. `tests/companion-contract.test.ts` fails when this
 * file drifts from it, or from the example objects in the other fixtures. To add a value: change the
 * vocabulary first, then each language. The rules themselves (call state machine, availability, age gate,
 * memory) live in the core, not here: the UI shows what the backend decides and never re-implements it.
 */

export const WEEKDAYS = ["mon", "tue", "wed", "thu", "fri", "sat", "sun"] as const;
export const REASONS = [
  "unavailable_period",
  "quiet_hours",
  "day_not_available",
  "outside_preferred_windows",
] as const;
export const NOTIFICATION_KINDS = ["reminder", "encouragement"] as const;
export const AVAILABILITY_ERRORS = [
  "too_many_windows",
  "too_many_periods",
  "window_order",
  "period_order",
  "quiet_hours_empty",
] as const;
export const USER_EVENTS = ["request_call", "confirm_override", "decline", "hang_up"] as const;
export const ASSISTANT_EVENTS = ["propose_call"] as const;
export const SYSTEM_EVENTS = ["connected", "connection_lost", "prompt_expired"] as const;
export const END_REASONS = ["hung_up", "cancelled", "connection_failed", "connection_lost"] as const;
export const RELATIONSHIPS = ["friend", "confidant", "affectionate", "romantic", "neutral"] as const;
export const AGE_STATUSES = ["unknown", "minor", "adult"] as const;
export const AFFECTION_LEVELS = ["low", "medium", "high"] as const;
export const TRAITS = [
  "cheerful",
  "calm",
  "playful",
  "thoughtful",
  "curious",
  "encouraging",
  "gentle",
  "witty",
  "serious",
] as const;
export const SPEAKING_STYLES = ["casual", "warm", "formal"] as const;
export const REPLY_LENGTHS = ["short", "medium", "long"] as const;
export const PROFILE_ERRORS = [
  "invalid_name",
  "backstory_too_long",
  "too_many_traits",
  "duplicate_trait",
  "too_many_nicknames",
  "invalid_nickname",
  "too_many_interests",
  "invalid_interest",
  "requires_adult",
  "affection_too_high",
] as const;
export const MEMORY_KINDS = [
  "name",
  "preference",
  "interest",
  "habit",
  "topic",
  "goal",
  "relational_preference",
] as const;
export const MEMORY_ERRORS = [
  "disabled",
  "kind_not_allowed",
  "invalid_id",
  "duplicate_id",
  "full",
  "invalid_text",
  "not_found",
] as const;

/** Every enumeration, under the key it has in `vocabulary.json`. */
export const VOCABULARY = {
  weekday: WEEKDAYS,
  reason: REASONS,
  notification_kind: NOTIFICATION_KINDS,
  availability_error: AVAILABILITY_ERRORS,
  user_event: USER_EVENTS,
  assistant_event: ASSISTANT_EVENTS,
  system_event: SYSTEM_EVENTS,
  end_reason: END_REASONS,
  relationship: RELATIONSHIPS,
  age_status: AGE_STATUSES,
  affection_level: AFFECTION_LEVELS,
  trait: TRAITS,
  speaking_style: SPEAKING_STYLES,
  reply_length: REPLY_LENGTHS,
  profile_error: PROFILE_ERRORS,
  memory_kind: MEMORY_KINDS,
  memory_error: MEMORY_ERRORS,
} as const;

/** Limits shared with the core (`limits` in `vocabulary.json`), for input fields and counters. */
export const LIMITS = {
  name_chars: 40,
  backstory_chars: 300,
  traits: 4,
  nicknames: 5,
  nickname_chars: 30,
  interests: 10,
  interest_chars: 40,
  availability_windows: 8,
  availability_periods: 50,
  memory_items: 200,
  memory_text_chars: 300,
} as const;

export type Weekday = (typeof WEEKDAYS)[number];
export type Reason = (typeof REASONS)[number];
export type NotificationKind = (typeof NOTIFICATION_KINDS)[number];
export type EndReason = (typeof END_REASONS)[number];
export type Relationship = (typeof RELATIONSHIPS)[number];
export type AgeStatus = (typeof AGE_STATUSES)[number];
export type AffectionLevel = (typeof AFFECTION_LEVELS)[number];
export type Trait = (typeof TRAITS)[number];
export type SpeakingStyle = (typeof SPEAKING_STYLES)[number];
export type ReplyLength = (typeof REPLY_LENGTHS)[number];
export type ProfileError = (typeof PROFILE_ERRORS)[number];
export type MemoryKind = (typeof MEMORY_KINDS)[number];
export type MemoryError = (typeof MEMORY_ERRORS)[number];

/** Call state as the backend reports it. `needs_override:<reason>`: the user must confirm explicitly. */
export type CallStateWire =
  | "idle"
  | "proposed"
  | `needs_override:${Reason}`
  | "connecting"
  | "in_call";

const CALL_STATES: readonly string[] = [
  "idle",
  "proposed",
  "connecting",
  "in_call",
  ...REASONS.map((reason) => `needs_override:${reason}`),
];

export function isCallStateWire(value: unknown): value is CallStateWire {
  return typeof value === "string" && CALL_STATES.includes(value);
}

/** `HH:MM`. */
export interface TimeWindow {
  start: string;
  end: string;
}

/** `AAAA-MM-JJTHH:MM`, half-open: `from` included, `to` excluded. */
export interface UnavailablePeriod {
  from: string;
  to: string;
}

export interface NotificationPrefs {
  reminders: boolean;
  encouragements: boolean;
}

/** Mirrors `Availability` in `ai-companion-core`. Quiet hours may cross midnight (`23:00` to `07:00`). */
export interface Availability {
  days: Weekday[];
  preferred_windows: TimeWindow[];
  unavailable: UnavailablePeriod[];
  quiet_hours: TimeWindow | null;
  notifications: NotificationPrefs;
}

export interface ConversationPrefs {
  reply_length: ReplyLength;
  use_emoji: boolean;
}

/** Mirrors `CompanionProfile` in `ai-companion-core`. Romantic and affectionate need an adult. */
export interface CompanionProfile {
  name: string;
  backstory: string | null;
  relationship: Relationship;
  traits: Trait[];
  affection: AffectionLevel;
  style: SpeakingStyle;
  nicknames: string[];
  interests: string[];
  conversation: ConversationPrefs;
}

export interface MemoryItem {
  id: string;
  kind: MemoryKind;
  text: string;
  /** Unix seconds. */
  updated_at: number;
}

export interface MemorySettings {
  enabled: boolean;
  allowed_kinds: MemoryKind[];
}

export interface MemoryState {
  settings: MemorySettings;
  items: MemoryItem[];
}

/**
 * Runtime key lists, exhaustive by construction: the compiler rejects a missing or extra key. The contract
 * test compares them with the fixtures, which catches a field added on the Rust side only.
 */
type KeyTable<T> = { [K in keyof T]-?: true };

function keysOf<T>(table: KeyTable<T>): (keyof T)[] {
  return Object.keys(table) as (keyof T)[];
}

export const TIME_WINDOW_KEYS = keysOf<TimeWindow>({ start: true, end: true });
export const UNAVAILABLE_PERIOD_KEYS = keysOf<UnavailablePeriod>({ from: true, to: true });
export const NOTIFICATION_PREFS_KEYS = keysOf<NotificationPrefs>({ reminders: true, encouragements: true });
export const AVAILABILITY_KEYS = keysOf<Availability>({
  days: true,
  preferred_windows: true,
  unavailable: true,
  quiet_hours: true,
  notifications: true,
});
export const CONVERSATION_PREFS_KEYS = keysOf<ConversationPrefs>({ reply_length: true, use_emoji: true });
export const PROFILE_KEYS = keysOf<CompanionProfile>({
  name: true,
  backstory: true,
  relationship: true,
  traits: true,
  affection: true,
  style: true,
  nicknames: true,
  interests: true,
  conversation: true,
});
export const MEMORY_ITEM_KEYS = keysOf<MemoryItem>({ id: true, kind: true, text: true, updated_at: true });
export const MEMORY_SETTINGS_KEYS = keysOf<MemorySettings>({ enabled: true, allowed_kinds: true });
export const MEMORY_STATE_KEYS = keysOf<MemoryState>({ settings: true, items: true });
