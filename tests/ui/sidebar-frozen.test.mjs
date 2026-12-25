// Instantané de la sidebar d'AI Hub (étape E0 du plan AI Companion) : la structure du DOM et les styles calculés
// de chaque état de la sidebar doivent rester identiques à la référence prise AVANT le projet.
//
//   npm run test:ui                         compare à tests/ui/__snapshots__/sidebar-baseline.json
//   UPDATE_SIDEBAR_BASELINE=1 npm run test:ui   réécrit la référence : UNIQUEMENT sur le commit d'origine
//                                              (voir docs/COMPANION.md), jamais pour faire passer un écart.
//
// Les mesures dépendantes des polices (largeur/hauteur du texte) sont volontairement exclues : la référence reste
// valable sous Windows et Linux. On compare les styles CSS calculés, les attributs d'accessibilité, la structure,
// et la géométrie qui ne dépend que de la fenêtre (position et largeur du conteneur et de ses enfants directs).
import assert from "node:assert/strict";
import { after, before, test } from "node:test";
import { createRequire } from "node:module";
import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { buildUi } from "./build.mjs";

const require = createRequire(import.meta.url);
const { chromium } = require("playwright");
const here = dirname(fileURLToPath(import.meta.url));
const BASELINE = join(here, "__snapshots__", "sidebar-baseline.json");
const UPDATE = process.env.UPDATE_SIDEBAR_BASELINE === "1";

let browser;
let indexUrl;
const results = {};

before(async () => {
  const { out } = await buildUi();
  indexUrl = pathToFileURL(join(out, "index.html")).href;
  browser = await chromium.launch(process.env.CHROMIUM_PATH ? { executablePath: process.env.CHROMIUM_PATH } : {});
});
after(async () => {
  await browser?.close();
  if (UPDATE) writeFileSync(BASELINE, serialize(results));
});

const PROPS = [
  "display", "position", "box-sizing", "flex-direction", "flex-wrap", "flex-grow", "flex-shrink", "flex-basis",
  "align-items", "align-self", "justify-content", "gap", "grid-template-columns", "overflow-x", "overflow-y",
  "text-overflow", "white-space", "min-width", "max-width", "min-height", "max-height",
  "margin-top", "margin-right", "margin-bottom", "margin-left",
  "padding-top", "padding-right", "padding-bottom", "padding-left",
  "border-top-width", "border-right-width", "border-bottom-width", "border-left-width",
  "border-top-style", "border-right-style", "border-bottom-style", "border-left-style",
  "border-top-color", "border-right-color", "border-bottom-color", "border-left-color",
  "border-top-left-radius", "border-top-right-radius", "border-bottom-right-radius", "border-bottom-left-radius",
  "color", "background-color", "background-image", "opacity", "box-shadow", "outline-style",
  "font-family", "font-size", "font-weight", "font-style", "line-height", "letter-spacing", "text-transform",
  "text-align", "text-decoration-line", "cursor", "z-index", "visibility", "pointer-events", "user-select",
];

/** Exécuté dans la page : structure + styles calculés de tout `#root`. */
function capture(props) {
  const norm = (s) => (s ?? "").replace(/\d+(\.\d+)?/g, "#").replace(/\s+/g, " ").trim();
  const out = [];
  const walk = (el, path) => {
    if (["SCRIPT", "STYLE"].includes(el.tagName)) return;
    const cs = getComputedStyle(el);
    const style = {};
    for (const p of props) style[p] = cs.getPropertyValue(p);
    const own = [...el.childNodes].filter((n) => n.nodeType === 3).map((n) => n.textContent).join(" ");
    const entry = {
      path,
      tag: el.tagName.toLowerCase(),
      cls: typeof el.className === "string" ? el.className : "",
      role: el.getAttribute("role"),
      label: el.hasAttribute("aria-label") ? norm(el.getAttribute("aria-label")) : null,
      title: el.hasAttribute("title") ? norm(el.getAttribute("title")) : null,
      text: norm(own).slice(0, 40),
      style,
    };
    const parent = el.parentElement;
    const isRoot = el.classList.contains("sidebar");
    const isChild = parent && parent.classList.contains("sidebar");
    if (isRoot || isChild || el.matches("li.account")) {
      const r = el.getBoundingClientRect();
      entry.rect = isRoot ? { x: Math.round(r.x), w: Math.round(r.width), h: Math.round(r.height) } : { x: Math.round(r.x), w: Math.round(r.width) };
    }
    out.push(entry);
    [...el.children].forEach((child, i) => walk(child, `${path}.${i}`));
  };
  walk(document.getElementById("root"), "0");
  return out;
}

async function open(fn, { width = 260, height = 800, preFail } = {}) {
  const ctx = await browser.newContext({ viewport: { width, height }, deviceScaleFactor: 2 });
  const page = await ctx.newPage();
  const errors = [];
  page.on("pageerror", (e) => errors.push(`pageerror: ${e.message}`));
  page.on("console", (m) => { if (m.type() === "error") errors.push(`console: ${m.text()}`); });
  await page.exposeFunction("__hostResize", (w) => page.setViewportSize({ width: w, height }));
  if (preFail) await page.addInitScript((p) => { window.__preFail = p; }, preFail);
  await page.goto(indexUrl);
  try {
    await fn(page);
    await page.addStyleTag({ content: "*,*::before,*::after{transition:none!important;animation:none!important;caret-color:transparent!important}" });
    await page.waitForTimeout(250);
    const snapshot = await page.evaluate(capture, PROPS);
    assert.deepEqual(errors, [], "page/console errors were raised");
    return snapshot;
  } finally {
    await ctx.close();
  }
}

