import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import {
  AVAILABILITY_KEYS,
  CONVERSATION_PREFS_KEYS,
  DEFAULT_VOICE_SETTINGS,
  LIMITS,
  MEMORY_ITEM_KEYS,
  MEMORY_SETTINGS_KEYS,
  MEMORY_STATE_KEYS,
  NOTIFICATION_PREFS_KEYS,
  PROFILE_KEYS,
  SPEAKABLE_KEYS,
  TIME_WINDOW_KEYS,
  UNAVAILABLE_PERIOD_KEYS,
  VOCABULARY,
  VOICE_CAPABILITIES_KEYS,
  VOICE_CHOICE_KEYS,
  VOICE_DESCRIPTOR_KEYS,
  VOICE_SETTINGS_KEYS,
  isCallStateWire,
} from "../src/companion/contract.ts";
import {
  CONVERSATION_KEYS,
  CONVERSATION_LIMITS,
  CONVERSATION_VOCABULARY,
  FAILURE_KINDS,
  MESSAGE_KEYS,
  ROLES,
} from "../src/companion/conversation.ts";

// Les fichiers de contract/companion/ sont le contrat commun à Rust, Kotlin et TypeScript.
// Ici : le TypeScript doit en reprendre exactement le vocabulaire, les limites et les formes.

// eslint-disable-next-line @typescript-eslint/no-explicit-any
type Json = Record<string, any>;

const dir = new URL("../contract/companion/", import.meta.url);

function load(name: string): Json {
  return JSON.parse(readFileSync(new URL(name, dir), "utf8"));
}

const TIME = /^([01]\d|2[0-3]):[0-5]\d$/;
const MOMENT = /^\d{4}-(0[1-9]|1[0-2])-(0[1-9]|[12]\d|3[01])T([01]\d|2[0-3]):[0-5]\d$/;

function assertKeys(value: Json, expected: readonly string[], where: string) {
  assert.deepEqual(Object.keys(value).sort(), [...expected].sort(), where);
}

function oneOf(list: readonly string[], value: unknown, where: string) {
  assert.ok(list.includes(value as string), `${where} : « ${String(value)} » hors vocabulaire`);
}

function assertAvailability(availability: Json, where: string) {
  assertKeys(availability, AVAILABILITY_KEYS, where);
  for (const day of availability.days) oneOf(VOCABULARY.weekday, day, where);
  for (const window of availability.preferred_windows) {
    assertKeys(window, TIME_WINDOW_KEYS, where);
    assert.match(window.start, TIME, where);
    assert.match(window.end, TIME, where);
  }
  for (const period of availability.unavailable) {
    assertKeys(period, UNAVAILABLE_PERIOD_KEYS, where);
    assert.match(period.from, MOMENT, where);
    assert.match(period.to, MOMENT, where);
  }
  if (availability.quiet_hours !== null) {
    assertKeys(availability.quiet_hours, TIME_WINDOW_KEYS, where);
    assert.match(availability.quiet_hours.start, TIME, where);
    assert.match(availability.quiet_hours.end, TIME, where);
  }
  assertKeys(availability.notifications, NOTIFICATION_PREFS_KEYS, where);
  assert.equal(typeof availability.notifications.reminders, "boolean", where);
  assert.equal(typeof availability.notifications.encouragements, "boolean", where);
}

function assertProfile(profile: Json, where: string) {
  assertKeys(profile, PROFILE_KEYS, where);
  assert.equal(typeof profile.name, "string", where);
  assert.ok(profile.backstory === null || typeof profile.backstory === "string", where);
  oneOf(VOCABULARY.relationship, profile.relationship, where);
  for (const trait of profile.traits) oneOf(VOCABULARY.trait, trait, where);
  oneOf(VOCABULARY.affection_level, profile.affection, where);
  oneOf(VOCABULARY.speaking_style, profile.style, where);
  for (const text of [...profile.nicknames, ...profile.interests]) assert.equal(typeof text, "string", where);
  assertKeys(profile.conversation, CONVERSATION_PREFS_KEYS, where);
  oneOf(VOCABULARY.reply_length, profile.conversation.reply_length, where);
  assert.equal(typeof profile.conversation.use_emoji, "boolean", where);
}

test("vocabulary: every enumeration matches vocabulary.json, name and order", () => {
  const { description, limits, ...enumerations } = load("vocabulary.json");
  assert.equal(typeof description, "string");
  assert.deepEqual(Object.keys(VOCABULARY).sort(), Object.keys(enumerations).sort());
  for (const [key, names] of Object.entries(VOCABULARY)) {
    assert.deepEqual([...names], enumerations[key], key);
  }
  assert.deepEqual(LIMITS, limits);
});

