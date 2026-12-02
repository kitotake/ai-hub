// Bundles the real React app (src/main.tsx) against the mock backend into tests/ui/.out/.
// Styles are compiled with the real `sass` package; set SCSS_FALLBACK=<module> to use another compiler.
import { mkdirSync, writeFileSync, readFileSync } from "node:fs";
import { delimiter, dirname, join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { createRequire } from "node:module";

const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, "../..");
const out = join(here, ".out");
const require = createRequire(import.meta.url);
const esbuild = require("esbuild");

async function compileScss(file) {
  try {
    const sass = require("sass");
    return sass.compile(file).css;
  } catch (err) {
    if (process.env.SCSS_FALLBACK) return (await import(pathToFileURL(process.env.SCSS_FALLBACK).href)).compile(file);
    throw new Error(`Cannot compile SCSS (install devDependencies, or set SCSS_FALLBACK): ${err.message}`);
  }
}

const scssPlugin = {
  name: "scss",
  setup(b) {
    b.onLoad({ filter: /\.scss$/ }, async (args) => ({ contents: await compileScss(args.path), loader: "css" }));
  },
};

export async function buildUi() {
  mkdirSync(out, { recursive: true });
  const mock = join(here, "mock-tauri.ts");
  await esbuild.build({
    entryPoints: [join(root, "src/main.tsx")],
    bundle: true,
    outdir: out,
    entryNames: "app",
    jsx: "automatic",
    define: { "process.env.NODE_ENV": '"development"' },
    alias: { "@tauri-apps/api/core": mock, "@tauri-apps/api/event": mock },
    // The JS API (unlike the CLI) ignores NODE_PATH unless it is passed explicitly.
    nodePaths: (process.env.NODE_PATH ?? "").split(delimiter).filter(Boolean),
    plugins: [scssPlugin],
    logLevel: "warning",
  });
  writeFileSync(
    join(out, "index.html"),
    '<!doctype html><html lang="en"><head><meta charset="UTF-8"><link rel="stylesheet" href="app.css"></head><body><div id="root"></div><script src="app.js"></script></body></html>',
  );
  return { out, css: readFileSync(join(out, "app.css"), "utf8") };
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const { out: dir } = await buildUi();
  console.log("UI bundle written to", dir);
}
