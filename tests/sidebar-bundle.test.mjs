import { test } from "node:test";
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, readdirSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

// The real production build (vite + rollup), not the test harness: the sidebar page must contain no Companion
// code and no Companion style, and only the Companion page must. This is what "the sidebar is unchanged" means
// for what the sidebar webview downloads.
const out = mkdtempSync(join(tmpdir(), "aihub-dist-"));

/** Local files (scripts, styles, preloaded chunks) that an HTML page references, then the static imports of those scripts. */
function assetsOf(page) {
  const html = readFileSync(join(out, page), "utf8");
  const files = new Set();
  const queue = [...html.matchAll(/(?:src|href)="\.?\/?(assets\/[^"]+)"/g)].map((m) => m[1]);
  while (queue.length) {
    const file = queue.pop();
    if (files.has(file) || !existsSync(join(out, file))) continue;
    files.add(file);
    if (file.endsWith(".js")) {
      const code = readFileSync(join(out, file), "utf8");
      for (const m of code.matchAll(/(?:from|import)\s*["']\.\/([^"']+\.(?:js|css))["']/g)) queue.push(`assets/${m[1]}`);
      for (const m of code.matchAll(/["']assets\/([^"']+\.css)["']/g)) queue.push(`assets/${m[1]}`);
    }
  }
  return [...files];
}

const text = (files) => files.map((f) => readFileSync(join(out, f), "utf8")).join("\n");

test("the production build has two pages; the sidebar page carries nothing of Companion", () => {
  execFileSync("npx", ["vite", "build", "--outDir", out, "--emptyOutDir"], { stdio: "pipe", shell: process.platform === "win32" });
  try {
    assert.ok(existsSync(join(out, "index.html")) && existsSync(join(out, "companion.html")), "deux pages : index.html et companion.html");
    const sidebar = assetsOf("index.html");
    const companion = assetsOf("companion.html");
    assert.ok(sidebar.length >= 2 && companion.length >= 2, `${sidebar.length} / ${companion.length} fichiers`);
    const sidebarText = text(sidebar);
    for (const forbidden of ["send_companion_message", "AI Companion", "list_companions", "Faites la connaissance", ".cp-shell", ".cp-rail"]) {
      assert.ok(!sidebarText.includes(forbidden), `la sidebar contient « ${forbidden} »`);
    }
    assert.ok(sidebarText.includes("open_companion_window"), "la sidebar ne connaît que l'ouverture de la fenêtre Companion");
    const companionText = text(companion);
    for (const wanted of ["send_companion_message", ".cp-shell", "Faites la connaissance"]) {
      assert.ok(companionText.includes(wanted), `la page Companion devrait contenir « ${wanted} »`);
    }
    assert.ok(readdirSync(join(out, "assets")).length > 3);
  } finally {
    rmSync(out, { recursive: true, force: true });
  }
});