test("availability fixtures have exactly the keys and formats of the TypeScript interface", () => {
  const doc = load("availability-cases.json");
  const names = Object.keys(doc.availabilities);
  assert.ok(names.length >= 6);
  for (const name of names) assertAvailability(doc.availabilities[name], name);

  const decisions = ["open", ...VOCABULARY.reason.map((reason) => `needs_override:${reason}`)];
  const notifications = ["allowed", "not_authorized", ...VOCABULARY.reason];
  for (const c of doc.cases) {
    assert.ok(names.includes(c.availability), c.availability);
    assert.match(c.now, MOMENT);
    oneOf(decisions, c.call_gate, c.now);
    oneOf(notifications, c.reminder, c.now);
    oneOf(notifications, c.encouragement, c.now);
  }
});

test("profile fixtures have exactly the keys and values of the TypeScript interface", () => {
  const doc = load("profiles.json");
  let wellFormed = 0;
  for (const c of doc.cases) {
    oneOf(VOCABULARY.age_status, c.age, c.name);
    if (c.expect.ok) {
      assertProfile(c.expect.ok, c.name);
      wellFormed += 1;
    }
    if (c.expect.error && c.expect.error !== "decode") {
      oneOf(VOCABULARY.profile_error, c.expect.error, c.name);
      assertProfile(c.input, c.name);
      wellFormed += 1;
    }
  }
  assert.ok(wellFormed >= 40, `${wellFormed} profils bien formés`);
  for (const [age, relationships] of Object.entries<string[]>(doc.allowed_relationships)) {
    oneOf(VOCABULARY.age_status, age, "allowed_relationships");
    for (const relationship of relationships) oneOf(VOCABULARY.relationship, relationship, age);
  }
});

test("memory fixtures have exactly the keys and values of the TypeScript interface", () => {
  const doc = load("memory-state.json");
  for (const [name, state] of Object.entries<Json>(doc.states)) {
    assertKeys(state, MEMORY_STATE_KEYS, name);
    assertKeys(state.settings, MEMORY_SETTINGS_KEYS, name);
    assert.equal(typeof state.settings.enabled, "boolean", name);
    for (const kind of state.settings.allowed_kinds) oneOf(VOCABULARY.memory_kind, kind, name);
    for (const item of state.items) {
      assertKeys(item, MEMORY_ITEM_KEYS, name);
      oneOf(VOCABULARY.memory_kind, item.kind, name);
      assert.equal(typeof item.text, "string", name);
      assert.ok(Number.isInteger(item.updated_at), name);
    }
  }
});

test("call transitions: only vocabulary names, and a call starts only on a user event", () => {
  const rows: Json[] = load("call-transitions.json").rows;
  const events = [
    ...VOCABULARY.user_event.map((name) => `user.${name}`),
    ...VOCABULARY.assistant_event.map((name) => `assistant.${name}`),
    ...VOCABULARY.system_event.map((name) => `system.${name}`),
  ];
  const actions = ["none", "dial", ...VOCABULARY.end_reason.map((reason) => `teardown:${reason}`)];
  const gates = ["any", "open", ...VOCABULARY.reason.map((reason) => `needs_override:${reason}`)];

  for (const row of rows) {
    assert.ok(isCallStateWire(row.state), row.state);
    oneOf(events, row.event, row.state);
    oneOf(gates, row.gate, row.state);
    if (row.outcome === "moved") {
      assert.ok(isCallStateWire(row.next), row.next);
      oneOf(actions, row.action, row.state);
    } else {
      assert.equal(row.outcome, "ignored");
    }
  }
  // La règle obligatoire du cahier des charges, énoncée sur le fichier lui-même.
  const dials = rows.filter((row) => row.action === "dial");
  assert.ok(dials.length >= 3);
  for (const row of dials) assert.ok(row.event.startsWith("user."), `${row.event} lance un appel`);
});

test("isCallStateWire accepts the five states and nothing else", () => {
  for (const state of ["idle", "proposed", "connecting", "in_call", "needs_override:quiet_hours"]) {
    assert.ok(isCallStateWire(state), state);
  }
  for (const bad of ["needs_override", "needs_override:nope", "calling", "", "Idle", null, 3]) {
    assert.equal(isCallStateWire(bad), false, String(bad));
  }
});

