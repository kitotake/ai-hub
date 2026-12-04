import assert from "node:assert/strict";
import { test } from "node:test";
import type { PageState } from "../src/api";
import { describe, formatMs, initial, nextName, SLOW_AFTER_MS, toMessage } from "../src/lib/format.ts";

const page = (state: PageState["state"]): PageState => ({ id: "a", state, host: "claude.ai", load_ms: null });
const acc = (name: string) => ({ id: name, name, hue: 0, used: false, provider: "claude" as const });

test("an instance without page state is 'not loaded'", () => {
  assert.equal(describe(undefined, undefined, 0).state, "idle");
});

test("loading becomes slow only after the threshold", () => {
  assert.equal(describe(page("loading"), 1000, 1000 + SLOW_AFTER_MS).state, "loading");
  assert.equal(describe(page("loading"), 1000, 1001 + SLOW_AFTER_MS).state, "slow");
  assert.equal(describe(page("loading"), undefined, 99_999_999).state, "loading");
});

test("a finished page is never reported slow", () => {
  assert.equal(describe(page("ready"), 0, 10 * SLOW_AFTER_MS).state, "ready");
  assert.equal(describe({ ...page("ready"), host: "chatgpt.com" }, 0, 10 * SLOW_AFTER_MS).label, "chatgpt.com loaded");
});

test("error and login map to bad / warn tones", () => {
  assert.equal(describe(page("error"), undefined, 0).tone, "bad");
  assert.equal(describe(page("login"), undefined, 0).tone, "warn");
});

test("nextName fills gaps left by deletions", () => {
  assert.equal(nextName([]), "Claude 1");
  assert.equal(nextName([acc("Claude 1"), acc("Claude 2")]), "Claude 3");
  assert.equal(nextName([acc("Claude 2"), acc("Claude 3")]), "Claude 1");
  assert.equal(nextName([acc("Work"), acc("Claude 1")]), "Claude 2");
});

test("initial handles blanks and astral characters", () => {
  assert.equal(initial("work"), "W");
  assert.equal(initial("Claude 3"), "3");
  assert.equal(initial("Claude 12"), "12");
  assert.equal(initial("Team 2024"), "T"); // only 1-2 trailing digits count as a slot number
  assert.equal(initial("   "), "?");
  assert.equal(initial("𝔸lice"), "𝔸");
});

test("formatMs", () => {
  assert.equal(formatMs(null), "n/a");
  assert.equal(formatMs(42), "42 ms");
  assert.equal(formatMs(1840), "1.8 s");
});

test("toMessage normalises unknown errors", () => {
  assert.equal(toMessage("boom"), "boom");
  assert.equal(toMessage(new Error("bad")), "bad");
  assert.equal(toMessage({ code: 1 }), '{"code":1}');
});
