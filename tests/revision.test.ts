import { test } from "node:test";
import assert from "node:assert/strict";
import { createPendingTracker, createRevisionGate } from "../src/hooks/revision.ts";

test("revision gate rejects stale snapshots, accepts equal/newer", () => {
  const g = createRevisionGate();
  assert.equal(g.accept(5), true);
  assert.equal(g.accept(4), false); // réponse arrivée en retard
  assert.equal(g.accept(5), true); // même révision : idempotent
  assert.equal(g.accept(6), true);
  assert.equal(g.latest, 6);
});

test("pending tracker keeps the latest running action until it ends", () => {
  const tracker = createPendingTracker();
  const first = tracker.start("first");
  const second = tracker.start("second");
  tracker.end(first);
  assert.equal(tracker.current, "second");
  tracker.end(second);
  assert.equal(tracker.current, null);
  assert.equal(tracker.count, 0);
});
