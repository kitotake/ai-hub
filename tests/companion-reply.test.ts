import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { AI_NOT_CONFIGURED, EMPTY_MESSAGE, NO_PROFILE, explainReplyError } from "../src/companion/reply.ts";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");

test("the reply error messages are the constants of the native module", () => {
  const rust = readFileSync(join(root, "src-tauri/src/companion.rs"), "utf8");
  const constant = (name: string) => rust.match(new RegExp(`pub const ${name}: &str = "([^"]*)";`))?.[1];
  assert.equal(AI_NOT_CONFIGURED, constant("AI_NOT_CONFIGURED"));
  assert.equal(NO_PROFILE, constant("NO_PROFILE"));
  assert.equal(EMPTY_MESSAGE, constant("EMPTY_MESSAGE"));
});

test("known reply errors are explained in French, unknown ones keep their text", () => {
  assert.match(explainReplyError(AI_NOT_CONFIGURED), /connexion IA n’est pas configurée/);
  assert.match(explainReplyError(`Error: ${NO_PROFILE}`), /Enregistre d’abord ton compagnon/);
  assert.match(explainReplyError(EMPTY_MESSAGE), /rien entendu/);
  assert.match(explainReplyError("boom"), /Je n’ai pas pu répondre \(boom\)/);
});
