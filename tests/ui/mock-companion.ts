// In-memory AI Companion backend for the UI tests. It mirrors the rules and the error codes of the Rust
// commands (src-tauri/src/companion.rs and the store/runtime crates); the Rust tests are the reference.
// Never imported by the production bundles: the build aliases `@tauri-apps/api/core` to the mock only in tests.
/* eslint-disable @typescript-eslint/no-explicit-any */
import voiceTransitions from "../../contract/companion/voice-transitions.json";
import { DEFAULT_VOICE_SETTINGS, type VoiceSettings } from "../../src/companion/contract";

const w = window as any;
const ALL_KINDS = ["name", "preference", "interest", "habit", "topic", "goal", "relational_preference"];
const uuid = (): string => crypto.randomUUID();
const now = (): number => Math.floor(Date.now() / 1000);
const sleep = (ms: number) => new Promise<void>((r) => setTimeout(r, ms));
const clone = <T,>(v: T): T => structuredClone(v);

type Script =
  | { kind: "reply"; text: string; delay?: number }
  | { kind: "fail"; failure: string; detail?: string; retry_after?: number; delay?: number }
  | { kind: "hang" };

interface Memory { settings: { enabled: boolean; allowed_kinds: string[] }; items: Array<{ id: string; kind: string; text: string; updated_at: number }> }
interface Companion { id: string; profile: any | null; memory: Memory; voice: VoiceSettings }
interface Provider { id: string; label: string; kind: string; base_url: string; model: string; consent: { host: string; at: number } | null }
interface Inflight { companionId: string; conversationId: string; messageId: string; cancel: () => void }

const db = {
  companions: new Map<string, Companion>(),
  order: [] as string[],
  active: null as string | null,
  providers: [] as Provider[],
  bindings: new Map<string, string>(),
  keys: new Set<string>(),
  conversations: new Map<string, any[]>(),
  inflight: new Map<string, Inflight>(),
  notices: [] as string[],
};
const knobs = {
  scripts: [] as Script[],
  defaultReply: "Je suis là, raconte-moi.",
  replyDelay: 15,
  secretStore: true,
  testResult: null as any,
  lastSystemMemory: [] as string[],
};
type TransitionRow = { state: string; event: string; mode: string; may_start: boolean | string; outcome: string; next?: string; actions?: string[] };
export const voiceScript = {
  readiness: null as string | null,
  choice: undefined as unknown,
  reply: (_: Record<string, any>): unknown => { throw "no_provider"; },
};

const emptyMemory = (): Memory => ({ settings: { enabled: false, allowed_kinds: [...ALL_KINDS] }, items: [] });

function companion(id: string): Companion {
  const c = db.companions.get(id);
  if (!c) throw "not_found";
  return c;
}

function normalizeProfile(profile: any): any {
  const name = String(profile?.name ?? "").replace(/\s+/g, " ").trim();
  if (!name || [...name].length > 40) throw "invalid: profile:invalid_name";
  if (["affectionate", "romantic"].includes(profile.relationship)) throw "invalid: profile:requires_adult";
  if (profile.affection === "high") throw "invalid: profile:affection_too_high";
  if ((profile.traits ?? []).length > 4) throw "invalid: profile:too_many_traits";
  if ((profile.backstory ?? "").length > 300) throw "invalid: profile:backstory_too_long";
  return { ...clone(profile), name };
}

function hostOf(url: string): { url: string; host: string; loopback: boolean } {
  let u: URL;
  try { u = new URL(url.trim()); } catch { throw "invalid: invalid_url"; }
  if (!["http:", "https:"].includes(u.protocol)) throw "invalid: invalid_url";
  if (u.username || u.password) throw "invalid: url_has_credentials";
  if (u.search || u.hash) throw "invalid: invalid_url";
  const host = u.hostname.toLowerCase();
  const loopback = host === "localhost" || host.endsWith(".localhost") || host === "127.0.0.1" || host === "[::1]";
  if (u.protocol === "http:" && !loopback) throw "invalid: insecure_url";
  return { url: `${u.origin}${u.pathname.replace(/\/+$/, "")}`, host, loopback };
}

function providerView(p: Provider) {
  const hasKey = db.keys.has(p.id);
  let consentValid = false;
  try { consentValid = !!p.consent && p.consent.host === hostOf(p.base_url).host; } catch { /* invalid url */ }
  return { ...clone(p), has_key: hasKey, consent_valid: consentValid };
}

function provider(id: string): Provider {
  const p = db.providers.find((x) => x.id === id);
  if (!p) throw "not_found";
  return p;
}

