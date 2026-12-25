// Garde-fou « la sidebar d'AI Hub ne change pas » (étape E0 du plan AI Companion).
//
// Ce que le script vérifie, tout depuis `scripts/sidebar-frozen.json` (la référence prise AVANT le projet) :
//   1. les fichiers de la sidebar ont le même contenu (SHA-256, fins de ligne normalisées) ;
//   2. les deux fichiers partagés (App.tsx, main.scss) ont exactement l'empreinte attendue : la seule retouche
//      autorisée est celle décrite dans docs/COMPANION.md, épinglée par `--pin-shared` ;
//   3. les fonctions Rust qui dimensionnent la fenêtre et la sidebar sont identiques ;
//   4. le CSS compilé de la sidebar est identique (hors règles Companion) ;
//   5. une fois `enforceGraph` activé : rien de Companion n'est importé à l'exécution par l'entrée de la sidebar.
//
// Usage : node scripts/check-sidebar-frozen.mjs [--write | --pin-shared]
//   --write       régénère TOUTE la référence : à n'utiliser que sur le commit d'origine, jamais pour « faire passer ».
//   --pin-shared  épingle l'empreinte actuelle des fichiers partagés après une retouche relue.
import { createHash } from "node:crypto";
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join, posix } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
export const CONFIG_PATH = "scripts/sidebar-frozen.json";

/** Fichiers dont le contenu ne doit jamais changer. */
export const FROZEN_FILES = [
  "src/components/Sidebar.tsx",
  "src/components/AccountList.tsx",
  "src/components/AccountItem.tsx",
  "src/components/StatusPanel.tsx",
  "src/components/Maintenance.tsx",
  "src/components/ProviderPicker.tsx",
  "src/components/Icon.tsx",
  "src/hooks/useHub.ts",
  "src/hooks/revision.ts",
  "src/providers.ts",
  "src/lib/format.ts",
  "src/styles/_tokens.scss",
  "src/styles/_base.scss",
  "src/styles/_sidebar.scss",
  "src/styles/_accounts.scss",
  "src/styles/_status.scss",
  "src/styles/_responsive.scss",
  "src/styles/_provider-picker.scss",
  "src/main.tsx",
  "index.html",
  "src-tauri/capabilities/default.json",
];

/** Fichiers partagés avec Companion : retouche bornée, empreinte attendue épinglée. */
export const SHARED_FILES = ["src/App.tsx", "src/styles/main.scss"];

/** Fonctions Rust (ou blocs) qui fixent la géométrie de la fenêtre : jamais modifiées. */
export const RUST_FUNCTIONS = {
  layout: { file: "src-tauri/src/main.rs", kind: "fn" },
  geometry: { file: "src-tauri/src/main.rs", kind: "fn" },
  current_sidebar: { file: "src-tauri/src/main.rs", kind: "fn" },
  remember_window_size: { file: "src-tauri/src/main.rs", kind: "fn" },
  sidebar_width: { file: "src-tauri/src/logic.rs", kind: "fn" },
  main_window_block: {
    file: "src-tauri/src/main.rs",
    kind: "between",
    start: 'let win = WindowBuilder::new(app, "main")',
    end: "_ => {}\n            });",
  },
};

export const sha256 = (text) => createHash("sha256").update(normalizeEol(text)).digest("hex");
export const normalizeEol = (text) => text.replace(/\r\n/g, "\n");

/** Index de l'accolade fermante qui correspond à l'accolade ouvrante `open` (Rust : ignore chaînes, commentaires, caractères). */
function matchBrace(src, open) {
  let depth = 0;
  for (let i = open; i < src.length; i++) {
    const c = src[i];
    const n = src[i + 1];
    if (c === "/" && n === "/") { i = src.indexOf("\n", i); if (i < 0) return -1; continue; }
    if (c === "/" && n === "*") {
      let level = 1; i += 2;
      while (i < src.length && level > 0) {
        if (src[i] === "/" && src[i + 1] === "*") { level++; i += 2; }
        else if (src[i] === "*" && src[i + 1] === "/") { level--; i += 2; }
        else i++;
      }
      i--; continue;
    }
    if (c === "r" && (n === '"' || n === "#")) {
      let j = i + 1; let hashes = 0;
      while (src[j] === "#") { hashes++; j++; }
      if (src[j] === '"' && !/[A-Za-z0-9_]/.test(src[i - 1] ?? " ")) {
        const closing = `"${"#".repeat(hashes)}`;
        const end = src.indexOf(closing, j + 1);
        if (end < 0) return -1;
        i = end + closing.length - 1; continue;
      }
    }
    if (c === '"') {
      i++;
      while (i < src.length && src[i] !== '"') { if (src[i] === "\\") i++; i++; }
      continue;
    }
    if (c === "'") {
      if (n === "\\") { const end = src.indexOf("'", i + 2); i = end < 0 ? i + 1 : end; continue; }
      if (src[i + 2] === "'") { i += 2; continue; }
      continue; // durée de vie (`'a`)
    }
    if (c === "{") depth++;
    else if (c === "}") { depth--; if (depth === 0) return i; }
  }
  return -1;
}

