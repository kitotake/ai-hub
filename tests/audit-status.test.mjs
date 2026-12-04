import { test } from "node:test";
import assert from "node:assert/strict";
import { mkdtempSync, mkdirSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { auditStatus, formatRows } from "../scripts/audit-status.mjs";

function repo(files) {
  const root = mkdtempSync(join(tmpdir(), "audit-"));
  for (const [rel, content] of Object.entries(files)) {
    const p = join(root, rel);
    mkdirSync(join(p, ".."), { recursive: true });
    writeFileSync(p, content);
  }
  return root;
}
const get = (rows, id, label) => rows.find((r) => r.id === id && r.label.startsWith(label))?.ok;

test("dépôt vide : aucun plantage, tout est non appliqué ou inconnu", () => {
  const rows = auditStatus(repo({}));
  assert.ok(rows.length > 15);
  assert.ok(rows.every((r) => r.ok !== true || r.id === "L2")); // L2 « fichier absent » est vrai
  assert.match(formatRows(rows), /marqueurs présents/);
});

test("code corrigé : les marqueurs sont reconnus", () => {
  const main = `
    use ai_hub_logic::{read_state, StateWriter, due_ids, popup_policy, purge_targets, canonical_uuid, normalize_name, migrate_legacy_data, report_startup_error};
    fn load() { read_state(); let w = StateWriter::new(); w.write_with(); w.backup_once(); }
    fn janitor() { due_ids(); }
    fn select_account() { ensure_webview(&app, &id)?; for (l, w) in app.webviews() { } }
  `;
  const root = repo({
    "src-tauri/src/main.rs": main + " popup_policy(); purge_targets(); canonical_uuid(); normalize_name(); migrate_legacy_data(); report_startup_error();",
    "src-tauri/Cargo.toml": 'ai-hub-logic = { path = "../crates/ai-hub-logic" }',
    "crates/ai-hub-logic/Cargo.toml": "[package]",
    "src-tauri/tauri.conf.json": '{"identifier":"dev.aihub.poc"}',
    "scripts/identity.json": '{"identifier":"dev.aihub.poc"}',
    "src/styles/_tokens.scss": '@use "sass:string"; $x: string.unquote("a");',
  });
  const rows = auditStatus(root);
  for (const [id, label] of [["E1", "lecture"], ["E2", "écriture"], ["E3", "janitor"], ["M1", "select_account"],
    ["M3", "popups"], ["M5", "purge"], ["L1", "Sass"], ["L4", "UUID"], ["L5", "noms"], ["sessions", "migration"],
    ["sessions", "identifier"], ["base", "crate"]]) {
    assert.equal(get(rows, id, label), true, `${id} ${label}`);
  }
});

test("M1 détecte l'ordre inverse et L1 un unquote global ; identifier divergent signalé", () => {
  const root = repo({
    "src-tauri/src/main.rs": "fn select_account() { for (l,w) in app.webviews() {} ensure_webview(&a,&b)?; }",
    "src/styles/_tokens.scss": '$x: unquote("a");',
    "src-tauri/tauri.conf.json": '{"identifier":"dev.aihub.app"}',
    "scripts/identity.json": '{"identifier":"dev.aihub.poc"}',
  });
  const rows = auditStatus(root);
  assert.equal(get(rows, "M1", "select_account"), false);
  assert.equal(get(rows, "L1", "Sass"), false);
  assert.equal(get(rows, "sessions", "identifier"), false);
});
