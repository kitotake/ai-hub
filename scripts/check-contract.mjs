// Static contract check between the Rust backend and the TypeScript frontend.
// Verifies: command names + argument names, event names, serialised struct fields, page states.
// It is a text-level check (no compiler involved): it catches drift, not type errors.
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const rust = readFileSync(join(root, "src-tauri/src/main.rs"), "utf8");
const rustCompanion = readFileSync(join(root, "src-tauri/src/companion.rs"), "utf8");
const commandSource = `${rust}\n${rustCompanion}`;
const providers = readFileSync(join(root, "crates/ai-hub-logic/src/providers.rs"), "utf8");
// L'API de la sidebar (src/api.ts) et celle de Companion (src/companion/api.ts, entrée frontend à part).
const api = `${readFileSync(join(root, "src/api.ts"), "utf8")}\n${readFileSync(join(root, "src/companion/api.ts"), "utf8")}`;
const mock = readFileSync(join(root, "tests/ui/mock-tauri.ts"), "utf8");

const problems = [];
const fail = (m) => problems.push(m);
const camel = (s) => s.replace(/_([a-z])/g, (_, c) => c.toUpperCase());
const eq = (a, b) => a.length === b.length && a.every((x) => b.includes(x));
const sorted = (xs) => [...new Set(xs)].sort();