/** Texte complet de `fn name(...) { ... }`, ou null si introuvable. */
export function extractRustFunction(source, name) {
  const re = new RegExp(`(^|\\n)[ \\t]*(?:pub(?:\\([^)]*\\))?\\s+)?(?:async\\s+)?fn\\s+${name}\\b`);
  const m = re.exec(source);
  if (!m) return null;
  const start = m.index + (m[1] ? 1 : 0);
  const open = source.indexOf("{", m.index + m[0].length);
  if (open < 0) return null;
  const close = matchBrace(source, open);
  return close < 0 ? null : source.slice(start, close + 1);
}

export function extractBetween(source, start, end) {
  const from = source.indexOf(start);
  if (from < 0) return null;
  const to = source.indexOf(end, from);
  return to < 0 ? null : source.slice(from, to + end.length);
}

function extractRust(source, spec, name) {
  return spec.kind === "fn" ? extractRustFunction(source, name) : extractBetween(source, spec.start, spec.end);
}

/** CSS compilé de main.scss SANS les règles Companion (la ligne `@use "companion"` est ignorée). */
export function compileSidebarCss(mainScss, dir) {
  const require = createRequire(import.meta.url);
  const sass = require("sass");
  const source = normalizeEol(mainScss).replace(/^@use\s+"companion"\s*;\s*$/m, "");
  return normalizeEol(sass.compileString(source, { loadPaths: [dir], style: "expanded" }).css);
}

