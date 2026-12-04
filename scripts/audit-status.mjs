// Audit factuel et statique de l'état du dépôt par rapport à AUDIT-ai-hub.md et au fix pack.
// Ne modifie rien, ne compile rien : il lit les fichiers et cherche les marqueurs du code corrigé.
// ✅ = marqueur présent · ❌ = absent (non appliqué, ou appliqué autrement : à vérifier à la main)
// Usage : node scripts/audit-status.mjs [racine-du-dépôt]
import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { pathToFileURL } from "node:url";

const FILES = {
  main: "src-tauri/src/main.rs",
  logic: "src-tauri/src/logic.rs",
  cargo: "src-tauri/Cargo.toml",
  conf: "src-tauri/tauri.conf.json",
  pin: "scripts/identity.json",
  hub: "src/hooks/useHub.ts",
  api: "src/api.ts",
  tokens: "src/styles/_tokens.scss",
  ci: ".github/workflows/ci.yml",
  pkg: "package.json",
};

function load(root) {
  const f = {};
  for (const [k, rel] of Object.entries(FILES)) {
    const p = join(root, rel);
    f[k] = existsSync(p) ? readFileSync(p, "utf8") : "";
  }
  f.oldStyles = existsSync(join(root, "src/styles.scss"));
  f.logicCrate = existsSync(join(root, "crates/ai-hub-logic/Cargo.toml"));
  f.lockLogic = existsSync(join(root, "crates/ai-hub-logic/Cargo.lock"));
  return f;
}

/** Position de `a` avant `b` dans le corps de `fn name` (heuristique sur ~4000 caractères). */
function orderedInFn(src, name, a, b) {
  const i = src.indexOf(`fn ${name}`);
  if (i < 0) return null;
  const body = src.slice(i, i + 4000);
  const ia = body.indexOf(a);
  const ib = body.indexOf(b);
  if (ia < 0 || ib < 0) return null;
  return ia < ib;
}

export function auditStatus(root) {
  const f = load(root);
  const has = (key, re) => re.test(f[key]);
  let identOk = null;
  try {
    const conf = JSON.parse(f.conf || "{}");
    const pin = JSON.parse(f.pin || "{}");
    identOk = Boolean(conf.identifier) && conf.identifier === pin.identifier;
  } catch {
    identOk = false;
  }
  const m1 = orderedInFn(f.main, "select_account", "ensure_webview(", "webviews()");

  const rows = [
    ["base", "crate ai-hub-logic présent + dépendance Cargo", f.logicCrate && has("cargo", /ai-hub-logic/)],
    ["base", "Cargo.lock du crate commité", f.lockLogic],
    ["E1", "lecture d'état fiable (read_state)", has("main", /\bread_state\s*\(/)],
    ["E2", "écriture sérialisée (StateWriter/write_with), ancien write_atomic retiré",
      has("main", /StateWriter/) && has("main", /write_with\s*\(/) && !has("main", /fn write_atomic/)],
    ["E3", "janitor via due_ids", has("main", /\bdue_ids\s*\(/)],
    ["M1", "select_account : ensure_webview avant de masquer les autres", m1],
    ["M2", "snapshots : createRevisionGate dans useHub", has("hub", /createRevisionGate/)],
    ["M3", "popups : popup_policy", has("main", /\bpopup_policy\s*\(/)],
    ["M4", "navigation : liste blanche de schémas",
      has("logic", /matches!\(\s*url\.scheme\(\),\s*"https"/) || has("main", /ai_hub_logic::[^;]*nav_scheme_ok|nav_scheme_ok[^;]*ai_hub_logic/)],
    ["M5", "purge : purge_targets", has("main", /\bpurge_targets\s*\(/)],
    ["M6", "check-lock dans verify", has("pkg", /check-lock/)],
    ["M8", "erreur de démarrage tracée (report_startup_error)", has("main", /report_startup_error\s*\(/)],
    ["M9", "CI avec job Windows Tauri", has("ci", /tauri-windows/)],
    ["L1", "Sass : plus de unquote( global", f.tokens === "" ? null : !/(?<![.\w-])unquote\(/.test(f.tokens)],
    ["L2", "src/styles.scss supprimé", !f.oldStyles],
    ["L4", "UUID canonique (canonical_uuid)", has("main", /\bcanonical_uuid\s*\(/)],
    ["L5", "noms nettoyés (clean_name / normalize_name)",
      has("main", /\b(?:clean_name|normalize_name)\s*\(/) || has("logic", /\b(?:clean_name|normalize_name)\s*\(/)],
    ["sessions", "sauvegarde state.json (backup_once)", has("main", /\bbackup_once\s*\(/)],
    ["sessions", "migration des anciennes données (migrate_legacy_data)", has("main", /\bmigrate_legacy_data\s*\(/)],
    ["sessions", "identifier conforme à scripts/identity.json", identOk],
    ["sessions", "check:identity dans verify", has("pkg", /check-identity/)],
    ["multi-IA", "provider côté Rust (classify_for / provider_or_default)", has("main", /classify_for|provider_or_default/)],
    ["multi-IA", "provider côté API TypeScript", has("api", /provider/)],
  ];
  return rows.map(([id, label, ok]) => ({ id, label, ok }));
}

export function formatRows(rows) {
  const icon = (ok) => (ok === null ? "❔" : ok ? "✅" : "❌");
  const lines = ["| ID | Contrôle | État |", "|---|---|---|"];
  for (const r of rows) lines.push(`| ${r.id} | ${r.label} | ${icon(r.ok)} |`);
  const done = rows.filter((r) => r.ok === true).length;
  lines.push("", `${done}/${rows.length} marqueurs présents (❔ = fichier introuvable ou fonction non repérée).`);
  return lines.join("\n");
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  console.log(formatRows(auditStatus(process.argv[2] ?? ".")));
}
