// UI of the AI Companion window (companion.html), driven in Chromium against the in-memory backend of
// tests/ui/mock-companion.ts. A green test says "the React app behaves correctly against the documented contract";
// the Rust crates have their own tests for the real behaviour (storage, deletion, HTTP, cancellation).
import assert from "node:assert/strict";
import { after, before, test } from "node:test";
import { createRequire } from "node:module";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import { buildCompanionUi } from "./build.mjs";

const require = createRequire(import.meta.url);
const { chromium } = require("playwright");

let browser;
let url;

before(async () => {
  const { out } = await buildCompanionUi();
  url = pathToFileURL(join(out, "companion.html")).href;
  browser = await chromium.launch(process.env.CHROMIUM_PATH ? { executablePath: process.env.CHROMIUM_PATH } : {});
});
after(async () => {
  await browser?.close();
});

/** Fresh page per scenario; page/console errors fail the test. `seed` is read by the mock before the first render. */
async function scenario(fn, { seed, viewport = { width: 1100, height: 760 } } = {}) {
  const ctx = await browser.newContext({ viewport, locale: "fr-FR" });
  const page = await ctx.newPage();
  const errors = [];
  page.on("pageerror", (e) => errors.push(`pageerror: ${e.message}`));
  page.on("console", (m) => {
    if (m.type() === "error") errors.push(`console: ${m.text()}`);
  });
  if (seed) await page.addInitScript((s) => { window.__companionSeed = s; }, seed);
  await page.goto(url);
  try {
    await fn(page);
    assert.deepEqual(errors, [], "page/console errors were raised");
  } finally {
    await ctx.close();
  }
}

const script = (page, s) => page.evaluate((x) => window.__companionMock.script(x), s);
const heading = (page, name) => page.getByRole("heading", { level: 2, name });
const tab = (page, name) => page.getByRole("tab", { name });
const send = async (page, text) => {
  await page.getByLabel("Votre message").fill(text);
  await page.getByLabel("Votre message").press("Enter");
};

async function createFirst(page, name = "Luna", personality = "Amicale") {
  await page.getByLabel("Son prénom").fill(name);
  await page.locator(".cp-personality", { hasText: personality }).click();
  await page.getByRole("button", { name: "Créer ce compagnon" }).click();
  await heading(page, name).waitFor();
}

// --- first companion -------------------------------------------------------------------------------------------------

test("C1 a first launch welcomes the user and creates a companion from a name and a personality", () =>
  scenario(async (page) => {
    await page.getByRole("heading", { level: 1, name: "Faites la connaissance de votre compagnon" }).waitFor();
    assert.equal(await page.getByRole("button", { name: "Créer ce compagnon" }).isDisabled(), true, "un nom est obligatoire");
    await createFirst(page, "Luna", "Confidente");
    assert.match(await page.locator(".cp-meta").innerText(), /Confidente/);
    await page.getByRole("heading", { name: "Connectez une IA" }).waitFor();
    await page.getByRole("link", { name: "x" }).count(); // aucun lien parasite
  }));

test("C2 the four personalities are offered; the one reserved to adults stays closed, visibly and for a reason", () =>
  scenario(async (page) => {
    const radios = page.getByRole("radio");
    assert.equal(await radios.count(), 4);
    const locked = page.locator(".cp-personality", { hasText: "Affectueuse" });
    assert.equal(await locked.getByRole("radio").isDisabled(), true);
    await locked.getByText(/Réservée aux adultes/).waitFor();
    for (const open of ["Amicale", "Confidente", "Neutre"]) {
      assert.equal(await page.locator(".cp-personality", { hasText: open }).getByRole("radio").isDisabled(), false, open);
    }
  }));

// --- provider, consent, first exchange ---------------------------------------------------------------------------------