// ---- commands defined in Rust
const injected = /^(AppHandle|State|CompanionState|Window|Webview|WebviewWindow)\b/;
const commands = new Map();
for (const m of commandSource.matchAll(/#\[tauri::command\]\s*(?:pub\s+)?(?:async\s+)?fn\s+(\w+)\s*\(([\s\S]*?)\)\s*->/g)) {
  const args = m[2]
    .split(",")
    .map((p) => p.trim())
    .filter(Boolean)
    .map((p) => { const i = p.indexOf(":"); return [p.slice(0, i).trim(), p.slice(i + 1).trim()]; })
    .filter(([, type]) => !injected.test(type))
    .map(([name]) => camel(name));
  commands.set(m[1], sorted(args));
}

// ---- registered in generate_handler!
const handler = sorted((rust.match(/generate_handler!\[([\s\S]*?)\]/)?.[1] ?? "").split(",").map((s) => s.trim()).filter(Boolean));
if (!eq(sorted([...commands.keys()]), handler)) {
  fail(`#[tauri::command] fns ${JSON.stringify(sorted([...commands.keys()]))} != generate_handler ${JSON.stringify(handler)}`);
}

// ---- invoked from TypeScript
const invoked = new Map();
for (const m of api.matchAll(/invoke<[^(]*>\(\s*"(\w+)"\s*(?:,\s*\{([^}]*)\})?\s*\)/g)) {
  const args = (m[2] ?? "").split(",").map((s) => s.trim().split(":")[0].trim()).filter(Boolean);
  invoked.set(m[1], sorted(args));
}
for (const [name, args] of invoked) {
  if (!commands.has(name)) fail(`TS invokes "${name}" but no such Rust command exists`);
  else if (!eq(args, commands.get(name))) fail(`"${name}": TS sends ${JSON.stringify(args)} but Rust expects ${JSON.stringify(commands.get(name))}`);
}
for (const name of commands.keys()) if (!invoked.has(name)) fail(`Rust command "${name}" is never invoked from api.ts`);

// ---- the UI-test mock must implement exactly the commands the app exposes
const mocked = sorted([...mock.matchAll(/case\s+"(\w+)"/g)].map((m) => m[1]));
if (!eq(mocked, sorted([...commands.keys()]))) {
  fail(`tests/ui/mock-tauri.ts implements ${JSON.stringify(mocked)} but Rust exposes ${JSON.stringify(sorted([...commands.keys()]))}`);
}

// ---- events
const rustEvents = sorted([...rust.matchAll(/emit_to\(\s*"ui"\s*,\s*"([\w-]+)"/g)].map((m) => m[1]));
const tsEvents = sorted([...api.matchAll(/listen<[^(]*>\(\s*"([\w-]+)"/g)].map((m) => m[1]));
if (!eq(rustEvents, tsEvents)) fail(`events: Rust emits ${JSON.stringify(rustEvents)} but TS listens to ${JSON.stringify(tsEvents)}`);

// ---- serialised struct fields
const rustFields = (name) => {
  const body = rust.match(new RegExp(`struct ${name}\\s*\\{([\\s\\S]*?)\\n\\}`))?.[1];
  if (!body) return null;
  return sorted(body.split("\n").map((l) => l.trim()).filter((l) => !l.startsWith("//") && !l.startsWith("#")).map((l) => l.match(/^(?:pub\s+)?(\w+)\s*:/)?.[1]).filter(Boolean));
};
const tsFields = (name) => {
  const body = api.match(new RegExp(`export interface ${name}\\s*\\{([\\s\\S]*?)\\n\\}`))?.[1];
  if (!body) return null;
  return sorted(body.split("\n").map((l) => l.trim()).filter((l) => !l.startsWith("//") && !l.startsWith("/*") && !l.startsWith("*")).map((l) => l.match(/^(\w+)\??\s*:/)?.[1]).filter(Boolean));
};
for (const name of ["Account", "PageState", "Snapshot", "Notice"]) {
  const r = rustFields(name);
  const t = tsFields(name);
  if (!r || !t) fail(`struct/interface ${name} not found (rust=${!!r}, ts=${!!t})`);
  else if (!eq(r, t)) fail(`${name}: Rust fields ${JSON.stringify(r)} != TS fields ${JSON.stringify(t)}`);
}

// ---- page states
const classifyBody = providers.match(/pub fn classify_for[\s\S]*?\n\}/)?.[0] ?? "";
const rustStates = sorted([
  ...[...classifyBody.matchAll(/"(\w+)"/g)].map((m) => m[1]).filter((s) => !["https", "http", "about", "chrome-error"].includes(s)),
  ...[...rust.matchAll(/PageState::new\([^,]+,\s*"(\w+)"/g)].map((m) => m[1]),
  ...[...rust.matchAll(/\(\s*"(loading)"\s*,\s*None\s*\)/g)].map((m) => m[1]),
]);
const union = api.match(/export type PageStateName\s*=([\s\S]*?);/)?.[1] ?? "";
const tsStates = sorted([...union.matchAll(/"(\w+)"/g)].map((m) => m[1]).filter((s) => s !== "idle"));
if (!eq(rustStates, tsStates)) fail(`page states: Rust ${JSON.stringify(rustStates)} != TS ${JSON.stringify(tsStates)}`);

// ---- project-level consistency
const readJson = (f) => JSON.parse(readFileSync(join(root, f), "utf8"));
const pkg = readJson("package.json");
const conf = readJson("src-tauri/tauri.conf.json");
const cap = readJson("src-tauri/capabilities/default.json");
const cargo = readFileSync(join(root, "src-tauri/Cargo.toml"), "utf8");
const bench = readFileSync(join(root, "BENCHMARK.ps1"), "utf8");
const readme = readFileSync(join(root, "README.md"), "utf8");

const cargoVersion = /^version\s*=\s*"([^"]+)"/m.exec(cargo)?.[1];
if (!(pkg.version === conf.version && conf.version === cargoVersion)) {
  fail(`versions differ: package.json=${pkg.version} tauri.conf.json=${conf.version} Cargo.toml=${cargoVersion}`);
}
const uiLabel = /WebviewBuilder::new\(\s*"([\w-]+)"\s*,\s*WebviewUrl::App/.exec(rust)?.[1];
if (!uiLabel || !(cap.webviews ?? []).includes(uiLabel)) {
  fail(`capability webviews ${JSON.stringify(cap.webviews)} must contain the local UI webview label "${uiLabel}"`);
}
if ((cap.webviews ?? []).some((w) => w.startsWith("acc-") || w === "*") || (cap.windows ?? []).includes("*")) {
  fail("capability must not grant IPC to instance webviews (remote content)");
}
const benchId = /\$Identifier\s*=\s*"([^"]+)"/.exec(bench)?.[1];
if (benchId !== conf.identifier) fail(`BENCHMARK.ps1 identifier "${benchId}" != tauri.conf.json "${conf.identifier}"`);
if (!readme.includes(conf.identifier)) fail(`README never mentions the identifier ${conf.identifier}`);
if (!/features\s*=\s*\[[^\]]*"unstable"/.test(cargo)) fail('Cargo.toml: tauri needs the "unstable" feature (multiwebview)');
if (!conf.app?.security?.csp) fail("tauri.conf.json: production CSP is missing");

if (problems.length) {
  console.error("CONTRACT CHECK FAILED:\n - " + problems.join("\n - "));
  process.exit(1);
}
console.log(`contract OK: ${commands.size} commands (+ mock parity), ${rustEvents.length} events, 4 structs, ${tsStates.length} page states, project consistency`);
