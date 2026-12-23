// In-memory stand-in for `@tauri-apps/api/core` + `@tauri-apps/api/event`, used ONLY by the UI tests.
// It re-implements the *documented behaviour* of the Rust commands; it is not the Rust code, so a
// green UI test says "the React app behaves correctly against this contract", nothing more.
import voiceTransitions from "../../contract/companion/voice-transitions.json";
import { DEFAULT_VOICE_SETTINGS, type VoiceSettings } from "../../src/companion/contract";

type Handler = (e: { payload: unknown }) => void;
type Account = { id: string; name: string; hue: number; used: boolean; provider: string };
type Page = { id: string; state: string; host: string; load_ms: number | null };

const w = window as unknown as Record<string, any>;
const listeners = new Map<string, Set<Handler>>();
const sleep = (ms: number) => new Promise<void>((r) => setTimeout(r, ms));

const st = {
  startupNotice: ((w.__initialNotice ?? null) as string | null),
  accounts: [
    { id: "00000000-0000-4000-8000-000000000001", name: "Claude 1", hue: 255, used: false, provider: "claude" },
    { id: "00000000-0000-4000-8000-000000000002", name: "Claude 2", hue: 75, used: false, provider: "claude" },
  ] as Account[],
  active: null as string | null,
  unload_after_secs: -1,
  compact: false,
  pages: {} as Record<string, Page>,
  last_switch_ms: null as number | null,
  loaded: [] as string[],
  orphans: [] as string[],
  degraded: (w.__initialDegraded ?? false) as boolean,
  revision: 0,
};
const ctl = { autoReady: true, latency: 0, failures: new Map<string, string>(), calls: [] as { cmd: string; args: unknown }[], seq: 3 };
const companionData = new Map<string, { profile: unknown; memory: { settings: { enabled: boolean; allowed_kinds: string[] }; items: Array<{ id: string; kind: string; text: string; updated_at: number }> }; voice: VoiceSettings }>();
// Voice: what the (stateless) backend answers is scripted by the tests, except `companion_voice_step`, which is read
// from the shared contract table so UI flows run against the real transitions rather than a re-implementation.
type TransitionRow = { state: string; event: string; mode: string; may_start: boolean | string; outcome: string; next?: string; actions?: string[] };
const voiceScript = {
  readiness: null as string | null,
  choice: undefined as unknown,
  reply: (_: Record<string, any>): unknown => { throw "AI access is not configured yet."; },
};
const PROVIDER_HOSTS: Record<string, string> = {
  claude: "claude.ai",
  chatgpt: "chatgpt.com",
  gemini: "gemini.google.com",
  perplexity: "perplexity.ai",
  copilot: "copilot.microsoft.com",
  grok: "grok.com",
  deepseek: "deepseek.com",
  mistral: "chat.mistral.ai",
  metaai: "meta.ai",
  poe: "poe.com",
  huggingchat: "huggingface.co",
};
const PROVIDER_ALLOWED_HOSTS: Record<string, string[]> = {
  claude: ["claude.ai", "claude.com", "anthropic.com"],
  chatgpt: ["chatgpt.com", "openai.com"],
  gemini: ["gemini.google.com"],
  perplexity: ["perplexity.ai"],
  copilot: ["copilot.microsoft.com"],
  grok: ["grok.com", "x.ai"],
  deepseek: ["deepseek.com"],
  mistral: ["mistral.ai"],
  metaai: ["meta.ai"],
  poe: ["poe.com"],
  huggingchat: ["huggingface.co"],
};

function emit(event: string, payload: unknown) {
  listeners.get(event)?.forEach((h) => h({ payload }));
}
function setPage(id: string, state: string, host = PROVIDER_HOSTS[st.accounts.find((x) => x.id === id)?.provider ?? "claude"], load_ms: number | null = null) {
  const p = { id, state, host, load_ms };
  st.pages[id] = p;
  emit("page-state", p);
}

// ---- mirrors of src-tauri/src/logic.rs
function normalizeName(raw: string): string {
  const c = raw
    .replace(/[\u0000-\u001f\u007f-\u009f\u00ad\u061c\u200b-\u200f\u202a-\u202e\u2060-\u2064\u2066-\u2069\ufeff]/g, "")
    .split(/\s+/)
    .filter(Boolean)
    .join(" ");
  if (!c) throw "The name cannot be empty.";
  if ([...c].length > 40) throw "The name is limited to 40 characters.";
  return c;
}
function parseNavigable(input: string, provider = "claude"): string {
  let u: URL;
  try { u = new URL(input.trim()); } catch { throw "Invalid URL: relative URL without a base"; }
  if (u.protocol !== "https:") throw "Only https links can be opened inside an instance.";
  const hosts = PROVIDER_ALLOWED_HOSTS[provider];
  if (!hosts || !hosts.some((host) => u.hostname === host || u.hostname.endsWith("." + host))) {
    throw `Only ${hosts?.join(", ") ?? "known provider"} links can be opened inside this instance.`;
  }
  return u.toString();
}
const nextHue = (existing: number[]) => {
  if (!existing.length) return 255;
  const dist = (a: number, b: number) => { const d = Math.abs((a % 360) - (b % 360)); return Math.min(d, 360 - d); };
  let best = 255, score = -1;
  for (let h = 0; h < 360; h += 5) { const s = Math.min(...existing.map((e) => dist(h, e))); if (s >= score) { score = s; best = h; } }
  return best;
};

