import type { AffectionLevel, MemoryKind, Relationship, ReplyLength, SpeakingStyle, Trait } from "./contract";

export const PERSONALITIES: Array<{ id: Relationship; label: string; blurb: string }> = [
  { id: "friend", label: "Amicale", blurb: "Chaleureuse et complice, comme une bonne amie." },
  { id: "confidant", label: "Confidente", blurb: "Discrète et à l'écoute, pour parler de ce qui compte." },
  { id: "neutral", label: "Neutre", blurb: "Claire et factuelle, sans familiarité." },
  { id: "affectionate", label: "Affectueuse", blurb: "Tendre et attentionnée." },
];

export const RELATIONSHIP_LABEL: Record<Relationship, string> = {
  friend: "Amicale",
  confidant: "Confidente",
  affectionate: "Affectueuse",
  romantic: "Romantique",
  neutral: "Neutre",
};

export const TRAIT_LABEL: Record<Trait, string> = {
  cheerful: "Enjouée",
  calm: "Calme",
  playful: "Joueuse",
  thoughtful: "Réfléchie",
  curious: "Curieuse",
  encouraging: "Encourageante",
  gentle: "Douce",
  witty: "Pleine d'esprit",
  serious: "Sérieuse",
};

export const AFFECTION_LABEL: Record<AffectionLevel, string> = { low: "Discret", medium: "Attentionné", high: "Très attaché" };
export const STYLE_LABEL: Record<SpeakingStyle, string> = { casual: "Décontracté", warm: "Chaleureux", formal: "Soutenu" };
export const LENGTH_LABEL: Record<ReplyLength, string> = { short: "Courtes", medium: "Moyennes", long: "Détaillées" };

export const MEMORY_KIND_LABEL: Record<MemoryKind, string> = {
  name: "Prénom et surnoms",
  preference: "Préférences",
  interest: "Centres d'intérêt",
  habit: "Habitudes",
  topic: "Sujets récurrents",
  goal: "Objectifs",
  relational_preference: "Façon de se parler",
};

/** Stable colour per companion, from its identifier. */
export function hueFor(id: string): number {
  let h = 0;
  for (const ch of id) h = (h * 31 + ch.charCodeAt(0)) % 360;
  return h;
}

export function initialOf(name: string | null): string {
  const first = [...(name ?? "").trim()][0];
  return first ? first.toLocaleUpperCase("fr-FR") : "·";
}

export function displayName(name: string | null): string {
  return name && name.trim() ? name : "Compagnon sans nom";
}

/** « il y a 5 min », « hier », sinon la date. */
export function formatWhen(unixSeconds: number, nowMs: number = Date.now()): string {
  const diff = Math.max(0, Math.floor(nowMs / 1000) - unixSeconds);
  if (diff < 45) return "à l'instant";
  if (diff < 3600) return `il y a ${Math.round(diff / 60)} min`;
  if (diff < 86400) return `il y a ${Math.round(diff / 3600)} h`;
  if (diff < 172800) return "hier";
  return new Date(unixSeconds * 1000).toLocaleDateString("fr-FR", { day: "numeric", month: "short" });
}

export function clock(unixSeconds: number): string {
  return new Date(unixSeconds * 1000).toLocaleTimeString("fr-FR", { hour: "2-digit", minute: "2-digit" });
}

/** Hôte d'une adresse (`api.openai.com`, `localhost:11434`) : c'est lui que couvre le consentement. */
export function hostOf(url: string): string {
  try {
    return new URL(url).host;
  } catch {
    return url;
  }
}
