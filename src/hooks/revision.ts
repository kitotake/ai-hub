// M2 — empêche un Snapshot ancien d'écraser un plus récent, et compte les actions en cours.

export interface RevisionGate {
  /** true si ce snapshot doit être appliqué (revision >= la plus récente déjà vue). */
  accept(revision: number): boolean;
  readonly latest: number;
}

export function createRevisionGate(): RevisionGate {
  let latest = -1;
  return {
    accept(revision: number): boolean {
      if (revision < latest) return false;
      latest = revision;
      return true;
    },
    get latest() {
      return latest;
    },
  };
}

export interface PendingTracker {
  start(id: string | null): number;
  end(token: number): void;
  readonly current: string | null;
  readonly count: number;
}

/** Tracks overlapping actions without allowing an earlier completion to clear a later action. */
export function createPendingTracker(): PendingTracker {
  let next = 0;
  const running = new Map<number, string | null>();
  return {
    start(id) {
      next += 1;
      running.set(next, id);
      return next;
    },
    end(token) {
      running.delete(token);
    },
    get current() {
      let current: string | null = null;
      for (const id of running.values()) {
        if (id !== null) current = id;
      }
      return current;
    },
    get count() {
      return running.size;
    },
  };
}
