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

export interface PendingCounter {
  start(): void;
  end(): void;
  readonly count: number;
  readonly active: boolean;
}

/** Remplace un `pending` à id unique : le 1er `finally` n'efface plus le marqueur du 2e. */
export function createPendingCounter(): PendingCounter {
  let n = 0;
  return {
    start() {
      n += 1;
    },
    end() {
      n = Math.max(0, n - 1);
    },
    get count() {
      return n;
    },
    get active() {
      return n > 0;
    },
  };
}
