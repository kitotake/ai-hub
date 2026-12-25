import { explain, explainFailure } from "./errors";
import { FAILURE_KINDS, type FailureKind } from "./conversation";

const failures = new Set<string>(FAILURE_KINDS);

/** Turns the short backend code into a useful French message in the voice panel. */
export function explainReplyError(error: unknown): string {
  const text = String(error).trim();
  if (text.startsWith("provider:")) {
    const kind = text.slice("provider:".length) as FailureKind;
    return failures.has(kind) ? explainFailure(kind) : `Je n’ai pas pu répondre (${text}).`;
  }
  if (text === "empty_message") return "Je n’ai rien entendu.";
  if (text === "cancelled") return "La réponse a été annulée.";
  return explain(text);
}
