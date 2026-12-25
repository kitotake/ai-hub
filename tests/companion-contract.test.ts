import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import {
  AVAILABILITY_KEYS,
  CONVERSATION_PREFS_KEYS,
  LIMITS,
  MEMORY_ITEM_KEYS,
  MEMORY_SETTINGS_KEYS,
  MEMORY_STATE_KEYS,
  NOTIFICATION_PREFS_KEYS,
  PROFILE_KEYS,
  TIME_WINDOW_KEYS,
  UNAVAILABLE_PERIOD_KEYS,
  VOCABULARY,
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
