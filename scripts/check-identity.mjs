// Garde-fou : l'identifiant Tauri (`identifier`) détermine le dossier des données utilisateur
// (état + profils WebView2 = sessions connectées). Le modifier fait perdre les connexions.
//
// Usage : node scripts/check-identity.mjs [tauri.conf.json] [identity.json]
//         node scripts/check-identity.mjs --init [--legacy ancien.id]
import { readFileSync, writeFileSync, existsSync } from "node:fs";
import { pathToFileURL } from "node:url";

export function checkIdentity(conf, pin) {
  const errors = [];
  const current = conf?.identifier;
  if (typeof current !== "string" || current === "") {
    return ["tauri.conf.json : `identifier` manquant"];
  }
  if (!pin || typeof pin.identifier !== "string") {
    return ["identity.json : `identifier` manquant (lancer --init)"];
  }
  const legacy = Array.isArray(pin.legacy_identifiers) ? pin.legacy_identifiers : [];
  if (legacy.includes(pin.identifier)) {
    errors.push(`identity.json : "${pin.identifier}" ne peut pas être à la fois courant et legacy`);
  }
  if (current !== pin.identifier) {
    errors.push(
      `identifier "${current}" ≠ épinglé "${pin.identifier}" : les sessions et comptes de l'ancien ` +
        `dossier ne seront PAS retrouvés. Pour assumer le changement : ajouter "${pin.identifier}" à ` +
        `legacy_identifiers (et dans la migration du démarrage), puis mettre identifier à "${current}".`,
    );
  }
  return errors;
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const args = process.argv.slice(2);
  const confPath = args.find((a) => a.endsWith("tauri.conf.json")) ?? "src-tauri/tauri.conf.json";
  const pinPath = args.find((a) => a.endsWith("identity.json")) ?? "scripts/identity.json";
  const conf = JSON.parse(readFileSync(confPath, "utf8"));

  if (args.includes("--init")) {
    const i = args.indexOf("--legacy");
    const legacy = i >= 0 && args[i + 1] ? [args[i + 1]] : [];
    writeFileSync(pinPath, JSON.stringify({ identifier: conf.identifier, legacy_identifiers: legacy }, null, 2) + "\n");
    console.log(`✓ ${pinPath} écrit : identifier "${conf.identifier}", legacy ${JSON.stringify(legacy)}`);
  } else {
    if (!existsSync(pinPath)) {
      console.error(`✗ ${pinPath} absent — lancer : node scripts/check-identity.mjs --init`);
      process.exit(1);
    }
    const errors = checkIdentity(conf, JSON.parse(readFileSync(pinPath, "utf8")));
    if (errors.length) {
      for (const e of errors) console.error("✗ " + e);
      process.exit(1);
    }
    console.log(`✓ identifier "${conf.identifier}" conforme à l'épinglage`);
  }
}
