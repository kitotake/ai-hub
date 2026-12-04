// Miroir TypeScript du registre Rust `crates/ai-hub-logic/src/providers.rs`.
// Garder id / name / home identiques et dans le même ordre : `npm run check:providers` le vérifie.
// `tier` ne sert qu'à l'interface (0 = défaut, 1 = recommandé, 2 = utile, 3 = en plus).

export const PROVIDERS = [
  { id: "claude", name: "Claude", home: "https://claude.ai/", tier: 0 },
  { id: "chatgpt", name: "ChatGPT", home: "https://chatgpt.com/", tier: 1 },
  { id: "gemini", name: "Gemini", home: "https://gemini.google.com/app", tier: 1 },
  { id: "perplexity", name: "Perplexity", home: "https://www.perplexity.ai/", tier: 1 },
  { id: "copilot", name: "Copilot", home: "https://copilot.microsoft.com/", tier: 1 },
  { id: "grok", name: "Grok", home: "https://grok.com/", tier: 2 },
  { id: "deepseek", name: "DeepSeek", home: "https://chat.deepseek.com/", tier: 2 },
  { id: "mistral", name: "Le Chat", home: "https://chat.mistral.ai/chat", tier: 2 },
  { id: "metaai", name: "Meta AI", home: "https://www.meta.ai/", tier: 3 },
  { id: "poe", name: "Poe", home: "https://poe.com/", tier: 3 },
  { id: "huggingchat", name: "HuggingChat", home: "https://huggingface.co/chat", tier: 3 },
] as const;

export type ProviderInfo = (typeof PROVIDERS)[number];
export type ProviderId = ProviderInfo["id"];

export const DEFAULT_PROVIDER: ProviderId = "claude";

export function isProviderId(value: string): value is ProviderId {
  return PROVIDERS.some((p) => p.id === value);
}

/** Nom d'affichage ; un id inconnu (ancien état, id corrompu) retombe sur Claude, comme le Rust. */
export function providerName(id: string): string {
  const found = PROVIDERS.find((p) => p.id === id);
  return (found ?? PROVIDERS[0]).name;
}

/** « ChatGPT 1 », « ChatGPT 2 »… en comblant les trous laissés par les suppressions. */
export function nextProviderName(id: string, existingNames: readonly string[]): string {
  const base = providerName(id);
  const taken = new Set(existingNames.map((n) => n.trim().toLowerCase()));
  for (let n = 1; ; n += 1) {
    const candidate = `${base} ${n}`;
    if (!taken.has(candidate.toLowerCase())) return candidate;
  }
}

/** Regroupe par palier, dans l'ordre du registre, pour le sélecteur. */
export function providersByTier(): { tier: number; items: ProviderInfo[] }[] {
  const groups = new Map<number, ProviderInfo[]>();
  for (const p of PROVIDERS) {
    const list = groups.get(p.tier) ?? [];
    list.push(p);
    groups.set(p.tier, list);
  }
  return [...groups.entries()].sort((a, b) => a[0] - b[0]).map(([tier, items]) => ({ tier, items }));
}
