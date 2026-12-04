import { test } from "node:test";
import assert from "node:assert/strict";
import {
  DEFAULT_PROVIDER,
  PROVIDERS,
  isProviderId,
  nextProviderName,
  providerName,
  providersByTier,
} from "../src/providers.ts";

test("registry: ids uniques, défaut en premier, accueils https", () => {
  const ids = PROVIDERS.map((p) => p.id);
  assert.equal(new Set(ids).size, ids.length);
  assert.equal(PROVIDERS[0].id, DEFAULT_PROVIDER);
  for (const p of PROVIDERS) {
    assert.match(p.id, /^[a-z0-9]+$/);
    assert.equal(new URL(p.home).protocol, "https:");
  }
});

test("isProviderId / providerName", () => {
  assert.equal(isProviderId("chatgpt"), true);
  assert.equal(isProviderId("ChatGPT"), false);
  assert.equal(isProviderId(""), false);
  assert.equal(providerName("gemini"), "Gemini");
  assert.equal(providerName("inconnu"), "Claude");
});

test("nextProviderName comble les trous et ignore la casse", () => {
  assert.equal(nextProviderName("chatgpt", []), "ChatGPT 1");
  assert.equal(nextProviderName("chatgpt", ["ChatGPT 1", "ChatGPT 3"]), "ChatGPT 2");
  assert.equal(nextProviderName("chatgpt", ["chatgpt 1", "  CHATGPT 2 "]), "ChatGPT 3");
  // les noms d'une autre IA ne comptent pas
  assert.equal(nextProviderName("grok", ["Claude 1", "ChatGPT 1"]), "Grok 1");
});

test("providersByTier: paliers croissants, aucun fournisseur perdu", () => {
  const groups = providersByTier();
  const tiers = groups.map((g) => g.tier);
  assert.deepEqual(tiers, [...tiers].sort((a, b) => a - b));
  assert.equal(groups.flatMap((g) => g.items).length, PROVIDERS.length);
  assert.equal(groups[0].items[0].id, "claude");
});
