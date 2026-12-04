// Vérifie que le registre Rust (providers.rs) et son miroir TypeScript (providers.ts) sont
// identiques : mêmes id / name / home, dans le même ordre.
// Usage : node scripts/check-providers.mjs [providers.rs] [providers.ts]
import { readFileSync } from "node:fs";
import { pathToFileURL } from "node:url";

const ENTRY = /id:\s*"([^"]+)",\s*name:\s*"([^"]+)",\s*home:\s*"([^"]+)"/g;

function entries(text) {
  return [...text.matchAll(ENTRY)].map((m) => ({ id: m[1], name: m[2], home: m[3] }));
}

export function checkProviders(rustText, tsText) {
  const errors = [];
  const rust = entries(rustText);
  const ts = entries(tsText);
  if (rust.length === 0) errors.push("providers.rs : aucun fournisseur trouvé");
  if (ts.length === 0) errors.push("providers.ts : aucun fournisseur trouvé");
  if (errors.length) return errors;
  if (rust.length !== ts.length)
    errors.push(`nombre de fournisseurs : Rust ${rust.length}, TS ${ts.length}`);
  const n = Math.min(rust.length, ts.length);
  for (let i = 0; i < n; i += 1) {
    for (const key of ["id", "name", "home"]) {
      if (rust[i][key] !== ts[i][key])
        errors.push(`#${i} ${key} : Rust "${rust[i][key]}" ≠ TS "${ts[i][key]}"`);
    }
  }
  return errors;
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const rsPath = process.argv[2] ?? "crates/ai-hub-logic/src/providers.rs";
  const tsPath = process.argv[3] ?? "src/providers.ts";
  const errors = checkProviders(readFileSync(rsPath, "utf8"), readFileSync(tsPath, "utf8"));
  if (errors.length) {
    for (const e of errors) console.error("✗ " + e);
    process.exit(1);
  }
  console.log("✓ registre des fournisseurs identique en Rust et en TypeScript");
}