const IMPORT_RE = /(?:^|\n)\s*(import|export)\s+(type\s+)?(?:[^'";]*?\s+from\s+)?["']([^"']+)["']/g;
const USE_RE = /@(?:use|import|forward)\s+"([^"]+)"/g;

function resolveModule(files, fromFile, spec) {
  const base = posix.normalize(posix.join(posix.dirname(fromFile), spec));
  const candidates = [base, `${base}.ts`, `${base}.tsx`, `${base}/index.ts`, `${base}/index.tsx`, `${base}.scss`,
    posix.join(posix.dirname(base), `_${posix.basename(base)}.scss`)];
  return candidates.find((c) => files.has(c)) ?? null;
}

/** Fichiers atteints à l'exécution depuis `entry` (les `import type` sont effacés à la compilation et ignorés). */
export function reachable(files, entry) {
  const seen = new Set();
  const stack = [entry];
  while (stack.length) {
    const file = stack.pop();
    if (seen.has(file) || !files.has(file)) continue;
    seen.add(file);
    const text = files.get(file);
    const specs = [];
    if (file.endsWith(".scss")) for (const m of text.matchAll(USE_RE)) specs.push(m[1]);
    else for (const m of text.matchAll(IMPORT_RE)) if (!m[2]) specs.push(m[3]);
    for (const raw of specs) {
      // SCSS : `@use "base"` est relatif au fichier ; en TypeScript seuls les chemins relatifs sont du code du dépôt.
      const spec = file.endsWith(".scss") && !raw.startsWith(".") && !raw.startsWith("sass:") ? `./${raw}` : raw;
      if (!spec.startsWith(".")) continue;
      const target = resolveModule(files, file, spec);
      if (target) stack.push(target);
    }
  }
  return seen;
}

/**
 * @param {{ files: Map<string,string>, config: any, rust: Map<string,string>, css: string|null, graphFiles?: Map<string,string> }} input
 * @returns {string[]} les écarts, vide si tout est en ordre
 */
export function checkSidebarFrozen({ files, config, rust, css, graphFiles }) {
  const errors = [];
  for (const [path, expected] of Object.entries(config.frozen ?? {})) {
    if (!files.has(path)) errors.push(`${path} : fichier gelé introuvable`);
    else if (sha256(files.get(path)) !== expected) errors.push(`${path} : le contenu a changé (fichier gelé de la sidebar)`);
  }
  for (const [path, { expected }] of Object.entries(config.shared ?? {})) {
    if (!files.has(path)) errors.push(`${path} : fichier partagé introuvable`);
    else if (sha256(files.get(path)) !== expected) errors.push(`${path} : retouche non prévue (l'empreinte épinglée ne correspond pas)`);
  }
  for (const [name, { file, sha }] of Object.entries(config.rustFunctions ?? {})) {
    const spec = RUST_FUNCTIONS[name];
    const source = rust.get(file);
    const text = source && spec ? extractRust(source, spec, name) : null;
    if (text === null) errors.push(`${file} : « ${name} » introuvable (fonction native protégée)`);
    else if (sha256(text) !== sha) errors.push(`${file} : « ${name} » a changé (fonction native protégée de la sidebar)`);
  }
  if (config.sidebarCssSha256) {
    if (css === null) errors.push("CSS de la sidebar : compilation impossible (installer les dépendances : npm ci)");
    else if (sha256(css) !== config.sidebarCssSha256) errors.push("CSS compilé de la sidebar : différent de la référence");
  }
  if (config.enforceGraph && graphFiles) {
    for (const file of reachable(graphFiles, "src/main.tsx")) {
      if (/companion/i.test(file)) errors.push(`${file} : atteint par l'entrée de la sidebar (Companion doit avoir sa propre entrée)`);
    }
  }
  return errors;
}

function readText(path) {
  return readFileSync(join(root, path), "utf8");
}

function loadSources(config) {
  const files = new Map();
  for (const path of [...Object.keys(config.frozen ?? FROZEN_FILES), ...SHARED_FILES]) {
    if (existsSync(join(root, path))) files.set(path, readText(path));
  }
  const rust = new Map();
  for (const spec of Object.values(RUST_FUNCTIONS)) if (!rust.has(spec.file)) rust.set(spec.file, readText(spec.file));
  return { files, rust };
}

function graphSources() {
  const files = new Map();
  const walk = (dir) => {
    // lecture récursive minimale de src/
    for (const entry of readdirSyncSafe(join(root, dir))) {
      const rel = posix.join(dir, entry.name);
      if (entry.isDirectory()) walk(rel);
      else if (/\.(tsx?|scss)$/.test(entry.name)) files.set(rel, readText(rel));
    }
  };
  walk("src");
  return files;
}

import { readdirSync } from "node:fs";
function readdirSyncSafe(dir) {
  try { return readdirSync(dir, { withFileTypes: true }); } catch { return []; }
}

function currentCss() {
  try {
    return compileSidebarCss(readText("src/styles/main.scss"), join(root, "src/styles"));
  } catch (e) {
    console.error(`(avertissement) ${e instanceof Error ? e.message : e}`);
    return null;
  }
}

function buildReference(baselineCommit) {
  const sources = loadSources({ frozen: Object.fromEntries(FROZEN_FILES.map((f) => [f, 1])) });
  const config = {
    description:
      "Référence de la sidebar AI Hub prise avant le projet AI Companion. Générée par `node scripts/check-sidebar-frozen.mjs --write` sur le commit d'origine ; ne pas régénérer pour faire passer un test.",
    baselineCommit,
    enforceGraph: false,
    frozen: Object.fromEntries(FROZEN_FILES.map((f) => [f, sha256(sources.files.get(f))])),
    shared: Object.fromEntries(SHARED_FILES.map((f) => [f, { baseline: sha256(sources.files.get(f)), expected: sha256(sources.files.get(f)) }])),
    rustFunctions: Object.fromEntries(
      Object.entries(RUST_FUNCTIONS).map(([name, spec]) => {
        const text = extractRust(sources.rust.get(spec.file), spec, name);
        if (text === null) throw new Error(`${spec.file} : « ${name} » introuvable`);
        return [name, { file: spec.file, sha: sha256(text) }];
      }),
    ),
    sidebarCssSha256: sha256(currentCss() ?? (() => { throw new Error("sass indisponible"); })()),
  };
  return config;
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const mode = process.argv[2];
  if (mode === "--write") {
    const commit = process.argv[3] ?? "unknown";
    writeFileSync(join(root, CONFIG_PATH), `${JSON.stringify(buildReference(commit), null, 2)}\n`);
    console.log(`Référence écrite dans ${CONFIG_PATH} (commit d'origine : ${commit})`);
  } else if (mode === "--pin-shared") {
    const config = JSON.parse(readText(CONFIG_PATH));
    for (const path of SHARED_FILES) config.shared[path].expected = sha256(readText(path));
    config.enforceGraph = true;
    writeFileSync(join(root, CONFIG_PATH), `${JSON.stringify(config, null, 2)}\n`);
    console.log("Empreintes des fichiers partagés épinglées ; contrôle du graphe d'imports activé.");
  } else {
    const config = JSON.parse(readText(CONFIG_PATH));
    const { files, rust } = loadSources(config);
    const errors = checkSidebarFrozen({ files, config, rust, css: currentCss(), graphFiles: graphSources() });
    if (errors.length) {
      for (const e of errors) console.error(`✗ ${e}`);
      console.error("\nLa sidebar d'AI Hub doit rester inchangée : annuler la modification (ou la discuter) avant de continuer.");
      process.exit(1);
    }
    console.log(`✓ sidebar inchangée : ${Object.keys(config.frozen).length} fichiers gelés, ${Object.keys(config.shared).length} partagés, ${Object.keys(config.rustFunctions).length} fonctions natives, CSS compilé identique`);
  }
}
