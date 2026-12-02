import { test } from "node:test";
import assert from "node:assert/strict";
import { createPendingCounter, createRevisionGate } from "../src/hooks/revision.ts";

test("revision gate rejects stale snapshots, accepts equal/newer", () => {
  const g = createRevisionGate();
  assert.equal(g.accept(5), true);
  assert.equal(g.accept(4), false); // réponse arrivée en retard
  assert.equal(g.accept(5), true); // même révision : idempotent
  assert.equal(g.accept(6), true);
  assert.equal(g.latest, 6);
});

test("pending counter stays active until the last action ends", () => {
  const c = createPendingCounter();
  c.start();
  c.start();
  c.end();
  assert.equal(c.active, true);
  c.end();
  assert.equal(c.active, false);
  c.end(); // jamais négatif
  assert.equal(c.count, 0);
});