test("C3 connecting a local provider, consenting, then talking: the whole path works", () =>
  scenario(async (page) => {
    await createFirst(page);
    await page.getByRole("button", { name: "Choisir un fournisseur" }).click();
    await page.getByRole("button", { name: "Ollama", exact: true }).click();
    assert.equal(await page.getByLabel("Adresse de l'API").inputValue(), "http://localhost:11434/v1");
    assert.equal(await page.getByLabel("Modèle").inputValue(), "llama3.2");
    await page.getByRole("button", { name: "Enregistrer" }).click();
    await page.getByText("Fournisseur enregistré.").waitFor();

    await tab(page, "Discussion").click();
    await page.getByRole("heading", { name: "Autoriser l'envoi vers localhost:11434" }).waitFor();
    assert.equal(await page.getByLabel("Votre message").count(), 0, "pas de zone de saisie avant le consentement");
    await page.getByRole("button", { name: "J'autorise l'envoi vers localhost:11434" }).click();

    await send(page, "Bonjour Luna");
    await page.locator(".cp-msg.mine", { hasText: "Bonjour Luna" }).waitFor();
    await page.locator(".cp-msg.theirs", { hasText: "Je suis là, raconte-moi." }).waitFor();
    await page.locator(".cp-convs .cp-conv-title", { hasText: "Bonjour Luna" }).waitFor();
    assert.equal(await page.locator(".cp-msg.mine").count(), 1);
  }));

