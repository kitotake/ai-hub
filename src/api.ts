import { invoke } from "@tauri-apps/api/core";

export interface Account {
  id: string;
  name: string;
}

export interface Snapshot {
  accounts: Account[];
  active: string | null;
  unload_inactive: boolean;
  notice: string | null;
}

export type PageStateName = "loading" | "slow" | "ready" | "login" | "google" | "other" | "error";

export interface PageState {
  id: string;
  state: PageStateName;
  url: string;
}

export const api = {
  state: () => invoke<Snapshot>("get_state"),
  create: (name: string) => invoke<Snapshot>("create_account", { name }),
  rename: (id: string, name: string) => invoke<Snapshot>("rename_account", { id, name }),
  remove: (id: string) => invoke<Snapshot>("delete_account", { id }),
  select: (id: string) => invoke<Snapshot>("select_account", { id }),
  reload: (id: string) => invoke<Snapshot>("reload_account", { id }),
  openExternal: (id: string) => invoke<Snapshot>("open_external", { id }),
  setUnload: (on: boolean) => invoke<Snapshot>("set_unload_inactive", { on }),
};