// ---- voix (phase 4)

/** La forme que Rust (serde) exige : ni clé en trop ou en moins, ni type ou valeur hors vocabulaire. */
function isVoiceSettingsShape(value: unknown): boolean {
  if (typeof value !== "object" || value === null || Array.isArray(value)) return false;
  const v = value as Json;
  if (JSON.stringify(Object.keys(v).sort()) !== JSON.stringify([...VOICE_SETTINGS_KEYS].sort())) return false;
  const unsigned = (x: unknown, max: number) => Number.isInteger(x) && (x as number) >= 0 && (x as number) <= max;
  return (
    (v.voice_id === null || typeof v.voice_id === "string") &&
    unsigned(v.rate_percent, 65535) &&
    unsigned(v.pitch_percent, 65535) &&
    unsigned(v.volume_percent, 65535) &&
    (VOCABULARY.input_mode as readonly string[]).includes(v.input_mode) &&
    typeof v.read_replies_aloud === "boolean" &&
    typeof v.allow_cloud === "boolean" &&
    unsigned(v.acknowledged_notice, 255)
  );
}

const size = (text: string) => Array.from(text).length;

test("voice settings fixtures: the TypeScript shape and defaults match, and « decode » means ill-shaped", () => {
  const doc = load("voice-settings.json");
  let accepted = 0;
  for (const c of doc.cases) {
    const wellShaped = isVoiceSettingsShape(c.input);
    if (c.expect.error === "decode") {
      assert.equal(wellShaped, false, `${c.name} : devrait être rejeté dès la forme`);
      continue;
    }
    assert.ok(wellShaped, c.name);
    if (c.expect.ok) {
      assert.deepEqual(c.expect.ok, c.input, `${c.name} : la validation ne réécrit rien`);
      accepted += 1;
    } else {
      oneOf(VOCABULARY.voice_error, c.expect.error, c.name);
    }
  }
  assert.ok(accepted >= 15, `${accepted} réglages acceptés`);
  const defaults = doc.cases.find((c: Json) => c.name === "defaults");
  assert.deepEqual(DEFAULT_VOICE_SETTINGS, defaults.expect.ok);
  assert.equal(DEFAULT_VOICE_SETTINGS.acknowledged_notice === LIMITS.voice_notice_version, false);
});

test("voice selection fixtures: shapes, vocabulary, and the rules they state", () => {
  const doc = load("voice-selection.json");
  for (const [name, settings] of Object.entries<Json>(doc.settings)) assert.ok(isVoiceSettingsShape(settings), name);
  for (const [name, caps] of Object.entries<Json>(doc.capabilities)) {
    assertKeys(caps, VOICE_CAPABILITIES_KEYS, name);
    assert.equal(typeof caps.speech_output, "boolean", name);
    if (caps.speech_input !== null) oneOf(VOCABULARY.processing, caps.speech_input, name);
    for (const voice of caps.voices) {
      assertKeys(voice, VOICE_DESCRIPTOR_KEYS, name);
      for (const key of ["id", "name", "language"]) assert.equal(typeof voice[key], "string", name);
      oneOf(VOCABULARY.processing, voice.processing, name);
      oneOf(VOCABULARY.voice_quality, voice.quality, name);
    }
  }

  assert.ok(doc.choose.length >= 15);
  for (const c of doc.choose) {
    const settings = doc.settings[c.settings];
    const voices: Json[] = doc.capabilities[c.capabilities].voices;
    assert.equal(typeof c.language, "string", c.name);
    if (c.expect === null) continue;
    assertKeys(c.expect, VOICE_CHOICE_KEYS, c.name);
    oneOf(VOCABULARY.choice_basis, c.expect.basis, c.name);
    const chosen = voices.find((voice) => voice.id === c.expect.voice_id);
    assert.ok(chosen, `${c.name} : voix inconnue du catalogue`);
    // Règle de confidentialité : sans accord de l'utilisateur, jamais de voix en ligne.
    if (!settings.allow_cloud) assert.equal(chosen.processing, "on_device", c.name);
    // Une voix enregistrée, quand elle est retenue, est celle de l'utilisateur.
    if (c.expect.basis === "saved") assert.equal(c.expect.voice_id, settings.voice_id, c.name);
    else assert.notEqual(c.expect.voice_id, undefined);
  }

  assert.ok(doc.readiness.length >= 12);
  for (const c of doc.readiness) {
    const settings = doc.settings[c.settings];
    assert.equal(typeof c.call_active, "boolean", c.name);
    if (c.expect !== null) oneOf(VOCABULARY.voice_block, c.expect, c.name);
    // L'information passe avant tout le reste.
    if (settings.acknowledged_notice !== LIMITS.voice_notice_version) {
      assert.equal(c.expect, "notice_not_acknowledged", c.name);
    }
    if (c.expect === null) assert.equal(c.call_active, false, `${c.name} : jamais prêt pendant un appel`);
  }

  assert.ok(doc.read_aloud.length >= 6);
  for (const c of doc.read_aloud) {
    oneOf(VOCABULARY.speech_origin, c.origin, c.name);
    assert.equal(typeof c.expect, "boolean", c.name);
    // La règle : seule la réponse à l'utilisateur est lue, jamais un rappel ni un message spontané.
    if (c.origin !== "reply_to_user") assert.equal(c.expect, false, c.name);
  }
});

