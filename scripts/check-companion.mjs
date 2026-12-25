// Garde-fou du contrat AI Companion : chaque fichier de contract/companion/ doit être valide, décrit, et rejoué
// par les tests de chaque langage concerné. Sans cela, un fichier ajouté « pour plus tard » ne protège rien,
// et un langage peut dériver sans que personne ne s'en aperçoive.
//
// Usage : node scripts/check-companion.mjs
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { pathToFileURL } from "node:url";

export const FIXTURES_DIR = "contract/companion";

/** Où chercher le nom d'un fichier de contrat dans les tests de chaque langage. */
export const CONSUMERS = {
  rust: { label: "Rust", dir: "crates/ai-companion-core/tests", ext: ".rs" },
  kotlin: { label: "Kotlin", dir: "android/app/src/test/java/dev/aihub/android/core/companion", ext: ".kt" },
  typescript: { label: "TypeScript", dir: "tests", ext: "companion-contract.test.ts" },
};

/** Fichiers qu'un langage ne rejoue pas, avec la raison. Une exemption devenue inutile est signalée. */
export const NOT_REPLAYED = {
  kotlin: {
    "memory-state.json": "la mémoire n'est pas encore reprise côté Android",
    "conversation-cases.json": "la conversation n'est pas encore reprise côté Android (Windows d'abord)",
    "openai-wire-cases.json": "le client du fournisseur d'IA n'existe pas encore côté Android (Windows d'abord)",
    "voice-settings.json": "la voix n'est pas encore reprise côté Android : elle arrive avec son écran",
    "voice-selection.json": "la voix n'est pas encore reprise côté Android : elle arrive avec son écran",
    "voice-transitions.json": "la voix n'est pas encore reprise côté Android : elle arrive avec son écran",
    "speakable-cases.json": "la voix n'est pas encore reprise côté Android : elle arrive avec son écran",
  },
  typescript: {
    "text-cases.json": "le nettoyage de texte n'existe que dans le noyau",
    "availability-invalid.json": "la validation est faite par le noyau",
  },
};

/**
 * @param {Map<string, string>} fixtures nom de fichier -> contenu
 * @param {Record<string, string>} sources langage -> texte concaténé de ses fichiers de test
 * @returns {string[]} les erreurs, vide si tout est en ordre
 */
export function checkCompanion(fixtures, sources) {
  const errors = [];
  if (fixtures.size === 0) errors.push(`${FIXTURES_DIR} : aucun fichier de contrat`);

  for (const [name, content] of fixtures) {
    let json;
    try {
      json = JSON.parse(content);
    } catch (e) {
      errors.push(`${name} : JSON invalide (${e instanceof Error ? e.message : e})`);
      continue;
    }
    if (typeof json?.description !== "string" || json.description.trim() === "") {
      errors.push(`${name} : champ « description » absent (il dit à quoi sert le fichier)`);
    }
  }

  for (const [language, { label }] of Object.entries(CONSUMERS)) {
    const text = sources[language] ?? "";
    const exempt = NOT_REPLAYED[language] ?? {};
    for (const name of fixtures.keys()) {
      const used = text.includes(name);
      if (!used && !(name in exempt)) {
        errors.push(`${name} : aucun test ${label} ne le rejoue (ou le déclarer dans NOT_REPLAYED avec la raison)`);
      }
      if (used && name in exempt) {
        errors.push(`${name} : exemption ${label} obsolète, il est désormais rejoué (« ${exempt[name]} »)`);
      }
    }
    for (const name of Object.keys(exempt)) {
      if (!fixtures.has(name)) errors.push(`${name} : exemption ${label} pour un fichier qui n'existe plus`);
    }
  }
  return errors;
}

function readSources() {
  const sources = {};
  for (const [language, { dir, ext }] of Object.entries(CONSUMERS)) {
    let text = "";
    for (const entry of readdirSync(dir)) {
      if (entry.endsWith(ext)) text += readFileSync(join(dir, entry), "utf8") + "\n";
    }
    sources[language] = text;
  }
  return sources;
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const names = readdirSync(FIXTURES_DIR).sort();
  const stray = names.filter((n) => !n.endsWith(".json"));
  const fixtures = new Map(
    names.filter((n) => n.endsWith(".json")).map((n) => [n, readFileSync(join(FIXTURES_DIR, n), "utf8")]),
  );
  const errors = [...stray.map((n) => `${n} : seuls les fichiers .json ont leur place dans ${FIXTURES_DIR}`)];
  errors.push(...checkCompanion(fixtures, readSources()));
  if (errors.length) {
    for (const e of errors) console.error("✗ " + e);
    process.exit(1);
  }
  console.log(`✓ ${fixtures.size} fichiers de contrat, chacun rejoué par les langages concernés`);
}
