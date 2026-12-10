import { test } from "node:test";
import assert from "node:assert/strict";
import { checkTracked } from "../scripts/check-tracked.mjs";

test("des sources et des verrous seuls : rien à signaler", () => {
  const paths = [
    "src/main.tsx",
    "src-tauri/src/main.rs",
    "src-tauri/Cargo.lock",
    "crates/ai-hub-logic/src/lib.rs",
    "package-lock.json",
    "src-tauri/icons/icon.ico",
    "docs/target.md",
    "src/dist.ts",
  ];
  assert.deepEqual(checkTracked(paths), []);
});

test("un dossier target suivi est signalé une fois, avec la commande qui le sort de l'index", () => {
  const paths = [
    "crates/ai-hub-logic/src/lib.rs",
    "crates/ai-hub-logic/target/debug/deps/a.rlib",
    "crates/ai-hub-logic/target/debug/deps/a.pdb",
    "crates/ai-hub-logic/target/CACHEDIR.TAG",
  ];
  const errors = checkTracked(paths);
  assert.equal(errors.length, 1);
  assert.match(errors[0], /crates\/ai-hub-logic\/target : 3 fichier/);
  assert.match(errors[0], /git rm -r --cached crates\/ai-hub-logic\/target/);
});

test("node_modules et dist suivis sont signalés, chacun à son niveau", () => {
  const errors = checkTracked(["node_modules/react/index.js", "dist/index.html", "src-tauri/target/release/ai-hub.exe"]);
  assert.equal(errors.length, 3);
  assert.ok(errors.some((e) => e.startsWith("dist :")));
  assert.ok(errors.some((e) => e.startsWith("node_modules :")));
  assert.ok(errors.some((e) => e.startsWith("src-tauri/target :")));
});

test("un binaire de compilation hors d'un dossier généré est signalé", () => {
  const errors = checkTracked(["tools/helper.exe", "tools/x.PDB", "tools/readme.md"]);
  assert.equal(errors.length, 2);
  assert.match(errors[0], /tools\/helper\.exe : binaire/);
});

test("un fichier trop gros est signalé, pas un fichier de taille normale", () => {
  const sizes = { "assets/video.bin": 9 * 1024 * 1024, "assets/logo.png": 40 * 1024 };
  const errors = checkTracked(Object.keys(sizes), (p) => sizes[p]);
  assert.equal(errors.length, 1);
  assert.match(errors[0], /assets\/video\.bin : 9\.0 Mo/);
});