const row = (page, name) => page.locator("li.account", { hasText: name });
const reveal = async (page, name) => {
  await row(page, name).hover();
  await row(page, name).getByRole("button", { name: `More options for ${name}` }).click();
};

const STATES = {
  "initial@260": { run: async (page) => { await page.waitForSelector("li.account"); } },
  "selected-loaded@260": {
    run: async (page) => {
      await row(page, "Claude 1").locator(".pick").click();
      await page.locator(".pill", { hasText: "loaded" }).waitFor();
    },
  },
  "rename@260": {
    run: async (page) => {
      await row(page, "Claude 1").locator(".pick").click();
      await reveal(page, "Claude 1");
      await page.getByRole("button", { name: "Rename Claude 1" }).click();
      await page.getByLabel("New name for Claude 1").waitFor();
    },
  },
  "delete-confirm@260": {
    run: async (page) => {
      await row(page, "Claude 1").locator(".pick").click();
      await reveal(page, "Claude 1");
      await page.getByRole("button", { name: "Delete Claude 1" }).click();
      await page.getByRole("button", { name: "Confirm deletion of Claude 1" }).waitFor();
    },
  },
  "maintenance@260": {
    height: 900,
    run: async (page) => {
      await page.locator("summary", { hasText: "Memory and maintenance" }).click();
      await page.getByRole("button", { name: "Scan" }).click();
      await page.getByText("None found.").waitFor();
    },
  },
  "provider-picker@260": {
    run: async (page) => {
      await page.getByRole("button", { name: "Add instance" }).click();
      await page.getByRole("button", { name: "ChatGPT", exact: true }).waitFor();
    },
  },
  "compact@68": {
    run: async (page) => {
      await row(page, "Claude 1").locator(".pick").click();
      await page.getByRole("button", { name: "Collapse sidebar" }).click();
      await page.locator(".sidebar.compact").waitFor();
    },
  },
  "backend-unreachable@260": {
    preFail: { get_state: "connection refused" },
    run: async (page) => { await page.getByRole("alert").filter({ hasText: "Could not reach the backend" }).waitFor(); },
  },
};

/** Les styles calculés sont dédupliqués (la plupart des éléments en partagent) : la référence reste lisible et petite. */
function serialize(all) {
  const table = [];
  const index = new Map();
  const styleId = (style) => {
    const key = JSON.stringify(style);
    if (!index.has(key)) { index.set(key, table.length); table.push(style); }
    return index.get(key);
  };
  const keys = Object.keys(all).sort();
  const lines = ["{", '  "_comment": "Référence de la sidebar AI Hub (voir tests/ui/sidebar-frozen.test.mjs). Ne pas régénérer pour faire passer un écart.",'];
  lines.push('  "_styles": [');
  const states = keys.map((key) => [key, all[key].map(({ style, ...rest }) => ({ ...rest, s: styleId(style) }))]);
  table.forEach((style, i) => lines.push(`    ${JSON.stringify(style)}${i < table.length - 1 ? "," : ""}`));
  lines.push("  ],");
  states.forEach(([key, els], i) => {
    lines.push(`  ${JSON.stringify(key)}: [`);
    els.forEach((el, j) => lines.push(`    ${JSON.stringify(el)}${j < els.length - 1 ? "," : ""}`));
    lines.push(`  ]${i < states.length - 1 ? "," : ""}`);
  });
  lines.push("}");
  return `${lines.join("\n")}\n`;
}

function load() {
  const file = JSON.parse(readFileSync(BASELINE, "utf8"));
  const out = {};
  for (const [key, els] of Object.entries(file)) {
    if (key.startsWith("_")) continue;
    out[key] = els.map(({ s, ...rest }) => ({ ...rest, style: file._styles[s] }));
  }
  return out;
}

/** Premier écart lisible entre deux instantanés. */
function firstDifference(actual, expected) {
  if (actual.length !== expected.length) return `${actual.length} éléments au lieu de ${expected.length}`;
  for (let i = 0; i < actual.length; i++) {
    const a = actual[i];
    const e = expected[i];
    for (const k of Object.keys({ ...a, ...e })) {
      if (k === "style") {
        for (const p of PROPS) if (a.style[p] !== e.style?.[p]) return `${a.path} <${a.tag}.${a.cls}> : ${p} = « ${a.style[p]} » au lieu de « ${e.style?.[p]} »`;
      } else if (JSON.stringify(a[k]) !== JSON.stringify(e[k])) {
        return `${a.path} <${a.tag}.${a.cls}> : ${k} = ${JSON.stringify(a[k])} au lieu de ${JSON.stringify(e[k])}`;
      }
    }
  }
  return "aucune";
}

for (const [key, spec] of Object.entries(STATES)) {
  test(`sidebar inchangée : ${key}`, async () => {
    const snapshot = await open(spec.run, { height: spec.height, preFail: spec.preFail, width: 260 });
    results[key] = snapshot;
    if (UPDATE) return;
    assert.ok(existsSync(BASELINE), "référence absente : tests/ui/__snapshots__/sidebar-baseline.json");
    const baseline = load();
    assert.ok(baseline[key], `état « ${key} » absent de la référence`);
    assert.deepEqual(snapshot, baseline[key], `la sidebar a changé (${firstDifference(snapshot, baseline[key])})`);
  });
}
