import assert from "node:assert/strict";
import { test } from "node:test";
import { explainReplyError } from "../src/companion/reply.ts";

test("voice reply backend codes are explained in French", () => {
  assert.match(explainReplyError("no_provider"), /Aucune IA n'est connectée/);
  assert.match(explainReplyError("empty_message"), /rien entendu/);
  assert.match(explainReplyError("provider:network"), /Impossible de joindre le fournisseur/);
  assert.match(explainReplyError("boom"), /code : boom/);
});
