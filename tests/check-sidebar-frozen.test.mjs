import { test } from "node:test";
import assert from "node:assert/strict";
import {
  checkSidebarFrozen,
  extractBetween,
  extractRustFunction,
  reachable,
  sha256,
} from "../scripts/check-sidebar-frozen.mjs";

const RUST = `
fn other() { let s = "}"; }
// fn layout() { not real }
fn layout(app: &AppHandle) {
    let msg = format!("{{ not a block }}");
    let c = '{';
    if true { println!("x"); }
}
fn after() {}
`;

function config(extra = {}) {
  return {
    frozen: { "a.ts": sha256("one") },
    shared: { "App.tsx": { baseline: sha256("app"), expected: sha256("app") } },
    rustFunctions: { layout: { file: "main.rs", sha: sha256(extractRustFunction(RUST, "layout")) } },
    ...extra,
  };
}
const inputs = (over = {}) => ({
  files: new Map([["a.ts", "one"], ["App.tsx", "app"]]),
  config: config(),
  rust: new Map([["main.rs", RUST]]),
  css: null,
  ...over,
});

test("une sidebar intacte ne produit aucun écart", () => {
  assert.deepEqual(checkSidebarFrozen(inputs()), []);
});

test("un fichier gelé modifié est signalé", () => {
  const errors = checkSidebarFrozen(inputs({ files: new Map([["a.ts", "one!"], ["App.tsx", "app"]]) }));
  assert.equal(errors.length, 1);
  assert.match(errors[0], /a\.ts.*changé/);
});

test("un fichier gelé absent est signalé", () => {
  const errors = checkSidebarFrozen(inputs({ files: new Map([["App.tsx", "app"]]) }));
  assert.match(errors[0], /introuvable/);
});

test("un fichier partagé ne peut changer que vers l'empreinte épinglée", () => {
  const errors = checkSidebarFrozen(inputs({ files: new Map([["a.ts", "one"], ["App.tsx", "app2"]]) }));
  assert.match(errors[0], /retouche non prévue/);
  const pinned = config({ shared: { "App.tsx": { baseline: sha256("app"), expected: sha256("app2") } } });
  assert.deepEqual(checkSidebarFrozen(inputs({ config: pinned, files: new Map([["a.ts", "one"], ["App.tsx", "app2"]]) })), []);
});

test("les fins de ligne Windows ne changent pas l'empreinte", () => {
  assert.equal(sha256("a\r\nb\r\n"), sha256("a\nb\n"));
});

test("une fonction Rust protégée modifiée est signalée, une autre fonction non", () => {
  const edited = RUST.replace('println!("x")', 'println!("y")');
  assert.match(checkSidebarFrozen(inputs({ rust: new Map([["main.rs", edited]]) }))[0], /« layout » a changé/);
  const unrelated = RUST.replace("fn after() {}", "fn after() { let z = 1; }");
  assert.deepEqual(checkSidebarFrozen(inputs({ rust: new Map([["main.rs", unrelated]]) })), []);
});

test("l'extraction Rust ignore accolades dans chaînes, caractères et commentaires", () => {
  const text = extractRustFunction(RUST, "layout");
  assert.ok(text.startsWith("fn layout"));
  assert.ok(text.endsWith("}"));
  assert.ok(text.includes("println"));
  assert.ok(!text.includes("fn after"));
  assert.equal(extractRustFunction(RUST, "missing"), null);
});

test("extractBetween renvoie le bloc d'ancre à ancre, ou null", () => {
  assert.equal(extractBetween("aXbYc", "X", "Y"), "XbY");
  assert.equal(extractBetween("aXb", "X", "Y"), null);
});

test("le CSS compilé de la sidebar est comparé à la référence", () => {
  const cfg = config({ sidebarCssSha256: sha256(".a{}") });
  assert.deepEqual(checkSidebarFrozen(inputs({ config: cfg, css: ".a{}" })), []);
  assert.match(checkSidebarFrozen(inputs({ config: cfg, css: ".b{}" }))[0], /CSS compilé/);
  assert.match(checkSidebarFrozen(inputs({ config: cfg, css: null }))[0], /compilation impossible/);
});

test("le graphe d'imports de la sidebar ne doit atteindre rien de Companion (une fois activé)", () => {
  const graph = new Map([
    ["src/main.tsx", 'import App from "./App";\nimport "./styles/main.scss";'],
    ["src/App.tsx", 'import { Companion } from "./components/Companion";\nimport type { X } from "./companion/contract";'],
    ["src/components/Companion.tsx", "export const Companion = 1;"],
    ["src/companion/contract.ts", "export type X = 1;"],
    ["src/styles/main.scss", '@use "base";\n@use "companion";'],
    ["src/styles/_base.scss", ""],
    ["src/styles/_companion.scss", ""],
  ]);
  assert.ok(reachable(graph, "src/main.tsx").has("src/components/Companion.tsx"));
  assert.ok(!reachable(graph, "src/main.tsx").has("src/companion/contract.ts"), "import type est effacé à la compilation");
  const off = checkSidebarFrozen(inputs({ graphFiles: graph }));
  assert.deepEqual(off, []);
  const on = checkSidebarFrozen(inputs({ config: config({ enforceGraph: true }), graphFiles: graph }));
  assert.equal(on.filter((e) => /Companion/i.test(e)).length, 2);
});