function references(providerId: string): number {
  return [...db.bindings.values()].filter((p) => p === providerId).length;
}

function summaries() {
  const active = db.active && db.companions.has(db.active) ? db.active : db.order[0] ?? null;
  return db.order.map((id) => {
    const c = db.companions.get(id)!;
    return { id, name: c.profile?.name ?? null, relationship: c.profile?.relationship ?? null, provider_id: db.bindings.get(id) ?? null, active: id === active, needs_repair: null };
  });
}

function overview() {
  const list = summaries();
  return {
    companions: list,
    active_id: list.find((c) => c.active)?.id ?? null,
    notices: [...db.notices],
    secret_store: knobs.secretStore,
    age_status: "unknown",
    allowed_relationships: ["friend", "confidant", "neutral"],
    max_affection: "medium",
  };
}

function mem(id: string, edit: (m: Memory) => void): Memory {
  const c = companion(id);
  edit(c.memory);
  return clone(c.memory);
}

const memError = (code: string) => `invalid: memory: ${code}`;

function cleanText(raw: string): string {
  return String(raw ?? "").replace(/\r\n/g, "\n").split("\n").map((l) => l.replace(/\s+/g, " ").trim()).join("\n").replace(/\n{3,}/g, "\n\n").trim();
}

function convOf(companionId: string, conversationId: string): any {
  const conv = (db.conversations.get(companionId) ?? []).find((c) => c.id === conversationId);
  if (!conv) throw "not_found";
  return conv;
}

function messageCount(companionId: string): { conversations: number; messages: number } {
  const list = db.conversations.get(companionId) ?? [];
  return { conversations: list.length, messages: list.reduce((n, c) => n + c.messages.length, 0) };
}

function result(conv: any, status: string, extra: Record<string, unknown> = {}) {
  return { conversation: clone(conv), status, failure: null, detail: null, retry_after: null, ...extra };
}

async function runSend(requestId: string, companionId: string, conv: any, messageId: string): Promise<any> {
  const script: Script = knobs.scripts.shift() ?? { kind: "reply", text: knobs.defaultReply, delay: knobs.replyDelay };
  const c = companion(companionId);
  knobs.lastSystemMemory = c.memory.settings.enabled
    ? c.memory.items.filter((i) => c.memory.settings.allowed_kinds.includes(i.kind)).map((i) => i.text)
    : [];
  let cancelled = false;
  let wake: () => void = () => undefined;
  const cancelSignal = new Promise<void>((resolve) => { wake = resolve; });
  db.inflight.set(requestId, { companionId, conversationId: conv.id, messageId, cancel: () => { cancelled = true; wake(); } });
  const user = () => conv.messages.find((m: any) => m.id === messageId);
  try {
    if (script.kind === "hang") await cancelSignal;
    else await Promise.race([sleep(script.delay ?? knobs.replyDelay), cancelSignal]);
    if (cancelled) { user().status = "cancelled"; user().failure = null; return result(conv, "cancelled"); }
    if (script.kind === "fail") {
      user().status = "failed"; user().failure = script.failure;
      return result(conv, "failed", { failure: script.failure, detail: script.detail ?? null, retry_after: script.retry_after ?? null });
    }
    if (script.kind === "reply") {
      user().status = "answered"; user().failure = null;
      conv.messages.push({ id: uuid(), role: "companion", text: script.text, created_at: now(), status: "answered", failure: null });
      conv.updated_at = now();
      return result(conv, "answered");
    }
    return result(conv, "cancelled");
  } finally {
    db.inflight.delete(requestId);
  }
}

function preflight(companionId: string) {
  const c = companion(companionId);
  if (!c.profile) throw "no_profile";
  const pid = db.bindings.get(companionId);
  const p = pid ? db.providers.find((x) => x.id === pid) : undefined;
  if (!p) throw "no_provider";
  if (!providerView(p).consent_valid) throw "no_consent";
  if ([...db.inflight.values()].some((i) => i.companionId === companionId)) throw "busy";
}

