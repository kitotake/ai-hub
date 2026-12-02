import { test } from "node:test";
import assert from "node:assert/strict";
import { checkLock } from "../scripts/check-lock.mjs";

const toml = `
[package]
name = "ai-hub-poc"
version = "0.0.2"

[build-dependencies]
tauri-build = { version = "2" }

[dependencies]
tauri = { version = "2", features = ["unstable"] }
tauri-plugin-single-instance = "2"
serde.workspace = true
`;

const goodLock = `
[[package]]
name = "ai-hub-poc"
version = "0.0.2"

[[package]]
name = "tauri"
version = "2.13.0"

[[package]]
name = "tauri-build"
version = "2.5.0"

[[package]]
name = "tauri-plugin-single-instance"
version = "2.3.0"

[[package]]
name = "serde"
version = "1.0.0"
`;

test("lock cohérent -> aucune erreur", () => {
  assert.deepEqual(checkLock(toml, goodLock), []);
});

test("lock périmé (version + dépendance manquante) est détecté", () => {
  const stale = goodLock
    .replace('name = "ai-hub-poc"\nversion = "0.0.2"', 'name = "ai-hub-poc"\nversion = "0.0.1"')
    .replace('[[package]]\nname = "tauri-plugin-single-instance"\nversion = "2.3.0"\n', "");
  const errs = checkLock(toml, stale);
  assert.equal(errs.length, 2);
  assert.match(errs[0], /0\.0\.1/);
  assert.match(errs.join("\n"), /tauri-plugin-single-instance/);
});

test("Cargo.toml sans [package] -> erreur explicite", () => {
  assert.equal(checkLock("[dependencies]\nfoo = \"1\"", goodLock).length, 1);
});
