// De bout en bout, sans aucun mock : la VRAIE interface Companion (React, dans Chromium) parle au VRAI backend Rust
// (stockage, moteur d'envoi, client HTTP, annulation, suppression) à travers la couche IPC de Tauri, avec un faux
// fournisseur d'IA local. Seule la coque Windows (fenêtre WebView2, coffre Credential Manager) n'est pas exercée.
//
// Opt-in : il faut le binaire de test Rust. Voir docs/COMPANION.md :
//   cargo test --manifest-path src-tauri/Cargo.toml --no-run      (affiche le chemin du binaire de test)
//   REAL_BACKEND_BIN=<chemin> CHROMIUM_PATH=<chromium> node --test tests/ui/real-backend.test.mjs
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import { test } from "node:test";
import { buildCompanionUi } from "./build.mjs";

const require = createRequire(import.meta.url);
const { chromium } = require("playwright");
const bin = process.env.REAL_BACKEND_BIN;
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

test("real UI + real Rust backend: chat, personalities, history, memory, cancel, deletion", { skip: !bin && "REAL_BACKEND_BIN absent (test opt-in)", timeout: 240000 }, async () => {
  const portFile = join(mkdtempSync(join(tmpdir(), "bridge-")), "ports.json");
  const child = spawn(bin, ["--ignored", "--exact", "companion::ipc_tests::serve_the_real_backend_to_the_ui_tests", "--nocapture"], {
    env: { ...process.env, COMPANION_BRIDGE_PORT_FILE: portFile },
    stdio: "ignore",
  });
  let browser;
  let bridgeUrl;
  try {
    for (let i = 0; i < 600 && !existsSync(portFile); i++) await sleep(50);
    assert.ok(existsSync(portFile), "le pont Rust ne s'est pas lancé");
    await sleep(100);
    const { bridge, provider } = JSON.parse(readFileSync(portFile, "utf8"));
    bridgeUrl = `http://127.0.0.1:${bridge}`;
    const get = async (path) => (await fetch(`${bridgeUrl}${path}`)).json();
    const post = async (path, body = "") => (await fetch(`${bridgeUrl}${path}`, { method: "POST", body })).json();
    const rpc = async (cmd, args = {}) => {
      const reply = await post("/invoke", JSON.stringify({ cmd, args }));
      if ("err" in reply) throw new Error(reply.err);
      return reply.ok;
    };
    const lastBody = async () => (await get("/__bodies")).at(-1);
    const system = async () => (await lastBody()).messages[0].content;

    const { out } = await buildCompanionUi({ bridge: bridgeUrl });
    browser = await chromium.launch(process.env.CHROMIUM_PATH ? { executablePath: process.env.CHROMIUM_PATH } : {});
    const page = await (await browser.newContext({ viewport: { width: 1100, height: 780 }, locale: "fr-FR" })).newPage();
    const errors = [];
    page.on("pageerror", (e) => errors.push(`pageerror: ${e.message}`));
    page.on("console", (m) => m.type() === "error" && errors.push(`console: ${m.text()}`));
    const url = pathToFileURL(join(out, "companion.html")).href;
    const heading = (name) => page.getByRole("heading", { level: 2, name });
    const tab = (name) => page.getByRole("tab", { name });
    const send = async (text) => {
      await page.getByLabel("Votre message").fill(text);
      await page.getByLabel("Votre message").press("Enter");
    };
    /** Sends and waits for the provider to receive the request AND the answer to be displayed (the "thinking" bubble gone). */
    const sendAndWait = async (text) => {
      const before = (await get("/__stats")).requests;
      await send(text);
      for (let i = 0; i < 200 && (await get("/__stats")).requests === before; i++) await sleep(25);
      assert.equal((await get("/__stats")).requests, before + 1, `« ${text} » n'est pas arrivé au fournisseur`);
      await page.waitForFunction(() => !document.querySelector(".cp-thinking"));
      await page.locator(".cp-msg.mine", { hasText: text }).waitFor();
    };

    // 1. Premier compagnon : « Luna », la confidente.
    await page.goto(url);
    await page.getByRole("heading", { level: 1, name: "Faites la connaissance de votre compagnon" }).waitFor();
    await page.getByLabel("Son prénom").fill("Luna");
    await page.locator(".cp-personality", { hasText: "Confidente" }).click();
    await page.getByRole("button", { name: "Créer ce compagnon" }).click();
    await heading("Luna").waitFor();

    // 2. Fournisseur local (faux Ollama), consentement, premier échange réel.
    await page.getByRole("button", { name: "Choisir un fournisseur" }).click();
    await page.getByRole("button", { name: "Ollama", exact: true }).click();
    await page.getByLabel("Adresse de l'API").fill(`http://127.0.0.1:${provider}/v1`);
    await page.getByLabel("Modèle").fill("m");
    await page.getByRole("button", { name: "Enregistrer" }).click();
    await page.getByText("Fournisseur enregistré.").waitFor();
    await tab("Discussion").click();
    await page.getByRole("button", { name: `J'autorise l'envoi vers 127.0.0.1:${provider}` }).click();
    assert.equal((await get("/__stats")).requests, 0, "rien n'est parti avant l'accord");
    await sendAndWait("Bonjour");
    await page.locator(".cp-msg.theirs", { hasText: "Je t'écoute." }).waitFor();
    assert.match(await system(), /tu écoutes et tu soutiens/);
    assert.match(await system(), /Luna/);

    // 3. Deuxième compagnon, autre personnalité : consigne différente, aucune fuite, historique séparé.
    await page.getByRole("button", { name: "+ Nouveau compagnon" }).click();
    const dialog = page.getByRole("dialog", { name: "Nouveau compagnon" });
    assert.equal(await dialog.locator(".cp-personality", { hasText: "Affectueuse" }).getByRole("radio").isDisabled(), true, "la personnalité réservée aux adultes reste fermée");
    await dialog.getByLabel("Son prénom").fill("Noa");
    await dialog.locator(".cp-personality", { hasText: "Neutre" }).click();
    await dialog.getByRole("button", { name: "Créer ce compagnon" }).click();
    await heading("Noa").waitFor();
    assert.equal(await page.locator(".cp-msg").count(), 0, "l'historique de Luna n'apparaît pas chez Noa");
    await sendAndWait("Salut");
    await page.locator(".cp-msg.theirs", { hasText: "Je t'écoute." }).waitFor();
    assert.match(await system(), /sois efficace et sobre/);
    assert.ok(!(await system()).includes("Luna"));

    // 4. Rechargement de la fenêtre : tout est relu depuis le disque.
    await page.reload();
    await heading("Noa").waitFor();
    await page.getByRole("button", { name: /Luna/ }).first().click();
    await heading("Luna").waitFor();
    await page.locator(".cp-msg.mine", { hasText: "Bonjour" }).waitFor();
    await page.locator(".cp-msg.theirs", { hasText: "Je t'écoute." }).waitFor();

    // 5. Mémoire : injectée seulement quand elle est activée, suit les modifications.
    await tab("Mémoire").click();
    await page.getByRole("switch", { name: /Utiliser la mémoire/ }).check();
    await page.getByLabel("Nouveau souvenir").fill("aime le thé vert");
    await page.getByRole("button", { name: "Ajouter" }).click();
    await page.getByRole("textbox", { name: /aime le thé vert/ }).waitFor();
    await tab("Discussion").click();
    await sendAndWait("Je prends quoi ?");
    assert.match(await system(), /aime le thé vert/);
    const context = (await lastBody()).messages.map((m) => m.content);
    assert.deepEqual(context.slice(1), ["Bonjour", "Je t'écoute.", "Je prends quoi ?"], "le contexte envoyé contient l'historique, dans l'ordre");
    await tab("Mémoire").click();
    await page.getByRole("switch", { name: /Utiliser la mémoire/ }).uncheck();
    await tab("Discussion").click();
    await sendAndWait("Et là ?");
    assert.ok(!(await system()).includes("thé vert"), "mémoire désactivée : jamais envoyée");
    await tab("Mémoire").click();
    await page.getByRole("switch", { name: /Utiliser la mémoire/ }).check();
    await page.getByRole("button", { name: /Supprimer le souvenir : aime le thé vert/ }).click();
    await page.getByText("Aucun souvenir pour l'instant.").waitFor();
    await tab("Discussion").click();
    await sendAndWait("Encore ?");
    assert.ok(!(await system()).includes("thé vert"), "souvenir supprimé : jamais envoyé");

    // 6. Annulation réelle : le fournisseur ne répond pas, « Annuler » ferme la connexion.
    await post("/__mode", "silent");
    const before = await get("/__stats");
    await send("Allô ?");
    await page.getByRole("status", { name: "Luna réfléchit" }).waitFor();
    for (let i = 0; i < 200 && (await get("/__stats")).requests === before.requests; i++) await sleep(25);
    const started = Date.now();
    await page.getByRole("button", { name: "Annuler" }).click();
    await page.getByText(/Envoi annulé/).waitFor();
    assert.ok(Date.now() - started < 2000, `annulation lente : ${Date.now() - started} ms`);
    let closed = (await get("/__stats")).closed;
    for (let i = 0; i < 80 && closed <= before.closed; i++) {
      await sleep(25);
      closed = (await get("/__stats")).closed;
    }
    assert.ok(closed > before.closed, "le faux fournisseur voit la connexion se fermer");
    await post("/__mode", "reply");
    await page.getByRole("button", { name: "Réessayer" }).click();
    await page.locator(".cp-msg.mine", { hasText: "Allô ?" }).waitFor();
    await page.waitForFunction(() => !document.body.innerText.includes("Envoi annulé"));
    assert.equal(await page.locator(".cp-msg.mine", { hasText: "Allô ?" }).count(), 1, "aucun doublon après « Réessayer »");

    // 7. Suppression de Noa : nom exigé, rapport, plus aucune trace sur le disque ; le fournisseur reste (Luna l'utilise).
    const noa = (await rpc("list_companions")).companions.find((c) => c.name === "Noa").id;
    await page.getByRole("button", { name: /Noa/ }).first().click();
    await heading("Noa").waitFor();
    await tab("Données").click();
    await page.getByRole("button", { name: "Supprimer ce compagnon…" }).click();
    const confirm = page.getByRole("dialog", { name: "Supprimer Noa ?" });
    await confirm.getByLabel(/saisissez/).fill("Luna");
    await confirm.getByRole("button", { name: "Supprimer définitivement" }).click({ trial: true }).catch(() => undefined);
    assert.equal(await confirm.getByRole("button", { name: "Supprimer définitivement" }).isDisabled(), true);
    await confirm.getByLabel(/saisissez/).fill("noa");
    await confirm.getByRole("button", { name: "Supprimer définitivement" }).click();
    const report = page.getByRole("dialog", { name: "Suppression terminée" });
    await report.getByText(/Fournisseur « Ollama » conservé/).waitFor();
    await report.getByRole("button", { name: "Fermer" }).click();
    await heading("Luna").waitFor();
    assert.deepEqual(await post("/__scan", noa), [], "plus aucune trace de Noa sur le disque");
    assert.equal((await rpc("list_companions")).companions.length, 1);

    // 8. Tout effacer.
    await tab("Données").click();
    await page.getByRole("button", { name: "Tout supprimer…" }).click();
    const wipe = page.getByRole("dialog", { name: "Supprimer toutes les données Companion ?" });
    await wipe.getByLabel(/saisissez/).fill("supprimer");
    await wipe.getByRole("button", { name: "Tout supprimer définitivement" }).click();
    await page.getByRole("dialog", { name: "Suppression terminée" }).getByRole("button", { name: "Fermer" }).click();
    await page.getByRole("heading", { level: 1, name: "Faites la connaissance de votre compagnon" }).waitFor();
    assert.deepEqual((await rpc("list_companions")).companions, []);
    assert.deepEqual(await rpc("list_providers"), []);

    assert.deepEqual(errors, [], "aucune erreur de page ou de console");
  } finally {
    await browser?.close();
    if (bridgeUrl) await fetch(`${bridgeUrl}/__shutdown`, { method: "POST" }).catch(() => undefined);
    child.kill();
  }
});
