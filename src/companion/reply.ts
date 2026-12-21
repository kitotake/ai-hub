// What the user is told when the companion cannot answer. The messages of the backend are in English and stable:
// they are the constants of `src-tauri/src/companion.rs`, and a test (`tests/companion-reply.test.ts`) keeps both
// sides identical.
export const AI_NOT_CONFIGURED = "AI access is not configured yet.";
export const NO_PROFILE = "No companion profile yet.";
export const EMPTY_MESSAGE = "Empty message.";

/** A sentence for the user from the error of `companion_reply`. */
export function explainReplyError(error: unknown): string {
  const text = String(error);
  if (text.includes(AI_NOT_CONFIGURED)) {
    return "La connexion IA n’est pas configurée : je ne peux pas répondre pour l’instant.";
  }
  if (text.includes(NO_PROFILE)) return "Enregistre d’abord ton compagnon dans « Personnaliser ».";
  if (text.includes(EMPTY_MESSAGE)) return "Je n’ai rien entendu.";
  return `Je n’ai pas pu répondre (${text}).`;
}