test("voice transitions: only vocabulary names, complete, and the microphone is open exactly while listening", () => {
  const rows: Json[] = load("voice-transitions.json").rows;
  const events = [
    ...VOCABULARY.voice_user_event.map((name) => `user.${name}`),
    ...VOCABULARY.voice_assistant_event.map((name) => `assistant.${name}`),
    ...VOCABULARY.voice_system_event.map((name) => `system.${name}`),
  ];
  const modes = ["any", ...VOCABULARY.input_mode];
  const covered = new Set<string>();

  for (const row of rows) {
    const where = `${row.state} ${row.event} ${row.mode} ${row.may_start}`;
    oneOf(VOCABULARY.voice_state, row.state, where);
    oneOf(events, row.event, where);
    oneOf(modes, row.mode, where);
    assert.ok(row.may_start === "any" || typeof row.may_start === "boolean", where);
    for (const mode of row.mode === "any" ? VOCABULARY.input_mode : [row.mode]) {
      for (const permission of row.may_start === "any" ? [true, false] : [row.may_start]) {
        const key = `${row.state}|${row.event}|${mode}|${permission}`;
        assert.ok(!covered.has(key), `ligne en double : ${key}`);
        covered.add(key);
      }
    }

    if (row.outcome !== "moved") {
      assert.equal(row.outcome, "ignored", where);
      continue;
    }
    oneOf(VOCABULARY.voice_state, row.next, where);
    for (const action of row.actions) oneOf(VOCABULARY.voice_action, action, where);
    const has = (action: string) => row.actions.includes(action);

    // Le micro est ouvert si et seulement si l'état est « listening ».
    let mic = row.state === "listening";
    for (const action of row.actions) {
      if (action === "start_capture") mic = true;
      if (action === "finish_capture" || action === "abort_capture") mic = false;
    }
    assert.equal(mic, row.next === "listening", `micro : ${where}`);
    // Même chose pour la parole, qui s'arrête d'elle-même sur « speech_finished ».
    let speaking = row.state === "speaking";
    for (const action of row.actions) {
      if (action === "speak") speaking = true;
      if (action === "stop_speaking") speaking = false;
    }
    if (row.event === "system.speech_finished") speaking = false;
    assert.equal(speaking, row.next === "speaking", `parole : ${where}`);

    // Le micro ne s'ouvre que sur l'utilisateur, ou, en mains libres, après une lecture terminée.
    if (has("start_capture")) {
      const handsFreeTurn =
        row.state === "speaking" && row.event === "system.speech_finished" && row.mode === "hands_free";
      assert.ok(row.event.startsWith("user.") || handsFreeTurn, `${where} ouvre le micro sans l'utilisateur`);
    }
    // La parole ne démarre que sur la réponse attendue.
    if (has("speak")) assert.deepEqual([row.state, row.event], ["thinking", "assistant.reply_ready"], where);
    // Une réponse de l'assistante n'a d'effet que pendant l'attente de réponse.
    if (row.event.startsWith("assistant.")) assert.equal(row.state, "thinking", where);
    assert.equal(has("send_transcript"), row.next === "thinking", where);
    assert.equal(has("end_session"), row.next === "off", where);
    if (row.state === "off") {
      assert.equal(row.event, "user.start_voice", where);
      assert.equal(row.may_start, true, where);
    }
  }

  // Aucune combinaison n'est laissée au hasard.
  const expected = new Set<string>();
  for (const state of VOCABULARY.voice_state)
    for (const event of events)
      for (const mode of VOCABULARY.input_mode)
        for (const permission of [true, false]) expected.add(`${state}|${event}|${mode}|${permission}`);
  assert.deepEqual([...covered].sort(), [...expected].sort());
  assert.equal(covered.size, 6 * 14 * 2 * 2);
});