const snapshot = (notice: string | null = null, created: string | null = null) => ({
  accounts: structuredClone(st.accounts),
  active: st.active,
  unload_after_secs: st.unload_after_secs,
  compact: st.compact,
  sidebar_width: st.compact ? 68 : 260,
  pages: structuredClone(st.pages),
  last_switch_ms: st.last_switch_ms,
  loaded: [...st.loaded],
  notice,
  created,
  revision: ++st.revision,
  degraded: st.degraded,
});

function need(id: string) {
  const a = st.accounts.find((x) => x.id === id);
  if (!a) throw "Unknown instance.";
  return a;
}
function needLoaded(id: string) {
  need(id);
  if (!st.loaded.includes(id)) throw "This instance is not loaded. Select it first.";
}
function startLoad(id: string) {
  setPage(id, "loading");
  if (ctl.autoReady) setTimeout(() => {
    const account = st.accounts.find((candidate) => candidate.id === id);
    if (!account || !st.loaded.includes(id)) return;
    setPage(id, "ready", PROVIDER_HOSTS[account.provider], 180 + Math.floor(Math.random() * 50));
  }, 200);
}

async function handle(cmd: string, a: Record<string, any>): Promise<unknown> {
  switch (cmd) {
    case "get_state": return snapshot(st.startupNotice);
    case "get_companion_state": return structuredClone(companionData.get(a.companionId) ?? { voice: structuredClone(DEFAULT_VOICE_SETTINGS), profile: null, memory: { settings: { enabled: false, allowed_kinds: ["name", "preference", "interest", "habit", "topic", "goal", "relational_preference"] }, items: [] } });
    case "save_companion_profile": { const d = companionData.get(a.companionId) ?? { profile: null, memory: { settings: { enabled: false, allowed_kinds: [] }, items: [] }, voice: structuredClone(DEFAULT_VOICE_SETTINGS) }; d.profile = a.profile; companionData.set(a.companionId, d); return structuredClone(d); }
    case "set_companion_memory_enabled": { const d = companionData.get(a.companionId) ?? (await handle("get_companion_state", a)) as any; d.memory.settings.enabled = a.enabled; companionData.set(a.companionId, d); return structuredClone(d.memory); }
    case "add_companion_memory": { const d = companionData.get(a.companionId) ?? (await handle("get_companion_state", a)) as any; if (!d.memory.settings.enabled) throw "Memory rejected: Disabled"; d.memory.items.push({ id: `m-${ctl.seq++}`, kind: a.kind, text: a.text, updated_at: Math.floor(Date.now() / 1000) }); companionData.set(a.companionId, d); return structuredClone(d.memory.items); }
    case "update_companion_memory": { const d = companionData.get(a.companionId); if (!d) throw "Memory update rejected: NotFound"; const item = d.memory.items.find((x: any) => x.id === a.memoryId); if (!item) throw "Memory update rejected: NotFound"; item.text = a.text; companionData.set(a.companionId, d); return structuredClone(d.memory.items); }
    case "delete_companion_memory": { const d = companionData.get(a.companionId); if (!d) throw "Memory delete rejected: NotFound"; d.memory.items = d.memory.items.filter((x: any) => x.id !== a.memoryId); companionData.set(a.companionId, d); return structuredClone(d.memory.items); }
    case "save_companion_voice": { const d = companionData.get(a.companionId) ?? (await handle("get_companion_state", a)) as any; d.voice = structuredClone(a.voice); companionData.set(a.companionId, d); return structuredClone(d); }
    case "companion_voice_readiness": return voiceScript.readiness;
    case "companion_choose_voice": {
      if (voiceScript.choice !== undefined) return voiceScript.choice;
      const voices = (a.capabilities as { voices: Array<{ id: string }> }).voices;
      const saved = voices.find((v) => v.id === a.settings.voice_id);
      return saved ? { voice_id: saved.id, basis: "saved" } : voices[0] ? { voice_id: voices[0].id, basis: "automatic" } : null;
    }
    case "companion_may_read_aloud": return a.origin === "reply_to_user" && a.settings.read_replies_aloud === true;
    case "companion_voice_step": {
      const rows = (voiceTransitions as { rows: TransitionRow[] }).rows;
      const row = rows.find((r) => r.state === a.state && r.event === a.event && (r.mode === "any" || r.mode === a.mode) && (r.may_start === "any" || r.may_start === a.mayStart));
      if (!row) throw `Unknown voice event: ${a.event}`;
      return row.outcome === "moved" ? { next: row.next, actions: row.actions } : null;
    }
    case "companion_speakable": return { chunks: String(a.text).split(/\n+/).map((line) => line.replace(/[*_`#>]/g, "").trim()).filter(Boolean), truncated: false };
    case "companion_reply": return voiceScript.reply(a);
    case "clear_companion_memory": { const d = companionData.get(a.companionId); if (d) d.memory.items = []; return structuredClone(d?.memory.items ?? []); }
    case "create_account": {
      if (st.accounts.length >= 20) throw "Limit reached: 20 instances.";
      const name = normalizeName(a.name);
      const provider = a.provider ?? "claude";
      if (!PROVIDER_HOSTS[provider]) throw "Unknown AI provider.";
      const id = `00000000-0000-4000-8000-${String(ctl.seq++).padStart(12, "0")}`;
      st.accounts.push({ id, name, hue: nextHue(st.accounts.map((x) => x.hue)), used: false, provider });
      return snapshot(null, id);
    }
    case "rename_account": { const acc = need(a.id); acc.name = normalizeName(a.name); return snapshot(); }
    case "set_account_color": { need(a.id).hue = a.hue % 360; return snapshot(); }
    case "move_account": {
      const index = st.accounts.findIndex((account) => account.id === a.id);
      if (index < 0) throw "Unknown instance.";
      if (a.direction !== -1 && a.direction !== 1) throw "Move direction must be -1 or 1.";
      const adjacent = index + a.direction;
      if (adjacent >= 0 && adjacent < st.accounts.length) {
        [st.accounts[index], st.accounts[adjacent]] = [st.accounts[adjacent], st.accounts[index]];
      }
      return snapshot();
    }
    case "select_account": {
      need(a.id);
      for (const id of [...st.loaded]) {
        if (id === a.id) continue;
        if (st.unload_after_secs === 0) { st.loaded = st.loaded.filter((x) => x !== id); setPage(id, "unloaded", ""); }
      }
      if (!st.loaded.includes(a.id)) { st.loaded.push(a.id); need(a.id).used = true; startLoad(a.id); }
      st.active = a.id;
      st.last_switch_ms = 7;
      return snapshot();
    }
    case "reload_account": needLoaded(a.id); startLoad(a.id); return snapshot();
    case "home_account": needLoaded(a.id); startLoad(a.id); return snapshot();
    case "navigate_account": { needLoaded(a.id); parseNavigable(a.url, need(a.id).provider); startLoad(a.id); return snapshot(); }
    case "open_external": need(a.id); return snapshot();
    case "set_unload_policy":
      if (!(a.secs >= -1 && a.secs <= 86400)) throw "Unload delay must be -1 (never) or between 0 and 86400 seconds.";
      st.unload_after_secs = a.secs; return snapshot();
    case "set_compact": st.compact = a.compact; w.__hostResize?.(st.compact ? 68 : 260); return snapshot();
    case "delete_account": {
      need(a.id);
      st.accounts = st.accounts.filter((x) => x.id !== a.id);
      st.loaded = st.loaded.filter((x) => x !== a.id);
      delete st.pages[a.id];
      if (st.active === a.id) st.active = null;
      return snapshot();
    }
    case "scan_orphans": return [...st.orphans];
    case "purge_orphans": {
      if (st.degraded) throw "State was rebuilt or sanitized; purge refused to protect browser profiles.";
      const targets = [...new Set(a.ids as string[])].filter((id) => st.orphans.includes(id));
      st.orphans = st.orphans.filter((id) => !targets.includes(id));
      return snapshot(`Purged ${targets.length} orphaned profile(s).`);
    }
    case "get_diagnostics": return "AI Hub diagnostics\nversion: mock\ninstances: " + st.accounts.length;
    default: throw `Command ${cmd} not found`;
  }
}

export async function invoke<T>(cmd: string, args: Record<string, unknown> = {}): Promise<T> {
  ctl.calls.push({ cmd, args });
  const pre = (w.__preFail ?? {}) as Record<string, string>;
  if (pre[cmd]) throw pre[cmd];
  if (ctl.latency) await sleep(ctl.latency);
  const fail = ctl.failures.get(cmd);
  if (fail !== undefined) { ctl.failures.delete(cmd); throw fail; }
  return (await handle(cmd, args as Record<string, any>)) as T;
}

export type UnlistenFn = () => void;
export async function listen<T>(event: string, handler: (e: { payload: T }) => void): Promise<UnlistenFn> {
  const set = listeners.get(event) ?? new Set<Handler>();
  set.add(handler as Handler);
  listeners.set(event, set);
  return () => set.delete(handler as Handler);
}

w.__mock = {
  emit,
  setPage,
  state: st,
  get calls() { return ctl.calls; },
  failNext: (cmd: string, msg: string) => ctl.failures.set(cmd, msg),
  setAutoReady: (v: boolean) => { ctl.autoReady = v; },
  setLatency: (ms: number) => { ctl.latency = ms; },
  setOrphans: (ids: string[]) => { st.orphans = ids; },
  setDegraded: (v: boolean) => { st.degraded = v; },
  voice: voiceScript,
};
