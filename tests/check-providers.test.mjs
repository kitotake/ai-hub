import { test } from "node:test";
import assert from "node:assert/strict";
import { checkProviders } from "../scripts/check-providers.mjs";

const rs = `
Provider {
    id: "claude",
    name: "Claude",
    home: "https://claude.ai/new",
    hosts: &[],
},
Provider {
    id: "grok",
    name: "Grok",
    home: "https://grok.com/",
    hosts: &[],
},`;
const ts = `[
  { id: "claude", name: "Claude", home: "https://claude.ai/new", tier: 0 },
  { id: "grok", name: "Grok", home: "https://grok.com/", tier: 2 },
]`;

test("registres identiques -> aucune erreur", () => {
  assert.deepEqual(checkProviders(rs, ts), []);
});

test("home différente et fournisseur manquant sont détectés", () => {
  const drift = ts.replace("https://grok.com/", "https://x.com/i/grok");
  assert.equal(checkProviders(rs, drift).length, 1);
  const missing = ts.replace(/\n  \{ id: "grok".*\n/, "\n");
  assert.ok(checkProviders(rs, missing).length >= 1);
});

test("texte sans fournisseur -> erreur explicite", () => {
  assert.equal(checkProviders("", ts).length, 1);
});