test("speakable fixtures: chunks respect the shared limits and never carry what must not be read", () => {
  const doc = load("speakable-cases.json");
  assert.ok(doc.cases.length >= 50);
  let truncated = 0;
  for (const c of doc.cases) {
    assertKeys({ chunks: c.chunks, truncated: c.truncated }, SPEAKABLE_KEYS, c.name);
    assert.equal(typeof c.input, "string", c.name);
    assert.equal(typeof c.truncated, "boolean", c.name);
    let total = 0;
    for (const chunk of c.chunks as string[]) {
      assert.ok(chunk.length > 0 && chunk === chunk.trim(), `${c.name} : morceau vide ou mal nettoyé`);
      assert.ok(size(chunk) <= LIMITS.speech_chunk_chars, `${c.name} : morceau trop long`);
      assert.doesNotMatch(chunk, /```|https?:\/\/|\*\*|~~/i, c.name);
      total += size(chunk);
    }
    assert.ok(total <= LIMITS.speech_max_chars, `${c.name} : lecture trop longue`);
    // Abrégée seulement si le morceau suivant ne tenait plus.
    if (c.truncated) {
      assert.ok(total > LIMITS.speech_max_chars - LIMITS.speech_chunk_chars, `${c.name} : abrégée trop tôt`);
      truncated += 1;
    }
  }
  assert.ok(truncated >= 1, "aucun cas de lecture abrégée");
});

test("conversation: vocabulary and limits match conversation-cases.json", () => {
  const doc = load("conversation-cases.json");
  assert.equal(typeof doc.description, "string");
  assert.deepEqual(Object.keys(CONVERSATION_VOCABULARY).sort(), Object.keys(doc.vocabulary).sort());
  for (const [key, names] of Object.entries(CONVERSATION_VOCABULARY)) {
    assert.deepEqual([...names], doc.vocabulary[key], key);
  }
  assert.deepEqual(CONVERSATION_LIMITS, doc.limits);
});

test("conversation: the example message and conversation have exactly the keys of the TypeScript interfaces", () => {
  const { example } = load("conversation-cases.json");
  const assertMessage = (message: Json, where: string) => {
    assertKeys(message, MESSAGE_KEYS, where);
    oneOf(CONVERSATION_VOCABULARY.role, message.role, where);
    oneOf(CONVERSATION_VOCABULARY.message_status, message.status, where);
    assert.ok(message.failure === null || FAILURE_KINDS.includes(message.failure), where);
    assert.equal(typeof message.text, "string", where);
    assert.ok(Number.isInteger(message.created_at), where);
  };
  assertMessage(example.message, "message");
  assertKeys(example.conversation, CONVERSATION_KEYS, "conversation");
  assert.ok(example.conversation.messages.length >= 3);
  for (const message of example.conversation.messages) assertMessage(message, example.conversation.id);
});

test("conversation: context cases only use the shared vocabulary", () => {
  const doc = load("conversation-cases.json");
  assert.ok(doc.context_cases.length >= 4);
  for (const c of doc.context_cases) {
    for (const m of [...(c.messages ?? []), ...(c.generate ? [c.generate.last] : [])]) {
      oneOf(CONVERSATION_VOCABULARY.role, m.role, c.name);
      oneOf(CONVERSATION_VOCABULARY.message_status, m.status, c.name);
    }
  }
  for (const c of [...doc.user_text_cases, ...doc.reply_cases]) {
    if (c.expect.error) oneOf(CONVERSATION_VOCABULARY.conversation_error, c.expect.error, c.name);
  }
});

test("openai wire: cases only use the shared vocabulary", () => {
  const doc = load("openai-wire-cases.json");
  assert.equal(typeof doc.description, "string");
  for (const c of doc.request_cases) {
    for (const m of c.messages) oneOf(ROLES, m.role, c.name);
    assert.equal(c.expect.stream, false, c.name);
  }
  for (const c of doc.status_cases) oneOf(FAILURE_KINDS, c.kind, String(c.status));
  const wireErrors = ["invalid_json", "no_choice", "empty_reply"];
  for (const c of doc.response_cases) if (c.expect.error) oneOf(wireErrors, c.expect.error, c.name);
});
