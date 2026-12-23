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
export const PROCESSINGS = ["on_device", "cloud"] as const;
export const VOICE_QUALITIES = ["standard", "enhanced"] as const;
export const INPUT_MODES = ["push_to_talk", "hands_free"] as const;
export const SPEECH_ORIGINS = ["reply_to_user", "notification", "unprompted"] as const;
export const VOICE_ERRORS = [
  "invalid_voice_id",
  "rate_out_of_range",
  "pitch_out_of_range",
  "volume_out_of_range",
] as const;
export const VOICE_BLOCKS = [
  "notice_not_acknowledged",
  "call_in_progress",
  "no_speech_output",
  "no_speech_input",
  "cloud_not_allowed",
  "no_voice",
] as const;
export const CHOICE_BASES = ["saved", "automatic", "fallback"] as const;
export const VOICE_USER_EVENTS = [
  "start_voice",
  "start_listening",
  "stop_listening",
  "interrupt",
  "end_voice",
] as const;
export const VOICE_ASSISTANT_EVENTS = ["reply_ready"] as const;
export const VOICE_SYSTEM_EVENTS = [
  "transcript_ready",
  "transcript_empty",
  "speech_finished",
  "silence_timeout",
  "utterance_limit",
  "idle_timeout",
  "permission_denied",
  "engine_failed",
] as const;
export const VOICE_STATES = ["off", "ready", "listening", "transcribing", "thinking", "speaking"] as const;
export const VOICE_ACTIONS = [
  "start_capture",
  "finish_capture",
  "abort_capture",
  "send_transcript",
  "speak",
  "stop_speaking",
  "end_session",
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
  processing: PROCESSINGS,
  voice_quality: VOICE_QUALITIES,
  input_mode: INPUT_MODES,
  speech_origin: SPEECH_ORIGINS,
  voice_error: VOICE_ERRORS,
  voice_block: VOICE_BLOCKS,
  choice_basis: CHOICE_BASES,
  voice_user_event: VOICE_USER_EVENTS,
  voice_assistant_event: VOICE_ASSISTANT_EVENTS,
  voice_system_event: VOICE_SYSTEM_EVENTS,
  voice_state: VOICE_STATES,
  voice_action: VOICE_ACTIONS,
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
  voice_rate_min_percent: 50,
  voice_rate_max_percent: 200,
  voice_pitch_min_percent: 50,
  voice_pitch_max_percent: 150,
  voice_volume_min_percent: 10,
  voice_volume_max_percent: 100,
  voice_id_chars: 200,
  voice_notice_version: 1,
  voice_silence_timeout_secs: 8,
  voice_utterance_limit_secs: 60,
  voice_idle_timeout_secs: 300,
  speech_chunk_chars: 200,
  speech_max_chars: 4000,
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
export type Processing = (typeof PROCESSINGS)[number];
export type VoiceQuality = (typeof VOICE_QUALITIES)[number];
export type InputMode = (typeof INPUT_MODES)[number];
export type SpeechOrigin = (typeof SPEECH_ORIGINS)[number];
export type VoiceError = (typeof VOICE_ERRORS)[number];
export type VoiceBlock = (typeof VOICE_BLOCKS)[number];
export type ChoiceBasis = (typeof CHOICE_BASES)[number];
export type VoiceUserEvent = (typeof VOICE_USER_EVENTS)[number];
export type VoiceAssistantEvent = (typeof VOICE_ASSISTANT_EVENTS)[number];
export type VoiceSystemEvent = (typeof VOICE_SYSTEM_EVENTS)[number];
export type VoiceState = (typeof VOICE_STATES)[number];
export type VoiceAction = (typeof VOICE_ACTIONS)[number];

/** A voice event as the backend names it: `<origin>.<name>`. */
export type VoiceEventWire =
  | `user.${VoiceUserEvent}`
  | `assistant.${VoiceAssistantEvent}`
  | `system.${VoiceSystemEvent}`;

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
 * Mirrors `VoiceSettings` in `ai-companion-core`. Percentages: 100 is normal. `acknowledged_notice` is the version
 * of the information the user has read (`LIMITS.voice_notice_version` is the current one). Audio is never kept:
 * there is no field for it.
 */
export interface VoiceSettings {
  /** The platform's identifier for the chosen voice; `null`: pick automatically. */
  voice_id: string | null;
  rate_percent: number;
  pitch_percent: number;
  volume_percent: number;
  input_mode: InputMode;
  /** Read replies aloud in the written conversation (they always are in a voice conversation). */
  read_replies_aloud: boolean;
  /** Accepts that an online service processes the microphone audio or the text to read. */
  allow_cloud: boolean;
  acknowledged_notice: number;
}

/** The most prudent settings: automatic voice, normal speech, push to talk, nothing online, notice unread. */
export const DEFAULT_VOICE_SETTINGS: VoiceSettings = {
  voice_id: null,
  rate_percent: 100,
  pitch_percent: 100,
  volume_percent: 100,
  input_mode: "push_to_talk",
  read_replies_aloud: false,
  allow_cloud: false,
  acknowledged_notice: 0,
};

/** One voice the platform can speak with. */
export interface VoiceDescriptor {
  /** Opaque, specific to this device. */
  id: string;
  name: string;
  /** BCP 47 (`fr-FR`); `fr_FR` is accepted. */
  language: string;
  processing: Processing;
  quality: VoiceQuality;
}

/** What the platform can do, announced to the core. */
export interface VoiceCapabilities {
  speech_output: boolean;
  /** Where speech recognition runs; `null`: it cannot. */
  speech_input: Processing | null;
  voices: VoiceDescriptor[];
}

export interface VoiceChoice {
  voice_id: string;
  basis: ChoiceBasis;
}

/** What to read aloud, in order; `truncated`: the displayed reply is longer than what is read. */
export interface Speakable {
  chunks: string[];
  truncated: boolean;
}

/** An accepted voice transition: the next state and what the platform must do, in order. */
export interface VoiceStep {
  next: VoiceState;
  actions: VoiceAction[];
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
export const VOICE_SETTINGS_KEYS = keysOf<VoiceSettings>({
  voice_id: true,
  rate_percent: true,
  pitch_percent: true,
  volume_percent: true,
  input_mode: true,
  read_replies_aloud: true,
  allow_cloud: true,
  acknowledged_notice: true,
});
export const VOICE_DESCRIPTOR_KEYS = keysOf<VoiceDescriptor>({
  id: true,
  name: true,
  language: true,
  processing: true,
  quality: true,
});
export const VOICE_CAPABILITIES_KEYS = keysOf<VoiceCapabilities>({
  speech_output: true,
  speech_input: true,
  voices: true,
});
export const VOICE_CHOICE_KEYS = keysOf<VoiceChoice>({ voice_id: true, basis: true });
export const SPEAKABLE_KEYS = keysOf<Speakable>({ chunks: true, truncated: true });
export const VOICE_STEP_KEYS = keysOf<VoiceStep>({ next: true, actions: true });
