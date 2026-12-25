import { test } from "node:test";
import assert from "node:assert/strict";
import { checkCompanion, NOT_REPLAYED } from "../scripts/check-companion.mjs";

const doc = JSON.stringify({ description: "un fichier de contrat" });
// Doit contenir tous les fichiers cités dans NOT_REPLAYED, sinon leurs exemptions sont signalées.
const names = [
  "vocabulary.json",
  "text-cases.json",
  "availability-invalid.json",
  "memory-state.json",
  "profiles.json",
  "conversation-cases.json",
  "openai-wire-cases.json",
  "voice-settings.json",
  "voice-selection.json",
  "voice-transitions.json",
  "speakable-cases.json",
];
const fixtures = (list = names) => new Map(list.map((n) => [n, doc]));

/** Des sources où chaque langage cite exactement ce qu'il doit rejouer. */
function sources() {
  const exemptFor = (lang) => Object.keys(NOT_REPLAYED[lang] ?? {});
  const cite = (lang) => names.filter((n) => !exemptFor(lang).includes(n)).join(" ");
  return { rust: cite("rust"), kotlin: cite("kotlin"), typescript: cite("typescript") };
}

test("tout est rejoué, rien à signaler", () => {
  assert.deepEqual(checkCompanion(fixtures(), sources()), []);
});

test("un fichier que le Kotlin ne cite pas est signalé, avec le moyen de l'exempter", () => {
  const s = sources();
  s.kotlin = s.kotlin.replace("profiles.json", "");
  const errors = checkCompanion(fixtures(), s);
  assert.equal(errors.length, 1);
  assert.match(errors[0], /profiles\.json : aucun test Kotlin/);
  assert.match(errors[0], /NOT_REPLAYED/);
});

test("un fichier que le Rust ne cite pas est signalé (le Rust ne peut rien omettre)", () => {
  const s = sources();
  s.rust = s.rust.replace("vocabulary.json", "");
  const errors = checkCompanion(fixtures(), s);
  assert.equal(errors.length, 1);
  assert.match(errors[0], /vocabulary\.json : aucun test Rust/);
});

test("une exemption devenue inutile est signalée", () => {
  const s = sources();
  s.kotlin += " memory-state.json";
  const errors = checkCompanion(fixtures(), s);
  assert.equal(errors.length, 1);
  assert.match(errors[0], /memory-state\.json : exemption Kotlin obsolète/);
});

test("une exemption pour un fichier supprimé est signalée", () => {
  const errors = checkCompanion(fixtures(names.filter((n) => n !== "memory-state.json")), sources());
  assert.ok(errors.some((e) => /memory-state\.json : exemption Kotlin pour un fichier qui n'existe plus/.test(e)));
});

test("un JSON invalide ou sans description est signalé", () => {
  const broken = fixtures();
  broken.set("vocabulary.json", "{ pas du json");
  broken.set("profiles.json", JSON.stringify({ cases: [] }));
  const errors = checkCompanion(broken, sources());
  assert.ok(errors.some((e) => /vocabulary\.json : JSON invalide/.test(e)));
  assert.ok(errors.some((e) => /profiles\.json : champ « description » absent/.test(e)));
});

test("aucun fichier de contrat : erreur plutôt que succès à vide", () => {
  assert.equal(checkCompanion(new Map(), sources()).length > 0, true);
});
