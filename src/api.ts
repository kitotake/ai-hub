import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { ProviderId } from "./providers";
import type { CompanionProfile, MemoryItem, MemoryKind, MemoryState } from "./companion/contract";

export interface CompanionData { profile: CompanionProfile | null; memory: MemoryState }

/** Mirrors `Account` in src-tauri/src/main.rs. */
export interface Account {
  id: string;
  name: string;
  hue: number;
  used: boolean;
  provider: ProviderId;
}

/** `loading`/`error`/`ready`/`login`/`google`/`other`/`unloaded` come from Rust, `idle` is UI-only. */
export type PageStateName =
  | "idle"
  | "loading"
  | "ready"
  | "login"
  | "google"
  | "other"
  | "error"
  | "unloaded";

/** Mirrors `PageState` in main.rs. `host` is the only part of the URL ever shared with the UI. */
export interface PageState {
  id: string;
  state: PageStateName;
  host: string;
  load_ms: number | null;
}

/** Mirrors `Snapshot` in main.rs. */
export interface Snapshot {
  accounts: Account[];
  active: string | null;
  /** -1 keep alive, 0 unload immediately, n > 0 unload after n seconds. */
  unload_after_secs: number;
  compact: boolean;
  sidebar_width: number;
  pages: Record<string, PageState>;
  last_switch_ms: number | null;
  loaded: string[];
  notice: string | null;
  created: string | null;
  revision: number;
  degraded: boolean;
}

export interface Notice {
  id: string;
  text: string;
}

// Every command below must exist in `generate_handler!` with the same argument names
// (camelCase here, snake_case in Rust). `npm run check:contract` verifies that.
export const api = {
  state: () => invoke<Snapshot>("get_state"),
  create: (name: string, provider: ProviderId) => invoke<Snapshot>("create_account", { name, provider }),
  rename: (id: string, name: string) => invoke<Snapshot>("rename_account", { id, name }),
  setColor: (id: string, hue: number) => invoke<Snapshot>("set_account_color", { id, hue }),
  move: (id: string, direction: -1 | 1) => invoke<Snapshot>("move_account", { id, direction }),
  select: (id: string) => invoke<Snapshot>("select_account", { id }),
  reload: (id: string) => invoke<Snapshot>("reload_account", { id }),
  home: (id: string) => invoke<Snapshot>("home_account", { id }),
  navigate: (id: string, url: string) => invoke<Snapshot>("navigate_account", { id, url }),
  openExternal: (id: string) => invoke<Snapshot>("open_external", { id }),
  setUnloadPolicy: (secs: number) => invoke<Snapshot>("set_unload_policy", { secs }),
  setCompact: (compact: boolean) => invoke<Snapshot>("set_compact", { compact }),
  remove: (id: string) => invoke<Snapshot>("delete_account", { id }),
  scanOrphans: () => invoke<string[]>("scan_orphans"),
  purgeOrphans: (ids: string[]) => invoke<Snapshot>("purge_orphans", { ids }),
  diagnostics: () => invoke<string>("get_diagnostics"),
  companionState: (companionId: string) => invoke<CompanionData>("get_companion_state", { companionId }),
  saveCompanionProfile: (companionId: string, profile: CompanionProfile) => invoke<CompanionData>("save_companion_profile", { companionId, profile }),
  setCompanionMemory: (companionId: string, enabled: boolean) => invoke<MemoryState>("set_companion_memory_enabled", { companionId, enabled }),
  addCompanionMemory: (companionId: string, kind: MemoryKind, text: string) => invoke<MemoryItem[]>("add_companion_memory", { companionId, kind, text }),
  updateCompanionMemory: (companionId: string, memoryId: string, text: string) => invoke<MemoryItem[]>("update_companion_memory", { companionId, memoryId, text }),
  deleteCompanionMemory: (companionId: string, memoryId: string) => invoke<MemoryItem[]>("delete_companion_memory", { companionId, memoryId }),
  clearCompanionMemory: (companionId: string) => invoke<MemoryItem[]>("clear_companion_memory", { companionId }),
};

export const onPageState = (cb: (p: PageState) => void): Promise<UnlistenFn> =>
  listen<PageState>("page-state", (e) => cb(e.payload));

export const onNotice = (cb: (n: Notice) => void): Promise<UnlistenFn> =>
  listen<Notice>("notice", (e) => cb(e.payload));
