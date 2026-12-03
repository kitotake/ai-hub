import { test } from "node:test";
import assert from "node:assert/strict";
import { checkIdentity } from "../scripts/check-identity.mjs";

const pin = { identifier: "dev.aihub", legacy_identifiers: ["dev.aihub.poc"] };

test("identifiant inchangé -> OK", () => {
  assert.deepEqual(checkIdentity({ identifier: "dev.aihub" }, pin), []);
});

test("changement d'identifiant non épinglé détecté avec un message qui explique la perte de sessions", () => {
  const errs = checkIdentity({ identifier: "dev.aihub.app" }, pin);
  assert.equal(errs.length, 1);
  assert.match(errs[0], /sessions/);
  assert.match(errs[0], /dev\.aihub/);
});

test("changement assumé : nouvel identifiant épinglé + ancien en legacy -> OK", () => {
  const assumed = { identifier: "dev.aihub.app", legacy_identifiers: ["dev.aihub"] };
  assert.deepEqual(checkIdentity({ identifier: "dev.aihub.app" }, assumed), []);
});

test("identifiant courant listé en legacy -> erreur ; champs manquants -> erreur", () => {
  assert.equal(
    checkIdentity({ identifier: "a.b" }, { identifier: "a.b", legacy_identifiers: ["a.b"] }).length,
    1,
  );
  assert.equal(checkIdentity({}, pin).length, 1);
  assert.equal(checkIdentity({ identifier: "a.b" }, null).length, 1);
});
