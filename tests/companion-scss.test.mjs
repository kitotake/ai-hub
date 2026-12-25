import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";

const require = createRequire(import.meta.url);
const sass = require("sass");

// Every rule of the Companion stylesheet must be scoped under `.cp-`: the partial can then be loaded next to any
// other page without touching it (the sidebar does not load it at all; this keeps it that way by construction).
test("tous les sélecteurs de _companion.scss commencent par .cp-", () => {
  const css = sass.compile("src/styles/companion-window.scss", { loadPaths: ["src/styles"], style: "expanded" }).css;
  const base = sass.compile("src/styles/_base.scss", { loadPaths: ["src/styles"], style: "expanded" }).css;
  const companionOnly = css.slice(base.length > 0 && css.startsWith(base) ? base.length : 0);
  const selectors = [...companionOnly.matchAll(/(^|\})\s*([^{}@]+)\{/g)].map((m) => m[2].trim()).filter((s) => !/^(from|to|\d+%|0%)/.test(s));
  assert.ok(selectors.length > 50, `trop peu de sélecteurs analysés (${selectors.length})`);
  const offenders = selectors.flatMap((list) => list.split(",").map((s) => s.trim())).filter((s) => !s.includes(".cp-"));
  assert.deepEqual(offenders, [], `sélecteurs non préfixés : ${offenders.join(" | ")}`);
});

test("l'entrée de la sidebar ne charge pas la feuille de Companion", () => {
  const main = readFileSync("src/styles/main.scss", "utf8");
  assert.ok(!/@use\s+"companion"/.test(main));
  assert.ok(!/\.cp-/.test(sass.compile("src/styles/main.scss", { loadPaths: ["src/styles"] }).css));
});
