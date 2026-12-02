// M6 — vérifie que Cargo.lock est cohérent avec Cargo.toml :
//  - le paquet racine du lock a le même nom et la même version que [package] ;
//  - chaque dépendance directe de Cargo.toml est présente dans le lock.
// Usage : node scripts/check-lock.mjs [Cargo.toml] [Cargo.lock]
import { readFileSync } from "node:fs";
import { pathToFileURL } from "node:url";

const unq = (v) => v.trim().replace(/^"(.*)"$/, "$1");

function parseToml(text) {
  const sections = {};
  let cur = null;
  for (const raw of text.split(/\r?\n/)) {
    const line = raw.trim();
    if (!line || line.startsWith("#")) continue;
    const sec = line.match(/^\[(.+)\]$/);
    if (sec) {
      cur = sec[1].trim();
      sections[cur] ??= {};
      continue;
    }
    if (cur === null) continue;
    const kv = line.match(/^([A-Za-z0-9_.-]+)\s*=\s*(.*)$/);
    if (kv) sections[cur][kv[1]] = kv[2];
  }
  return sections;
}

function parseLock(text) {
  const pkgs = [];
  let cur = null;
  for (const raw of text.split(/\r?\n/)) {
    const line = raw.trim();
    if (line === "[[package]]") {
      cur = {};
      pkgs.push(cur);
      continue;
    }
    if (!cur) continue;
    const kv = line.match(/^(name|version)\s*=\s*"(.*)"$/);
    if (kv) cur[kv[1]] = kv[2];
  }
  return pkgs;
}

const DEP_SECTIONS = new Set(["dependencies", "build-dependencies", "dev-dependencies"]);

export function checkLock(tomlText, lockText) {
  const errors = [];
  const toml = parseToml(tomlText);
  const pkg = toml.package ?? {};
  const name = pkg.name && unq(pkg.name);
  const version = pkg.version && unq(pkg.version);
  if (!name || !version) return ["Cargo.toml : [package] name/version introuvables"];

  const lock = parseLock(lockText);
  const root = lock.find((p) => p.name === name);
  if (!root) errors.push(`Cargo.lock : paquet racine "${name}" absent`);
  else if (root.version !== version)
    errors.push(`Cargo.lock : "${name}" en ${root.version}, Cargo.toml en ${version} (lock périmé)`);

  const lockNames = new Set(lock.map((p) => p.name));
  for (const [sec, entries] of Object.entries(toml)) {
    if (!DEP_SECTIONS.has(sec)) continue;
    for (const key of Object.keys(entries)) {
      const dep = key.split(".")[0]; // `foo.workspace = true` -> foo
      if (!lockNames.has(dep)) errors.push(`Cargo.lock : dépendance "${dep}" (${sec}) absente`);
    }
  }
  return errors;
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const tomlPath = process.argv[2] ?? "src-tauri/Cargo.toml";
  const lockPath = process.argv[3] ?? "src-tauri/Cargo.lock";
  const errors = checkLock(readFileSync(tomlPath, "utf8"), readFileSync(lockPath, "utf8"));
  if (errors.length) {
    for (const e of errors) console.error("✗ " + e);
    process.exit(1);
  }
  console.log("✓ Cargo.lock cohérent avec Cargo.toml");
}
