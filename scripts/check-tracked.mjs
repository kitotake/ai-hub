// Garde-fou : aucun artefact de build, aucune dépendance installée et aucun gros binaire dans l'index git.
// Un `.gitignore` qui contient `target/` ne retire pas un fichier déjà suivi : `crates/ai-hub-logic/target/`
// (123 Mo de .rlib, .pdb et .exe) a été committé avant, et gonfle encore chaque clone.
//
// Usage : node scripts/check-tracked.mjs
import { execFileSync } from "node:child_process";
import { statSync } from "node:fs";
import { pathToFileURL } from "node:url";

/** Dossiers produits par un outil : un segment de chemin à ce nom, où qu'il soit, est un artefact. */
export const GENERATED_DIRS = new Set(["target", "node_modules", "dist"]);
/** Binaires de compilation, même hors d'un dossier généré. */
export const BINARY_EXT = /\.(rlib|rmeta|pdb|exe|dll|obj|lib|exp|ilk)$/i;
/** Taille au-delà de laquelle un fichier suivi est suspect. */
export const MAX_BYTES = 5 * 1024 * 1024;

/**
 * @param {string[]} paths chemins suivis (séparateur `/`)
 * @param {(path: string) => number} sizeOf taille d'un fichier (0 si inconnue)
 * @returns {string[]} les erreurs, vide si tout est en ordre
 */
export function checkTracked(paths, sizeOf = () => 0) {
  const errors = [];
  const inGenerated = new Map(); // dossier généré -> nombre de fichiers suivis
  const loose = []; // binaires ou gros fichiers hors d'un dossier généré
  for (const path of paths) {
    const parts = path.split("/");
    const at = parts.findIndex((part, i) => i < parts.length - 1 && GENERATED_DIRS.has(part));
    if (at >= 0) {
      const dir = parts.slice(0, at + 1).join("/");
      inGenerated.set(dir, (inGenerated.get(dir) ?? 0) + 1);
    } else if (BINARY_EXT.test(path)) {
      loose.push(`${path} : binaire de compilation`);
    } else if (sizeOf(path) > MAX_BYTES) {
      loose.push(`${path} : ${(sizeOf(path) / 1024 / 1024).toFixed(1)} Mo (limite ${MAX_BYTES / 1024 / 1024} Mo)`);
    }
  }
  for (const [dir, count] of [...inGenerated].sort()) {
    errors.push(
      `${dir} : ${count} fichier(s) généré(s) suivis par git. Les sortir de l'index sans toucher au disque : ` +
        `git rm -r --cached ${dir}`,
    );
  }
  errors.push(...loose);
  return errors;
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  let paths;
  try {
    paths = execFileSync("git", ["ls-files", "-z"], { encoding: "utf8", maxBuffer: 64 * 1024 * 1024 })
      .split("\0")
      .filter(Boolean);
  } catch (e) {
    console.error(`✗ git ls-files a échoué : ${e instanceof Error ? e.message : e}`);
    process.exit(1);
  }
  const sizeOf = (p) => {
    try {
      return statSync(p).size;
    } catch {
      return 0; // suivi mais absent du disque : rien à mesurer
    }
  };
  const errors = checkTracked(paths, sizeOf);
  if (errors.length) {
    for (const e of errors) console.error("✗ " + e);
    process.exit(1);
  }
  console.log(`✓ ${paths.length} fichiers suivis, aucun artefact de build`);
}
