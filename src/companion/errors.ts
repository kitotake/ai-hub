import type { FailureKind } from "./conversation";

/**
 * Backend errors arrive as short codes (`not_found`, `busy`, `invalid: profile:requires_adult`…), never as paths or
 * message contents. This file is the only place that turns them into text: plain words, what happened and what to do.
 */
const CODES: Record<string, string> = {
  not_found: "Introuvable : il a peut-être été supprimé.",
  invalid_id: "Identifiant invalide.",
  busy: "Une réponse est déjà en cours pour ce compagnon. Attendez-la ou annulez-la.",
  no_profile: "Ce compagnon n'a pas encore de profil : ouvrez l'onglet Profil.",
  no_provider: "Aucune IA n'est connectée à ce compagnon : ouvrez l'onglet Fournisseur IA.",
  no_consent: "Vous n'avez pas encore autorisé l'envoi vers ce fournisseur.",
  gone: "Ce compagnon a été supprimé pendant l'envoi.",
  secret_store: "Le coffre de clés de Windows n'a pas répondu.",
  empty_message: "Écrivez un message avant d'envoyer.",
  message_too_long: "Ce message est trop long (4 000 caractères au plus).",
  conversation_full: "Cette conversation est pleine : ouvrez-en une nouvelle.",
  not_retryable: "Ce message ne peut plus être renvoyé.",
  confirmation_mismatch: "La confirmation ne correspond pas : rien n'a été supprimé.",
  invalid_config: "L'adresse ou le modèle du fournisseur est invalide : vérifiez l'onglet Fournisseur IA.",
  // fournisseur : réglages
  invalid_url: "L'adresse du fournisseur est invalide.",
  insecure_url: "Le HTTP en clair n'est accepté que vers cet ordinateur (localhost) : utilisez une adresse https://.",
  url_has_credentials: "Ne mettez ni identifiant ni mot de passe dans l'adresse : la clé se saisit à part.",
  invalid_label: "Donnez un nom au fournisseur (40 caractères au plus).",
  invalid_model: "Indiquez le nom du modèle, sans espace (par exemple llama3.2).",
  key: "La clé est vide, trop longue ou contient des caractères de contrôle.",
  // profil
  "profile:invalid_name": "Le nom doit faire entre 1 et 40 caractères.",
  "profile:backstory_too_long": "L'histoire est limitée à 300 caractères.",
  "profile:too_many_traits": "Quatre traits de caractère au plus.",
  "profile:duplicate_trait": "Un trait est en double.",
  "profile:too_many_nicknames": "Cinq surnoms au plus.",
  "profile:invalid_nickname": "Un surnom est vide ou trop long (30 caractères).",
  "profile:too_many_interests": "Dix centres d'intérêt au plus.",
  "profile:invalid_interest": "Un centre d'intérêt est vide ou trop long (40 caractères).",
  "profile:requires_adult": "Cette personnalité est réservée aux adultes, et l'âge n'est pas vérifié : elle reste fermée.",
  "profile:affection_too_high": "Ce niveau d'attachement est réservé aux adultes : choisissez un niveau plus bas.",
  "voice:invalid_voice_id": "Cette voix n'est pas disponible : choisissez une voix de la liste.",
  "voice:rate_out_of_range": "La vitesse de parole doit rester entre 50 et 200 %.",
  "voice:pitch_out_of_range": "La hauteur doit rester entre 50 et 150 %.",
  "voice:volume_out_of_range": "Le volume doit rester entre 10 et 100 %.",
  // mémoire
  "memory: disabled": "La mémoire est désactivée : activez-la pour ajouter un souvenir.",
  "memory: kind_not_allowed": "Cette catégorie de souvenirs n'est pas autorisée.",
  "memory: invalid_text": "Le souvenir doit faire entre 1 et 300 caractères.",
  "memory: full": "La mémoire est pleine (200 souvenirs) : supprimez-en avant d'en ajouter.",
  "memory: not_found": "Ce souvenir n'existe plus.",
  // limites
  "limit: companions": "Dix compagnons au plus : supprimez-en un avant d'en créer un autre.",
  "limit: providers": "Cinq fournisseurs au plus.",
  "limit: conversations": "Cent conversations au plus pour ce compagnon.",
};

export function codeOf(error: unknown): string {
  if (typeof error === "string") return error;
  if (error instanceof Error) return error.message;
  return String(error);
}

/** Text for a command that was refused. Unknown codes are shown as such, so nothing is hidden. */
export function explain(error: unknown): string {
  const code = codeOf(error).trim();
  if (CODES[code]) return CODES[code];
  const stripped = code.replace(/^invalid:\s*/, "");
  if (CODES[stripped]) return CODES[stripped];
  if (stripped.startsWith("secret_store")) return CODES.secret_store;
  if (stripped.startsWith("io")) return "Le disque n'a pas répondu : réessayez.";
  return `Une erreur est survenue (code : ${code}).`;
}

/** Why a provider call failed, in words. `detail` is the provider's own message, already cleaned and without any key. */
export function explainFailure(kind: FailureKind | null, retryAfter?: number | null, detail?: string | null): string {
  let text: string;
  switch (kind) {
    case "auth":
      text = "Le fournisseur a refusé l'accès : vérifiez la clé d'API (onglet Fournisseur IA).";
      break;
    case "rate_limited":
      text = retryAfter ? `Trop de requêtes : le fournisseur demande d'attendre ${retryAfter} s.` : "Trop de requêtes : réessayez dans un instant.";
      break;
    case "network":
      text = "Impossible de joindre le fournisseur : vérifiez la connexion, ou que Ollama est démarré.";
      break;
    case "timeout":
      text = "Le fournisseur n'a pas répondu à temps.";
      break;
    case "server":
      text = "Le fournisseur signale une erreur de son côté : réessayez plus tard.";
      break;
    case "bad_response":
      text = "Le fournisseur a renvoyé une réponse inattendue.";
      break;
    case "invalid_config":
      text = "L'adresse ou le modèle du fournisseur est invalide : vérifiez l'onglet Fournisseur IA.";
      break;
    default:
      text = "L'envoi a échoué.";
  }
  return detail ? `${text} Message du fournisseur : « ${detail} »` : text;
}

const WARNINGS: Record<string, string> = {
  secret_delete_failed: "Une clé d'API n'a pas pu être effacée du coffre de Windows. Elle sera retentée au prochain démarrage.",
  trash_move_failed: "Une suppression n'est pas terminée (un fichier est probablement verrouillé). Elle sera finie au prochain démarrage.",
  purge_failed: "Une suppression n'est pas terminée (un fichier est probablement verrouillé). Elle sera finie au prochain démarrage.",
  meta_unreadable: "L'index des compagnons était illisible : les données ont été supprimées, mais des clés ont pu rester dans le coffre de Windows.",
};

export function explainWarning(code: string): string {
  return WARNINGS[code] ?? `Avertissement (${code}).`;
}
