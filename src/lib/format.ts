import type { Account, PageState, PageStateName } from "../api";

export type Tone = "busy" | "ok" | "warn" | "bad" | "idle";

export interface StatusView {
  state: PageStateName | "slow";
  label: string;
  tone: Tone;
}

export const SLOW_AFTER_MS = 20_000;

const VIEWS: Record<PageStateName | "slow", { label: string; tone: Tone }> = {
  idle: { label: "Not loaded", tone: "idle" },
  unloaded: { label: "Unloaded (session kept on disk)", tone: "idle" },
  loading: { label: "Loading…", tone: "busy" },
  slow: { label: "Still loading. Check the network or open in browser.", tone: "warn" },
  ready: { label: "claude.ai loaded", tone: "ok" },
  login: { label: "Sign-in required", tone: "warn" },
  google: { label: "On a Google sign-in page", tone: "warn" },
  other: { label: "On another site", tone: "idle" },
  error: { label: "Navigation failed. Refresh or open in browser.", tone: "bad" },
};

/** "loading" for too long is reported as "slow" (derived on the client, no extra backend state). */
export function describe(page: PageState | undefined, loadingSince: number | undefined, now: number): StatusView {
  const state: PageStateName | "slow" = page?.state ?? "idle";
  const slow = state === "loading" && loadingSince !== undefined && now - loadingSince > SLOW_AFTER_MS;
  const key = slow ? "slow" : state;
  const view = VIEWS[key];
  return {
    state: key,
    ...view,
    label: key === "ready" && page?.host ? `${page.host} loaded` : view.label,
  };
}

/** Avatar glyph: the trailing number of "Name 3" style names, otherwise the first letter. */
export function initial(name: string): string {
  const trimmed = name.trim();
  const num = /\s(\d{1,2})$/.exec(trimmed);
  if (num) return num[1] as string;
  const first = Array.from(trimmed)[0];
  return first ? first.toUpperCase() : "?";
}

/** Smallest unused "Claude N" so names stay tidy after deletions. */
export function nextName(accounts: Account[]): string {
  const used = new Set(accounts.map((a) => a.name));
  for (let n = 1; n <= accounts.length + 1; n += 1) {
    const candidate = `Claude ${n}`;
    if (!used.has(candidate)) return candidate;
  }
  return `Claude ${accounts.length + 1}`;
}

export function toMessage(e: unknown): string {
  if (typeof e === "string") return e;
  if (e instanceof Error) return e.message;
  try {
    return JSON.stringify(e);
  } catch {
    return "Unknown error";
  }
}

export function formatMs(ms: number | null | undefined): string {
  if (ms === null || ms === undefined) return "n/a";
  return ms >= 1000 ? `${(ms / 1000).toFixed(1)} s` : `${ms} ms`;
}

export const UNLOAD_CHOICES: ReadonlyArray<{ secs: number; label: string }> = [
  { secs: -1, label: "Never (keep hidden, fastest switch)" },
  { secs: 300, label: "After 5 minutes hidden" },
  { secs: 900, label: "After 15 minutes hidden" },
  { secs: 0, label: "Immediately (lowest RAM, reloads on switch)" },
];

export const HUE_STEP = 40;