export const companionCommands: Record<string, (a: any) => any> = {
  open_companion_window: () => undefined,
  list_companions: () => overview(),
  create_companion: (a) => {
    const profile = a.profile ? normalizeProfile(a.profile) : null;
    if (db.order.length >= 10) throw "limit: companions";
    const id = a.id ?? uuid();
    db.companions.set(id, { id, profile, memory: emptyMemory(), voice: clone(DEFAULT_VOICE_SETTINGS) });
    db.order.push(id);
    if (!db.active) db.active = id;
    if (db.providers.length === 1) db.bindings.set(id, db.providers[0].id);
    return id;
  },
  set_active_companion: (a) => { companion(a.companionId); db.active = a.companionId; },
  get_companion_state: (a) => { const c = companion(a.companionId); return clone({ profile: c.profile, memory: c.memory, voice: c.voice }); },
  save_companion_profile: (a) => { const c = companion(a.companionId); c.profile = normalizeProfile(a.profile); return clone({ profile: c.profile, memory: c.memory, voice: c.voice }); },
  save_companion_voice: (a) => { const c = companion(a.companionId); c.voice = clone(a.voice); return clone({ profile: c.profile, memory: c.memory, voice: c.voice }); },
  companion_voice_readiness: () => voiceScript.readiness,
  companion_choose_voice: (a) => {
    if (voiceScript.choice !== undefined) return voiceScript.choice;
    const voices = a.capabilities.voices as Array<{ id: string }>;
    const saved = voices.find((v) => v.id === a.settings.voice_id);
    return saved ? { voice_id: saved.id, basis: "saved" } : voices[0] ? { voice_id: voices[0].id, basis: "automatic" } : null;
  },
  companion_may_read_aloud: (a) => a.origin === "reply_to_user" && a.settings.read_replies_aloud === true,
  companion_voice_step: (a) => {
    const rows = (voiceTransitions as { rows: TransitionRow[] }).rows;
    const row = rows.find((r) => r.state === a.state && r.event === a.event && (r.mode === "any" || r.mode === a.mode) && (r.may_start === "any" || r.may_start === a.mayStart));
    if (!row) throw `Unknown voice event: ${a.event}`;
    return row.outcome === "moved" ? { next: row.next, actions: row.actions } : null;
  },
  companion_speakable: (a) => ({ chunks: String(a.text).split(/\n+/).map((line) => line.replace(/[*_`#>]/g, "").trim()).filter(Boolean), truncated: false }),
  companion_reply: (a) => voiceScript.reply(a),
  set_companion_memory_enabled: (a) => mem(a.companionId, (m) => { m.settings.enabled = a.enabled; }),
  set_companion_memory_kind_allowed: (a) => mem(a.companionId, (m) => {
    const set = new Set(m.settings.allowed_kinds);
    if (a.allowed) set.add(a.kind); else set.delete(a.kind);
    m.settings.allowed_kinds = ALL_KINDS.filter((k) => set.has(k));
  }),
  add_companion_memory: (a) => mem(a.companionId, (m) => {
    if (!m.settings.enabled) throw memError("disabled");
    if (!m.settings.allowed_kinds.includes(a.kind)) throw memError("kind_not_allowed");
    const text = cleanText(a.text).replace(/\n/g, " ");
    if (!text || [...text].length > 300) throw memError("invalid_text");
    if (m.items.length >= 200) throw memError("full");
    m.items.push({ id: uuid(), kind: a.kind, text, updated_at: now() });
  }).items,
  update_companion_memory: (a) => mem(a.companionId, (m) => {
    const item = m.items.find((i) => i.id === a.memoryId);
    if (!item) throw memError("not_found");
    const text = cleanText(a.text).replace(/\n/g, " ");
    if (!text || [...text].length > 300) throw memError("invalid_text");
    item.text = text; item.updated_at = now();
  }).items,
  delete_companion_memory: (a) => mem(a.companionId, (m) => {
    if (!m.items.some((i) => i.id === a.memoryId)) throw memError("not_found");
    m.items = m.items.filter((i) => i.id !== a.memoryId);
  }).items,
  clear_companion_memory: (a) => mem(a.companionId, (m) => { m.items = []; }).items,

  list_providers: () => db.providers.map(providerView),
  save_provider: (a) => {
    const input = a.input;
    const label = cleanText(input.label);
    const model = cleanText(input.model);
    if (!label || [...label].length > 40) throw "invalid: invalid_label";
    const base = hostOf(input.base_url);
    if (!model || model.includes(" ") || [...model].length > 100) throw "invalid: invalid_model";
    if (input.id) {
      const p = provider(input.id);
      if (p.consent && p.consent.host !== base.host) p.consent = null;
      Object.assign(p, { label, model, base_url: base.url });
      return providerView(p);
    }
    if (db.providers.length >= 5) throw "limit: providers";
    const p: Provider = { id: uuid(), label, kind: "openai_compatible", base_url: base.url, model, consent: null };
    db.providers.push(p);
    if (db.providers.length === 1) for (const id of db.order) if (!db.bindings.has(id)) db.bindings.set(id, p.id);
    return providerView(p);
  },
  delete_provider: (a) => {
    provider(a.providerId);
    db.providers = db.providers.filter((p) => p.id !== a.providerId);
    for (const [k, v] of [...db.bindings]) if (v === a.providerId) db.bindings.delete(k);
    db.keys.delete(a.providerId);
    return [];
  },
  set_provider_key: (a) => {
    const key = String(a.key ?? "").trim();
    if (!key || [...key].length > 500) throw "invalid: key";
    provider(a.providerId);
    if (!knobs.secretStore) throw "secret_store: secret_store_unsupported";
    db.keys.add(a.providerId);
  },
  clear_provider_key: (a) => { provider(a.providerId); db.keys.delete(a.providerId); },
  bind_companion_provider: (a) => {
    companion(a.companionId);
    if (a.providerId === null) db.bindings.delete(a.companionId);
    else { provider(a.providerId); db.bindings.set(a.companionId, a.providerId); }
  },
  grant_provider_consent: (a) => { const p = provider(a.providerId); p.consent = { host: hostOf(p.base_url).host, at: now() }; return providerView(p); },
  revoke_provider_consent: (a) => { const p = provider(a.providerId); p.consent = null; return providerView(p); },
  test_provider_connection: async (a) => {
    const p = provider(a.providerId);
    if (!providerView(p).consent_valid) throw "no_consent";
    await sleep(10);
    return knobs.testResult ?? { ok: true, failure: null, detail: null, retry_after: null, latency_ms: 12 };
  },

  list_conversations: (a) => {
    companion(a.companionId);
    return (db.conversations.get(a.companionId) ?? [])
      .map((c) => ({ id: c.id, title: c.title, updated_at: c.updated_at, message_count: c.messages.length }))
      .sort((x, y) => y.updated_at - x.updated_at || x.id.localeCompare(y.id));
  },
  get_conversation: (a) => { companion(a.companionId); return clone(convOf(a.companionId, a.conversationId)); },
  create_conversation: (a) => {
    companion(a.companionId);
    const conv = { id: uuid(), companion_id: a.companionId, title: null, created_at: now(), updated_at: now(), messages: [] as any[] };
    db.conversations.set(a.companionId, [...(db.conversations.get(a.companionId) ?? []), conv]);
    return clone(conv);
  },
  delete_conversation: (a) => {
    companion(a.companionId);
    convOf(a.companionId, a.conversationId);
    db.conversations.set(a.companionId, (db.conversations.get(a.companionId) ?? []).filter((c) => c.id !== a.conversationId));
  },
  clear_conversation_history: (a) => { companion(a.companionId); const n = (db.conversations.get(a.companionId) ?? []).length; db.conversations.set(a.companionId, []); return n; },

  send_companion_message: async (a) => {
    preflight(a.companionId);
    const text = cleanText(a.text);
    if (!text) throw "empty_message";
    if ([...text].length > 4000) throw "message_too_long";
    let conv: any;
    if (a.conversationId) conv = convOf(a.companionId, a.conversationId);
    else conv = companionCommands.create_conversation({ companionId: a.companionId }) && (db.conversations.get(a.companionId) ?? []).slice(-1)[0];
    const message = { id: uuid(), role: "user", text, created_at: now(), status: "pending", failure: null };
    conv.messages.push(message);
    if (!conv.title) conv.title = text.split("\n")[0].slice(0, 60);
    conv.updated_at = now();
    return runSend(a.requestId, a.companionId, conv, message.id);
  },
  retry_companion_message: async (a) => {
    preflight(a.companionId);
    const conv = convOf(a.companionId, a.conversationId);
    const last = [...conv.messages].reverse().find((m: any) => m.role === "user");
    if (!last || last.id !== a.messageId || !["failed", "cancelled", "pending"].includes(last.status)) throw "invalid: not_retryable";
    last.status = "pending"; last.failure = null;
    return runSend(a.requestId, a.companionId, conv, last.id);
  },
  cancel_companion_reply: async (a) => {
    const entry = db.inflight.get(a.requestId);
    if (!entry) return "already_finished";
    entry.cancel();
    for (let i = 0; i < 200 && db.inflight.has(a.requestId); i++) await sleep(5);
    return "cancelled";
  },

  preview_companion_deletion: (a) => {
    const c = companion(a.companionId);
    const counts = messageCount(a.companionId);
    const pid = db.bindings.get(a.companionId);
    const p = pid ? db.providers.find((x) => x.id === pid) : undefined;
    const refs = pid ? references(pid) : 0;
    return {
      id: a.companionId, name: c.profile?.name ?? null, conversations: counts.conversations, messages: counts.messages,
      memories: c.memory.items.length,
      provider: p ? { id: p.id, label: p.label, secret_deleted: refs <= 1, shared_with: Math.max(0, refs - 1) } : null,
    };
  },
  delete_companion: async (a) => {
    const c = db.companions.get(a.companionId);
    const report: any = { already_deleted: false, conversations_removed: 0, messages_removed: 0, memories_removed: 0, secrets_removed: 0, provider_removed: null, provider_kept: null, warnings: [], residual: [] };
    if (!c) return { ...report, already_deleted: true };
    const expected = c.profile?.name ?? "SUPPRIMER";
    if (cleanText(a.confirmName).toLowerCase() !== cleanText(expected).toLowerCase()) throw "confirmation_mismatch";
    for (const [rid, entry] of [...db.inflight]) if (entry.companionId === a.companionId) { entry.cancel(); for (let i = 0; i < 200 && db.inflight.has(rid); i++) await sleep(5); }
    const counts = messageCount(a.companionId);
    report.conversations_removed = counts.conversations; report.messages_removed = counts.messages; report.memories_removed = c.memory.items.length;
    const pid = db.bindings.get(a.companionId);
    db.bindings.delete(a.companionId);
    db.companions.delete(a.companionId);
    db.conversations.delete(a.companionId);
    db.order = db.order.filter((id) => id !== a.companionId);
    if (db.active === a.companionId) db.active = db.order[0] ?? null;
    if (pid) {
      const p = db.providers.find((x) => x.id === pid);
      if (references(pid) === 0) { db.providers = db.providers.filter((x) => x.id !== pid); db.keys.delete(pid); report.provider_removed = p?.label ?? null; report.secrets_removed = 1; }
      else report.provider_kept = p?.label ?? null;
    }
    return report;
  },
  delete_all_companion_data: async (a) => {
    if (cleanText(a.confirm).toLowerCase() !== "supprimer") throw "confirmation_mismatch";
    for (const [rid, entry] of [...db.inflight]) { entry.cancel(); for (let i = 0; i < 200 && db.inflight.has(rid); i++) await sleep(5); }
    const report = { already_deleted: false, conversations_removed: [...db.conversations.values()].reduce((n, l) => n + l.length, 0), messages_removed: [...db.conversations.values()].reduce((n, l) => n + l.reduce((m, c) => m + c.messages.length, 0), 0), memories_removed: [...db.companions.values()].reduce((n, c) => n + c.memory.items.length, 0), secrets_removed: db.providers.length, provider_removed: db.providers[0]?.label ?? null, provider_kept: null, warnings: [] as string[], residual: [] as string[] };
    db.companions.clear(); db.order = []; db.active = null; db.providers = []; db.bindings.clear(); db.keys.clear(); db.conversations.clear();
    return report;
  },
};

/** Test knobs: `window.__companionMock.script({ kind: "hang" })`, `.seed(...)`, `.db`. */
w.__companionMock = {
  db,
  knobs,
  voice: voiceScript,
  script: (s: Script) => knobs.scripts.push(s),
  setSecretStore: (v: boolean) => { knobs.secretStore = v; },
  setTestResult: (r: unknown) => { knobs.testResult = r; },
  setNotices: (n: string[]) => { db.notices = n; },
  /** Companion + provider (+ key and consent) ready to chat, for tests that are not about the setup. */
  seedReady: (name = "Luna", id?: string) => {
    const companionId = companionCommands.create_companion({ id, profile: { name, backstory: null, relationship: "friend", traits: ["calm"], affection: "low", style: "warm", nicknames: [], interests: [], conversation: { reply_length: "medium", use_emoji: false } } });
    const p = companionCommands.save_provider({ input: { id: null, label: "Ollama", base_url: "http://localhost:11434/v1", model: "llama3.2" } });
    companionCommands.grant_provider_consent({ providerId: p.id });
    return { companionId, providerId: p.id };
  },
};

// Seed read BEFORE the first render: `page.addInitScript(() => { window.__companionSeed = { ready: "Luna" } })`.
const seed = w.__companionSeed;
if (seed) {
  if (seed.secretStore === false) knobs.secretStore = false;
  if (seed.notices) db.notices = seed.notices;
  if (seed.ready) {
    const { companionId } = w.__companionMock.seedReady(seed.ready, seed.id);
    if (seed.stalePending) {
      const conv = companionCommands.create_conversation({ companionId });
      const stored = convOf(companionId, conv.id);
      stored.title = "Tu es là ?";
      stored.messages.push({ id: uuid(), role: "user", text: "Tu es là ?", created_at: now(), status: "pending", failure: null });
    }
  }
}