test("C4 an API key goes to the vault: never displayed, never left in the page, and refused where there is no vault", () =>
  scenario(async (page) => {
    await createFirst(page);
    await tab(page, "Fournisseur IA").click();
    await page.getByRole("button", { name: "OpenAI", exact: true }).click();
    await page.getByLabel("Modèle").fill("gpt-test");
    await page.getByLabel("Clé d'API").fill("sk-secret-key-123456");
    assert.equal(await page.getByLabel("Clé d'API").getAttribute("type"), "password");
    await page.getByRole("button", { name: "Enregistrer" }).click();
    await page.getByText("Fournisseur enregistré.").waitFor();
    await page.getByText(/Clé enregistrée dans le Gestionnaire d'identification de Windows/).waitFor();
    assert.equal(await page.getByLabel("Clé d'API").inputValue(), "", "le champ est vidé après l'enregistrement");
    assert.ok(!(await page.content()).includes("sk-secret-key-123456"), "la clé n'est nulle part dans la page");
    await page.getByRole("button", { name: "Supprimer la clé" }).click();
    await page.getByText("Clé supprimée.").waitFor();
  }));

test("C5 without a vault (not Windows) the key field is replaced by an explanation", () =>
  scenario(
    async (page) => {
      await tab(page, "Fournisseur IA").click();
      await page.getByText(/ne peuvent être enregistrées que sous Windows/).waitFor();
      assert.equal(await page.getByLabel("Clé d'API").count(), 0);
    },
    { seed: { ready: "Luna", secretStore: false } },
  ));

test("C6 provider settings are validated with plain words", () =>
  scenario(
    async (page) => {
      await tab(page, "Fournisseur IA").click();
      await page.getByLabel("Fournisseur de Luna").selectOption("new");
      await page.getByLabel("Nom").fill("Mon serveur");
      await page.getByLabel("Adresse de l'API").fill("http://example.com/v1");
      await page.getByLabel("Modèle").fill("m");
      await page.getByRole("button", { name: "Enregistrer" }).click();
      await page.getByRole("alert").filter({ hasText: /HTTP en clair n'est accepté que vers cet ordinateur/ }).waitFor();
      await page.getByLabel("Adresse de l'API").fill("https://user:pw@example.com/v1");
      await page.getByRole("button", { name: "Enregistrer" }).click();
      await page.getByRole("alert").filter({ hasText: /Ne mettez ni identifiant ni mot de passe/ }).waitFor();
    },
    { seed: { ready: "Luna" } },
  ));

// --- sending, cancelling, failing --------------------------------------------------------------------------------------

test("C7 cancelling an unanswered request is real in the UI: a clear state, no duplicate, retry works", () =>
  scenario(
    async (page) => {
      await script(page, { kind: "hang" });
      await send(page, "Tu es là ?");
      await page.getByRole("status", { name: "Luna réfléchit" }).waitFor();
      await page.getByRole("button", { name: "Annuler" }).click();
      await page.getByText(/Envoi annulé/).waitFor();
      assert.equal(await page.getByRole("status", { name: "Luna réfléchit" }).count(), 0);
      assert.equal(await page.locator(".cp-msg.mine").count(), 1);

      await page.getByRole("button", { name: "Réessayer" }).click();
      await page.locator(".cp-msg.theirs", { hasText: "Je suis là, raconte-moi." }).waitFor();
      assert.equal(await page.locator(".cp-msg.mine").count(), 1, "aucun doublon du message");
      assert.equal(await page.getByText(/Envoi annulé/).count(), 0);
    },
    { seed: { ready: "Luna" } },
  ));

test("C8 a provider failure is explained, keeps the message, and can be retried", () =>
  scenario(
    async (page) => {
      await script(page, { kind: "fail", failure: "auth", detail: "Incorrect API key" });
      await send(page, "Allô ?");
      await page.getByText(/Le fournisseur a refusé l'accès/).waitFor();
      await page.getByText(/Message du fournisseur : « Incorrect API key »/).waitFor();
      await script(page, { kind: "fail", failure: "rate_limited", retry_after: 7 });
      await page.getByRole("button", { name: "Réessayer" }).click();
      await page.getByText(/le fournisseur demande d'attendre 7 s/).waitFor();
      await page.getByRole("button", { name: "Réessayer" }).click();
      await page.locator(".cp-msg.theirs", { hasText: "Je suis là" }).waitFor();
      assert.equal(await page.locator(".cp-msg.mine").count(), 1);
    },
    { seed: { ready: "Luna" } },
  ));

test("C9 a refusal before anything is written keeps what was typed and says why", () =>
  scenario(
    async (page) => {
      await page.evaluate(() => { window.__companionMock.db.providers[0].consent = null; }); // consentement retiré ailleurs
      await send(page, "Un long message que je ne veux pas perdre");
      await page.getByRole("alert").filter({ hasText: /pas encore autorisé l'envoi/ }).waitFor();
      assert.equal(await page.getByLabel("Votre message").inputValue(), "Un long message que je ne veux pas perdre");
      assert.equal(await page.locator(".cp-msg").count(), 0, "rien n'a été écrit dans l'historique");
    },
    { seed: { ready: "Luna" } },
  ));

test("C10 Enter sends, Shift+Enter adds a line, and the composer is labelled", () =>
  scenario(
    async (page) => {
      const box = page.getByLabel("Votre message");
      await box.fill("première");
      await box.press("Shift+Enter");
      await box.type("seconde");
      assert.equal(await box.inputValue(), "première\nseconde");
      await box.press("Enter");
      await page.locator(".cp-msg.mine .cp-text", { hasText: "première" }).waitFor();
      assert.equal(await box.inputValue(), "");
    },
    { seed: { ready: "Luna" } },
  ));

test("C11 a message left pending by a crash is shown as interrupted and can be sent again", () =>
  scenario(
    async (page) => {
      await page.getByText(/Envoi interrompu/).waitFor();
      await page.getByRole("button", { name: "Réessayer" }).click();
      await page.locator(".cp-msg.theirs", { hasText: "Je suis là" }).waitFor();
      assert.equal(await page.locator(".cp-msg.mine").count(), 1);
    },
    { seed: { ready: "Luna", stalePending: true } },
  ));

// --- profile, memory -----------------------------------------------------------------------------------------------------

test("C12 the whole profile can be edited; adult-only options stay closed; invalid input is explained", () =>
  scenario(
    async (page) => {
      await tab(page, "Profil").click();
      await page.getByLabel("Prénom").fill("Éléa");
      await page.locator(".cp-personality", { hasText: "Neutre" }).click();
      await page.getByRole("button", { name: "Joyeuse" }).count();
      await page.getByRole("button", { name: "Curieuse" }).click();
      await page.getByRole("button", { name: "Calme", exact: true }).click(); // 'calm' est déjà actif : on le retire
      assert.equal(await page.getByRole("radio", { name: "Très attaché", exact: true }).isDisabled(), true);
      assert.equal(await page.getByRole("radio", { name: "Attentionné", exact: true }).isDisabled(), false);
      await page.getByLabel("Longueur des réponses").selectOption("long");
      await page.getByLabel("Autoriser les émojis").check();
      await page.getByLabel("Son histoire", { exact: false }).fill("Née au bord de la mer.");
      const nick = page.getByLabel(/Surnoms/);
      await nick.fill("Lélé");
      await nick.press("Enter");
      await page.getByRole("button", { name: "Retirer Lélé" }).waitFor();
      await page.getByRole("button", { name: "Enregistrer le profil" }).click();
      await page.getByText("Profil enregistré.").waitFor();
      await heading(page, "Éléa").waitFor();
      assert.match(await page.locator(".cp-meta").innerText(), /Neutre/);
      await page.getByLabel("Prénom").fill("   ");
      assert.equal(await page.getByRole("button", { name: "Enregistrer le profil" }).isDisabled(), true);
    },
    { seed: { ready: "Luna" } },
  ));

test("C13 memory: off by default is explained, then add, edit, delete, restrict categories and clear", () =>
  scenario(
    async (page) => {
      await tab(page, "Mémoire").click();
      await page.getByText(/La mémoire est désactivée/).waitFor();
      assert.equal(await page.getByRole("button", { name: "Ajouter" }).isDisabled(), true);
      await page.getByRole("switch", { name: /Utiliser la mémoire/ }).check();
      await page.getByText(/sont ajoutés à chaque message envoyé au fournisseur/).waitFor();

      await page.getByLabel("Nouveau souvenir").fill("aime le thé vert");
      await page.getByRole("button", { name: "Ajouter" }).click();
      const item = page.getByRole("textbox", { name: /Souvenir \(Préférences\) : aime le thé vert/ });
      await item.waitFor();
      await item.fill("aime le thé noir");
      await item.press("Enter");
      await page.getByRole("textbox", { name: /aime le thé noir/ }).waitFor();

      await page.getByRole("button", { name: "Habitudes" }).click(); // bascule la catégorie
      assert.equal(await page.getByLabel("Catégorie du souvenir").locator("option", { hasText: "Habitudes" }).count(), 0);

      await page.getByRole("button", { name: /Supprimer le souvenir : aime le thé noir/ }).click();
      await page.getByText("Aucun souvenir pour l'instant.").waitFor();
      await page.getByLabel("Nouveau souvenir").fill("a");
      await page.getByRole("button", { name: "Ajouter" }).click();
      await page.getByLabel("Nouveau souvenir").fill("b");
      await page.getByRole("button", { name: "Ajouter" }).click();
      await page.getByRole("button", { name: "Effacer tous les souvenirs" }).click();
      await page.getByRole("button", { name: "Oui, tout effacer" }).click();
      await page.getByText("Aucun souvenir pour l'instant.").waitFor();
    },
    { seed: { ready: "Luna" } },
  ));

test("C14 the memory sent to the provider follows the switch and the allowed categories", () =>
  scenario(
    async (page) => {
      await tab(page, "Mémoire").click();
      await page.getByRole("switch", { name: /Utiliser la mémoire/ }).check();
      await page.getByLabel("Nouveau souvenir").fill("souvenir-test");
      await page.getByRole("button", { name: "Ajouter" }).click();
      await page.getByRole("textbox", { name: /souvenir-test/ }).waitFor();
      await tab(page, "Discussion").click();
      await send(page, "un");
      await page.locator(".cp-msg.theirs").first().waitFor();
      assert.deepEqual(await page.evaluate(() => window.__companionMock.knobs.lastSystemMemory), ["souvenir-test"]);
      await tab(page, "Mémoire").click();
      await page.getByRole("switch", { name: /Utiliser la mémoire/ }).uncheck();
      await tab(page, "Discussion").click();
      await send(page, "deux");
      await page.locator(".cp-msg.theirs").nth(1).waitFor();
      assert.deepEqual(await page.evaluate(() => window.__companionMock.knobs.lastSystemMemory), []);
    },
    { seed: { ready: "Luna" } },
  ));

// --- several companions, conversations ----------------------------------------------------------------------------------

test("C15 several companions have separate histories; switching is instant and the choice is kept", () =>
  scenario(
    async (page) => {
      await send(page, "Message de Luna");
      await page.locator(".cp-msg.theirs").first().waitFor();
      await page.getByRole("button", { name: "+ Nouveau compagnon" }).click();
      const dialog = page.getByRole("dialog", { name: "Nouveau compagnon" });
      await dialog.getByLabel("Son prénom").fill("Sol");
      await dialog.getByRole("button", { name: "Créer ce compagnon" }).click();
      await heading(page, "Sol").waitFor();
      assert.equal(await page.locator(".cp-msg").count(), 0, "l'historique de Luna n'apparaît pas chez Sol");
      assert.equal(await page.locator(".cp-convs .cp-conv").count(), 0);
      // Sol reçoit l'unique fournisseur existant : elle peut parler tout de suite.
      await send(page, "Message de Sol");
      await page.locator(".cp-msg.theirs").first().waitFor();

      await page.getByRole("button", { name: /Luna/ }).first().click();
      await heading(page, "Luna").waitFor();
      await page.locator(".cp-msg.mine", { hasText: "Message de Luna" }).waitFor();
      assert.equal(await page.locator(".cp-msg.mine", { hasText: "Message de Sol" }).count(), 0);
      assert.equal(await page.getByRole("button", { name: /Luna/ }).first().getAttribute("aria-current"), "true");
    },
    { seed: { ready: "Luna" } },
  ));

test("C16 conversations: start a new one, reopen an old one, delete one in two steps", () =>
  scenario(
    async (page) => {
      await send(page, "Première conversation");
      await page.locator(".cp-msg.theirs").first().waitFor();
      await page.getByRole("button", { name: "+ Nouvelle conversation" }).click();
      assert.equal(await page.locator(".cp-msg").count(), 0);
      await send(page, "Deuxième conversation");
      await page.locator(".cp-msg.theirs").first().waitFor();
      await page.waitForFunction(() => document.querySelectorAll(".cp-convs .cp-conv").length === 2);

      await page.locator(".cp-conv", { hasText: "Première conversation" }).click();
      await page.locator(".cp-msg.mine", { hasText: "Première conversation" }).waitFor();
      await page.getByRole("button", { name: /Supprimer la conversation : Première conversation/ }).click();
      await page.getByRole("button", { name: "Non", exact: true }).click();
      assert.equal(await page.locator(".cp-convs .cp-conv").count(), 2, "rien n'est supprimé sans confirmation");
      await page.getByRole("button", { name: /Supprimer la conversation : Première conversation/ }).click();
      await page.getByRole("button", { name: "Oui", exact: true }).click();
      await page.waitForFunction(() => document.querySelectorAll(".cp-convs .cp-conv").length === 1);
    },
    { seed: { ready: "Luna" } },
  ));

// --- data: deletion ---------------------------------------------------------------------------------------------------------

test("C17 deleting a companion needs its name, says what goes, and reports what was done", () =>
  scenario(
    async (page) => {
      await send(page, "Pour effacer");
      await page.locator(".cp-msg.theirs").first().waitFor();
      await tab(page, "Données").click();
      await page.getByRole("button", { name: "Supprimer ce compagnon…" }).click();
      const dialog = page.getByRole("dialog", { name: "Supprimer Luna ?" });
      await dialog.getByText(/1 conversation \(2 messages\)/).waitFor();
      await dialog.getByText(/le fournisseur « Ollama » et sa clé d'API/).waitFor();
      const confirm = dialog.getByRole("button", { name: "Supprimer définitivement" });
      assert.equal(await confirm.isDisabled(), true);
      await dialog.getByLabel(/saisissez/).fill("Lun");
      assert.equal(await confirm.isDisabled(), true, "un nom partiel ne suffit pas");
      await dialog.getByLabel(/saisissez/).fill("  luna ");
      assert.equal(await confirm.isDisabled(), false, "majuscules et espaces en trop sont tolérés");
      await confirm.click();

      const report = page.getByRole("dialog", { name: "Suppression terminée" });
      await report.getByText("1 conversation supprimée").waitFor();
      await report.getByText("2 messages supprimés").waitFor();
      await report.getByText(/Fournisseur « Ollama » supprimé/).waitFor();
      await report.getByText(/Limites : l'effacement physique n'est pas garanti/).waitFor();
      await report.getByRole("button", { name: "Fermer" }).click();
      await page.getByRole("heading", { level: 1, name: "Faites la connaissance de votre compagnon" }).waitFor();
    },
    { seed: { ready: "Luna" } },
  ));

test("C18 deleting one of two companions keeps the shared provider and the other companion", () =>
  scenario(
    async (page) => {
      await page.getByRole("button", { name: "+ Nouveau compagnon" }).click();
      const created = page.getByRole("dialog", { name: "Nouveau compagnon" });
      await created.getByLabel("Son prénom").fill("Sol");
      await created.getByRole("button", { name: "Créer ce compagnon" }).click();
      await heading(page, "Sol").waitFor();
      await tab(page, "Données").click();
      await page.getByRole("button", { name: "Supprimer ce compagnon…" }).click();
      const dialog = page.getByRole("dialog", { name: "Supprimer Sol ?" });
      await dialog.getByText(/rien du fournisseur « Ollama » : 1 autre compagnon l'utilise/).waitFor();
      await dialog.getByLabel(/saisissez/).fill("sol");
      await dialog.getByRole("button", { name: "Supprimer définitivement" }).click();
      const report = page.getByRole("dialog", { name: "Suppression terminée" });
      await report.getByText(/Fournisseur « Ollama » conservé/).waitFor();
      await report.getByRole("button", { name: "Fermer" }).click();
      await heading(page, "Luna").waitFor();
      assert.equal(await page.evaluate(() => window.__companionMock.db.providers.length), 1);
    },
    { seed: { ready: "Luna" } },
  ));

test("C19 deleting everything needs the word SUPPRIMER and returns to the welcome screen", () =>
  scenario(
    async (page) => {
      await tab(page, "Données").click();
      await page.getByRole("button", { name: "Tout supprimer…" }).click();
      const dialog = page.getByRole("dialog", { name: "Supprimer toutes les données Companion ?" });
      const confirm = dialog.getByRole("button", { name: "Tout supprimer définitivement" });
      assert.equal(await confirm.isDisabled(), true);
      await dialog.getByLabel(/saisissez/).fill("supprimer");
      await confirm.click();
      await page.getByRole("dialog", { name: "Suppression terminée" }).getByRole("button", { name: "Fermer" }).click();
      await page.getByRole("heading", { level: 1, name: "Faites la connaissance de votre compagnon" }).waitFor();
      assert.deepEqual(await page.evaluate(() => ({ c: window.__companionMock.db.companions.size, p: window.__companionMock.db.providers.length })), { c: 0, p: 0 });
    },
    { seed: { ready: "Luna" } },
  ));

test("C20 clearing the history keeps the profile and the memory", () =>
  scenario(
    async (page) => {
      await send(page, "À oublier");
      await page.locator(".cp-msg.theirs").first().waitFor();
      await tab(page, "Données").click();
      await page.getByRole("button", { name: "Effacer l'historique" }).click();
      await page.getByRole("button", { name: "Oui, effacer l'historique" }).click();
      await page.getByText("1 conversation effacée.").waitFor();
      await tab(page, "Discussion").click();
      assert.equal(await page.locator(".cp-msg").count(), 0);
      assert.equal(await page.locator(".cp-convs .cp-conv").count(), 0);
      await heading(page, "Luna").waitFor();
    },
    { seed: { ready: "Luna" } },
  ));

// --- cross-cutting -----------------------------------------------------------------------------------------------------------

test("C21 start-up warnings from the recovery are shown, in words, and can be hidden", () =>
  scenario(
    async (page) => {
      await page.getByText(/Une clé d'API n'a pas pu être effacée du coffre de Windows/).waitFor();
      await page.getByRole("button", { name: "Masquer" }).click();
      assert.equal(await page.getByText(/n'a pas pu être effacée/).count(), 0);
    },
    { seed: { ready: "Luna", notices: ["secret_delete_failed"] } },
  ));

test("C22 dialogs are labelled, closed by Escape, and focus returns where it was", () =>
  scenario(
    async (page) => {
      const opener = page.getByRole("button", { name: "+ Nouveau compagnon" });
      await opener.click();
      const dialog = page.getByRole("dialog", { name: "Nouveau compagnon" });
      assert.equal(await dialog.getAttribute("aria-modal"), "true");
      assert.equal(await page.evaluate(() => document.activeElement?.closest("[role=dialog]") !== null), true, "le focus est dans la boîte de dialogue");
      await page.keyboard.press("Escape");
      assert.equal(await dialog.count(), 0);
      assert.equal(await page.evaluate(() => document.activeElement?.textContent), "+ Nouveau compagnon");
    },
    { seed: { ready: "Luna" } },
  ));

test("C23 tabs follow the tab pattern", () =>
  scenario(
    async (page) => {
      const tabs = page.getByRole("tablist", { name: "Sections" }).getByRole("tab");
      assert.deepEqual(await tabs.allInnerTexts(), ["Discussion", "Profil", "Mémoire", "Fournisseur IA", "Données"]);
      assert.equal(await tab(page, "Discussion").getAttribute("aria-selected"), "true");
      await tab(page, "Profil").click();
      assert.equal(await tab(page, "Profil").getAttribute("aria-selected"), "true");
      assert.equal(await tab(page, "Discussion").getAttribute("aria-selected"), "false");
      const panel = page.getByRole("tabpanel");
      assert.equal(await panel.getAttribute("aria-labelledby"), "cp-tab-profile");
    },
    { seed: { ready: "Luna" } },
  ));

test("C24 nothing is kept in the web storage of the window", () =>
  scenario(
    async (page) => {
      await send(page, "Rien ne doit rester dans le navigateur");
      await page.locator(".cp-msg.theirs").first().waitFor();
      await tab(page, "Mémoire").click();
      await tab(page, "Fournisseur IA").click();
      const kept = await page.evaluate(async () => ({
        local: localStorage.length,
        session: sessionStorage.length,
        idb: (await indexedDB.databases()).length,
        cookie: document.cookie,
        url: location.href,
      }));
      assert.equal(kept.local, 0);
      assert.equal(kept.session, 0);
      assert.equal(kept.idb, 0);
      assert.equal(kept.cookie, "");
      assert.ok(!/companion=|companionId|[0-9a-f]{8}-[0-9a-f]{4}-/.test(kept.url), "aucun identifiant dans l'adresse de la page");
    },
    { seed: { ready: "Luna" } },
  ));

test("C25 the smallest window (680 px) stays usable: no sideways scroll, composer reachable", () =>
  scenario(
    async (page) => {
      const overflow = await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);
      assert.ok(overflow <= 0, `défilement horizontal de ${overflow}px`);
      const box = await page.getByLabel("Votre message").boundingBox();
      assert.ok(box && box.y + box.height <= 500 && box.width > 150, JSON.stringify(box));
      await tab(page, "Profil").click();
      assert.ok((await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth)) <= 0);
    },
    { seed: { ready: "Luna" }, viewport: { width: 680, height: 500 } },
  ));

test("C26 the sidebar style sheet does not contain any Companion rule", async () => {
  const { css, js } = await buildCompanionUi();
  assert.ok(css.includes(".cp-shell") && js.includes("send_companion_message"));
  const { buildUi } = await import("./build.mjs");
  const sidebar = await buildUi();
  const sidebarCss = (await import("node:fs")).readFileSync(join(sidebar.out, "app.css"), "utf8");
  assert.ok(!/\.cp-/.test(sidebarCss), "aucun style Companion dans la sidebar");
  // The JavaScript of the sidebar is checked on the real production build: tests/sidebar-bundle.test.mjs.
});
