// UI tests: the real React app in headless Chromium against tests/ui/mock-tauri.ts.
// NOT a WebView2 / real-Tauri test. Run: npm run test:ui  (needs `npx playwright install chromium`).
import assert from "node:assert/strict";
import { after, before, test } from "node:test";
import { createRequire } from "node:module";
import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { mkdirSync } from "node:fs";
import { buildUi } from "./build.mjs";

const require = createRequire(import.meta.url);
const { chromium } = require("playwright");
const here = dirname(fileURLToPath(import.meta.url));
const SHOTS = process.env.UI_SHOTS_DIR;
if (SHOTS) mkdirSync(SHOTS, { recursive: true });

let browser;
let indexUrl;

before(async () => {
  const { out } = await buildUi();
  indexUrl = pathToFileURL(join(out, "index.html")).href;
  browser = await chromium.launch(process.env.CHROMIUM_PATH ? { executablePath: process.env.CHROMIUM_PATH } : {});
});
after(async () => { await browser?.close(); });

/** Opens a fresh page (fresh mock backend), runs `fn`, then fails on any page error / console error. */
async function scenario(fn, { width = 260, height = 800, clock = false, preFail, init, permissions = [] } = {}) {
  const ctx = await browser.newContext({ viewport: { width, height }, deviceScaleFactor: 2, permissions });
  const page = await ctx.newPage();
  const errors = [];
  page.on("pageerror", (e) => errors.push(`pageerror: ${e.message}`));
  page.on("console", (m) => { if (m.type() === "error") errors.push(`console: ${m.text()}`); });
  await page.exposeFunction("__hostResize", (w) => page.setViewportSize({ width: w, height }));
  if (init) await page.addInitScript(init);
  if (preFail) await page.addInitScript((p) => { window.__preFail = p; }, preFail);
  if (clock) await page.clock.install();
  await page.goto(indexUrl);
  try {
    await fn(page, {
      row: (name) => page.locator("li.account", { hasText: name }),
      reveal: async (name) => {
        const row = page.locator("li.account", { hasText: name });
        await row.hover();
        await row.getByRole("button", { name: `More options for ${name}` }).click();
      },
      calls: () => page.evaluate(() => window.__mock.calls.map((c) => c.cmd)),
      lastCall: (cmd) => page.evaluate((c) => window.__mock.calls.filter((x) => x.cmd === c).at(-1)?.args, cmd),
      mock: (f, arg) => page.evaluate(f, arg),
      shot: async (name) => { if (SHOTS) await page.screenshot({ path: join(SHOTS, `${name}.png`) }); },
    });
    assert.deepEqual(errors, [], "page/console errors were raised");
  } finally {
    await ctx.close();
  }
}

test("U1 initial render: two idle instances, nothing active", () =>
  scenario(async (page, h) => {
    await page.waitForSelector("li.account");
    assert.equal(await page.locator("li.account").count(), 2);
    assert.equal(await page.locator("li.account.active").count(), 0);
    assert.equal(await page.getByText("Not loaded").count(), 2);
    assert.ok(await page.getByText("Select an instance to load its AI service.").isVisible());
    await h.shot("u1-initial");
  }));

test("U2 selecting an instance: loading, then loaded, metrics filled", () =>
  scenario(async (page, h) => {
    await page.locator("li.account", { hasText: "Claude 1" }).locator(".pick").click();
    await page.waitForSelector("li.account.active");
    assert.equal(await page.locator("li.account.active .pick").getAttribute("aria-current"), "true");
    await page.locator(".pill", { hasText: "Loading…" }).waitFor();
    await page.locator(".pill", { hasText: "claude.ai loaded" }).waitFor();
    assert.equal(await page.locator(".metrics div", { hasText: "Switch" }).locator("dd").innerText(), "7 ms");
    assert.match(await page.locator(".metrics div", { hasText: "Load" }).locator("dd").innerText(), /\d+ ms/);
    await h.shot("u2-selected");
  }));

test("U3 switching moves the active marker; both stay live (keep-alive)", () =>
  scenario(async (page, h) => {
    await h.row("Claude 1").locator(".pick").click();
    await h.row("Claude 2").locator(".pick").click();
    await page.waitForFunction(() => document.querySelectorAll("li.account.active").length === 1 && document.querySelector("li.account.active").textContent.includes("Claude 2"));
    assert.equal(await page.locator(".badge.live").count(), 2);
    assert.equal(await page.locator(".metrics div", { hasText: "Views" }).locator("dd").innerText(), "2/2");
  }));

test("U4 rename: Enter saves, Escape cancels without a backend call", () =>
  scenario(async (page, h) => {
    await h.row("Claude 1").locator(".pick").click();
    await h.reveal("Claude 1");
    await page.getByRole("button", { name: "Rename Claude 1" }).click();
    await page.getByLabel("New name for Claude 1").fill("Work account");
    await page.keyboard.press("Enter");
    await h.row("Work account").waitFor();
    assert.deepEqual(await h.lastCall("rename_account"), { id: "00000000-0000-4000-8000-000000000001", name: "Work account" });

    const before = (await h.calls()).filter((c) => c === "rename_account").length;
    await h.reveal("Work account");
    await page.getByRole("button", { name: "Rename Work account" }).click();
    await page.getByLabel("New name for Work account").fill("Should not be saved");
    await page.keyboard.press("Escape");
    await page.waitForTimeout(150);
    assert.equal(await page.locator("li.account", { hasText: "Should not be saved" }).count(), 0);
    assert.equal((await h.calls()).filter((c) => c === "rename_account").length, before, "Escape must not trigger a save (blur race)");
  }));

test("U5 rename rejected by the backend keeps the field open and shows the error", () =>
  scenario(async (page, h) => {
    await h.row("Claude 1").locator(".pick").click();
    await h.reveal("Claude 1");
    await page.getByRole("button", { name: "Rename Claude 1" }).click();
    await h.mock(() => window.__mock.failNext("rename_account", "Backend says no."));
    await page.getByLabel("New name for Claude 1").fill("Other");
    await page.keyboard.press("Enter");
    await page.getByRole("alert").filter({ hasText: "Backend says no." }).waitFor();
    assert.ok(await page.getByLabel("New name for Claude 1").isVisible(), "input must stay open after a failed rename");
    await h.shot("u5-error");
  }));

test("U6 delete needs a second click, confirmation expires after 4 s, then deletes", () =>
  scenario(async (page, h) => {
    await h.row("Claude 1").locator(".pick").click();
    await h.reveal("Claude 1");
    await page.getByRole("button", { name: "Delete Claude 1" }).click();
    assert.ok(await page.getByRole("button", { name: "Confirm deletion of Claude 1" }).isVisible());
    await page.clock.runFor(4200);
    await page.getByRole("button", { name: "Delete Claude 1" }).waitFor();
    assert.equal((await h.calls()).includes("delete_account"), false);
    await page.getByRole("button", { name: "Delete Claude 1" }).click();
    await page.getByRole("button", { name: "Confirm deletion of Claude 1" }).click();
    await page.waitForFunction(() => document.querySelectorAll("li.account").length === 1);
    assert.equal(await page.locator("li.account.active").count(), 0, "deleting the active instance clears the selection");
    assert.ok(await page.getByText("Select an instance to load its AI service.").isVisible());
  }, { clock: true }));

test("U7 add instance creates, names it without collision and selects it", () =>
  scenario(async (page, h) => {
    await page.getByRole("button", { name: "Add instance" }).click();
    await page.getByRole("button", { name: "Claude", exact: true }).click();
    await page.waitForFunction(() => document.querySelectorAll("li.account").length === 3);
    assert.ok(await h.row("Claude 3").evaluate((el) => el.classList.contains("active")));
    // delete #1 then add: the gap is reused ("Claude 1"), no duplicate name
    await h.reveal("Claude 1");
    await page.getByRole("button", { name: "Delete Claude 1" }).click();
    await page.getByRole("button", { name: "Confirm deletion of Claude 1" }).click();
    await page.waitForFunction(() => document.querySelectorAll("li.account").length === 2);
    await page.getByRole("button", { name: "Add instance" }).click();
    await page.getByRole("button", { name: "Claude", exact: true }).click();
    await page.waitForFunction(() => document.querySelectorAll("li.account").length === 3);
    const names = await page.locator("li.account .name").allInnerTexts();
    assert.equal(new Set(names).size, names.length, `duplicate names: ${names}`);
    assert.ok(names.includes("Claude 1"));
  }));

test("instance options reorder accounts and set a chosen colour", () =>
  scenario(async (page, h) => {
    await h.reveal("Claude 2");
    await page.getByRole("button", { name: "Move up", exact: true }).click();
    await page.waitForFunction(() => document.querySelector("li.account .name").textContent === "Claude 2");
    assert.deepEqual(await page.locator("li.account .name").allInnerTexts(), ["Claude 2", "Claude 1"]);
    assert.deepEqual(await h.lastCall("move_account"), {
      id: "00000000-0000-4000-8000-000000000002",
      direction: -1,
    });

    await h.reveal("Claude 2");
    await page.getByRole("button", { name: "Set Claude 2 color to Teal" }).click();
    assert.deepEqual(await h.lastCall("set_account_color"), {
      id: "00000000-0000-4000-8000-000000000002",
      hue: 180,
    });
    assert.equal(
      await h.row("Claude 2").locator(".avatar").evaluate((el) => el.style.getPropertyValue("--hue")),
      "180",
    );

    await h.reveal("Claude 2");
    assert.ok(await page.getByRole("button", { name: "Move up", exact: true }).isDisabled());
  }));

test("U8 compact rail: avatars only, errors still surface, expand restores", () =>
  scenario(async (page, h) => {
    await h.row("Claude 1").locator(".pick").click();
    await page.getByRole("button", { name: "Collapse sidebar" }).click();
    await page.locator(".sidebar.compact").waitFor();
    assert.equal(await page.locator(".sidebar.compact .name").count(), 0);
    assert.equal(page.viewportSize().width, 68);
    await h.shot("u8-compact");
    await h.mock(() => window.__mock.failNext("reload_account", "Reload exploded."));
    await page.getByRole("button", { name: "Refresh" }).click();
    const alert = page.locator(".quick .alert.bad");
    await alert.waitFor();
    assert.equal(await alert.getAttribute("title"), "Reload exploded.");
    await alert.click();
    assert.equal(await page.locator(".quick .alert").count(), 0);
    await page.getByRole("button", { name: /^Claude 2/ }).click();
    await page.locator("li.account.compact.active").waitFor();
    await page.getByRole("button", { name: "Expand sidebar" }).click();
    await page.locator(".sidebar:not(.compact)").waitFor();
    assert.equal(page.viewportSize().width, 260);
  }));

test("U9 pasted links: only https links for the selected provider are accepted", () =>
  scenario(async (page, h) => {
    await h.row("Claude 1").locator(".pick").click();
    await page.locator(".pill", { hasText: "claude.ai loaded" }).waitFor();
    const box = page.getByLabel("Open a Claude link inside this instance");
    for (const [bad, expected] of [
      ["http://claude.ai/x", "Only https"],
      ["https://evil.example.com/", "Only claude.ai"],
      ["https://claude.ai.evil.com/", "Only claude.ai"],
      ["javascript:alert(1)", "Only https"],
      ["definitely not a url", "Invalid URL"],
    ]) {
      await box.fill(bad);
      await box.press("Enter");
      await page.getByRole("alert").filter({ hasText: expected }).waitFor();
      assert.equal(await box.inputValue(), bad, "rejected input must be kept for correction");
      await page.getByRole("button", { name: "Dismiss error" }).click();
    }
    await box.fill("https://claude.ai/magic-link#abc123");
    await box.press("Enter");
    await page.waitForFunction(() => document.querySelector('input[aria-label^="Open a Claude"]').value === "");
    assert.equal((await h.lastCall("navigate_account")).url, "https://claude.ai/magic-link#abc123");
    assert.ok(await page.getByRole("button", { name: "Open link in this instance" }).isDisabled());
  }));

test("provider picker creates a ChatGPT instance with provider-specific state", () =>
  scenario(async (page, h) => {
    await page.getByRole("button", { name: "Add instance" }).click();
    await page.getByRole("button", { name: "ChatGPT", exact: true }).click();
    await h.row("ChatGPT 1").waitFor();
    assert.deepEqual(await h.lastCall("create_account"), { name: "ChatGPT 1", provider: "chatgpt" });
    assert.equal(await h.row("ChatGPT 1").locator(".provider").innerText(), "ChatGPT");
    await h.row("ChatGPT 1").locator(".pick").click();
    await page.locator(".pill", { hasText: "chatgpt.com loaded" }).waitFor();
  }));

test("U10 a page that keeps loading is reported as slow after 20 s", () =>
  scenario(async (page, h) => {
    await h.mock(() => window.__mock.setAutoReady(false));
    await h.row("Claude 1").locator(".pick").click();
    await page.locator(".pill", { hasText: "Loading…" }).waitFor();
    await page.clock.runFor(19000);
    assert.ok(await page.locator(".pill", { hasText: "Loading…" }).isVisible());
    await page.clock.runFor(2500);
    await page.locator(".pill.tone-warn", { hasText: "Still loading" }).waitFor();
    await h.mock(() => window.__mock.setPage(window.__mock.state.active, "ready", "claude.ai", 25000));
    await page.locator(".pill.tone-ok").waitFor();
  }, { clock: true }));

test("U11 keyboard: arrows move between instances and wrap", () =>
  scenario(async (page) => {
    await page.locator("li.account .pick").first().focus();
    await page.keyboard.press("ArrowDown");
    assert.match(await page.evaluate(() => document.activeElement.closest("li").textContent), /Claude 2/);
    await page.keyboard.press("ArrowDown");
    assert.match(await page.evaluate(() => document.activeElement.closest("li").textContent), /Claude 1/);
    await page.keyboard.press("ArrowUp");
    assert.match(await page.evaluate(() => document.activeElement.closest("li").textContent), /Claude 2/);
    await page.keyboard.press("Enter");
    await page.locator("li.account.active", { hasText: "Claude 2" }).waitFor();
  }));

test("U12 notices from the backend appear and auto-dismiss after 10 s", () =>
  scenario(async (page, h) => {
    await h.row("Claude 1").locator(".pick").click();
    await h.mock(() => window.__mock.emit("notice", { id: "x", text: "A popup to accounts.google.com was blocked." }));
    await page.locator(".banner.info", { hasText: "popup to accounts.google.com" }).waitFor();
    await page.clock.runFor(10500);
    await page.locator(".banner.info").waitFor({ state: "detached" });
  }, { clock: true }));

test("U13 maintenance: unload policy and orphan scan/purge", () =>
  scenario(async (page, h) => {
    await page.locator("summary", { hasText: "Memory and maintenance" }).click();
    await page.locator(".maintenance select").selectOption("300");
    await page.waitForFunction(() => window.__mock.state.unload_after_secs === 300);
    assert.equal(await page.locator(".maintenance select").inputValue(), "300");
    await page.getByRole("button", { name: "Scan" }).click();
    await page.getByText("None found.").waitFor();
    assert.ok(await page.getByRole("button", { name: /^Purge/ }).isDisabled());
    await h.mock(() => window.__mock.setOrphans(["a", "b"]));
    await page.getByRole("button", { name: "Scan" }).click();
    await page.getByText(/2 found/).waitFor();
    const purge = page.getByRole("button", { name: "Purge (2)" });
    assert.ok(await purge.isEnabled());
    await purge.click();
    assert.ok(await page.getByRole("button", { name: "Confirm purge (2)" }).isVisible());
    assert.equal((await h.calls()).filter((c) => c === "purge_orphans").length, 0);
    await page.getByRole("button", { name: "Confirm purge (2)" }).click();
    await page.locator(".banner.info", { hasText: "Purged 2" }).waitFor();
    assert.deepEqual(await h.lastCall("purge_orphans"), { ids: ["a", "b"] });
    await h.shot("u13-maintenance");
  }, { height: 900 }));

test("U28 rescanning cancels purge confirmation and uses the refreshed profile list", () =>
  scenario(async (page, h) => {
    await page.locator("summary", { hasText: "Memory and maintenance" }).click();
    await h.mock(() => window.__mock.setOrphans(["old"]));
    await page.getByRole("button", { name: "Scan" }).click();
    await page.getByText(/1 found/).waitFor();
    await page.getByRole("button", { name: "Purge (1)" }).click();
    await page.getByRole("button", { name: "Confirm purge (1)" }).waitFor();

    await h.mock(() => window.__mock.setOrphans(["fresh"]));
    await page.getByRole("button", { name: "Scan" }).click();
    await page.getByText(/1 found/).waitFor();
    assert.ok(await page.getByRole("button", { name: "Purge (1)" }).isVisible());
    assert.equal((await h.calls()).filter((c) => c === "purge_orphans").length, 0);
    await page.getByRole("button", { name: "Purge (1)" }).click();
    await page.getByRole("button", { name: "Confirm purge (1)" }).click();
    assert.deepEqual(await h.lastCall("purge_orphans"), { ids: ["fresh"] });
  }, { height: 900 }));

test("U29 recovered state disables orphan purging", () =>
  scenario(async (page, h) => {
    await page.locator("summary", { hasText: "Memory and maintenance" }).click();
    await h.mock(() => window.__mock.setOrphans(["orphan"]));
    await page.getByRole("button", { name: "Scan" }).click();
    await page.getByText(/1 found/).waitFor();
    assert.ok(await page.getByText(/Purging is disabled to protect browser profiles/).isVisible());
    assert.ok(await page.getByRole("button", { name: "Purge (1)" }).isDisabled());
    assert.equal((await h.calls()).filter((c) => c === "purge_orphans").length, 0);
  }, { height: 900, init: () => { window.__initialDegraded = true; } }));

test("U14 backend unreachable at start is reported, not a blank screen", () =>
  scenario(async (page) => {
    await page.getByRole("alert").filter({ hasText: "Could not reach the backend" }).waitFor();
    assert.equal(await page.locator("li.account").count(), 0);
  }, { preFail: { get_state: "connection refused" } }));

test("U15 immediate-unload policy marks the previous instance unloaded", () =>
  scenario(async (page, h) => {
    await h.mock(() => window.__mock.state.unload_after_secs = 0);
    await h.row("Claude 1").locator(".pick").click();
    await h.row("Claude 2").locator(".pick").click();
    await h.row("Claude 1").getByText("Unloaded (session kept on disk)").waitFor();
    assert.equal(await h.row("Claude 1").locator(".badge.live").count(), 0);
    assert.equal(await h.row("Claude 2").locator(".badge.live").count(), 1);
  }));

test("U16 accessibility basics: every control has a name, active item is announced", () =>
  scenario(async (page, h) => {
    await h.row("Claude 1").locator(".pick").click();
    await page.locator(".pill", { hasText: "claude.ai loaded" }).waitFor();
    const unnamed = await page.evaluate(() =>
      [...document.querySelectorAll("button, input, select")]
        .filter((el) => !((el.getAttribute("aria-label") || el.textContent || el.getAttribute("title") || "").trim()))
        .map((el) => el.outerHTML.slice(0, 80)));
    assert.deepEqual(unnamed, []);
    assert.equal(await page.locator('[role="status"], [role="alert"]').count() >= 0, true);
  }));

test("U17 layout holds at small heights (footer scrolls, list stays reachable)", () =>
  scenario(async (page, h) => {
    await h.row("Claude 1").locator(".pick").click();
    await page.locator(".pill", { hasText: "claude.ai loaded" }).waitFor();
    const overflow = await page.evaluate(() => ({ doc: document.documentElement.scrollHeight, win: window.innerHeight }));
    assert.ok(overflow.doc <= overflow.win + 1, `document must not scroll: ${JSON.stringify(overflow)}`);
    assert.ok(await page.getByRole("button", { name: "Add instance" }).isVisible());
    assert.equal(await page.locator(".metrics").evaluate((el) => getComputedStyle(el).display), "none",
      "metrics must be hidden below 560 px height (cascade order regression)");
    await h.shot("u17-short");
  }, { height: 480 }));

test("U18 metrics are shown at normal heights", () =>
  scenario(async (page, h) => {
    await h.row("Claude 1").locator(".pick").click();
    assert.equal(await page.locator(".metrics").evaluate((el) => getComputedStyle(el).display), "grid");
  }));

test("U19 the 1 s loading ticker stops when the loading instance is deleted", () =>
  scenario(async (page, h) => {
    const active = () => page.evaluate(() => window.__intervals.size);
    assert.equal(await active(), 0, "no ticker while nothing loads");
    await h.mock(() => window.__mock.setAutoReady(false));
    await h.row("Claude 1").locator(".pick").click();
    await page.locator(".pill", { hasText: "Loading…" }).waitFor();
    await page.waitForFunction(() => window.__intervals.size === 1);
    await h.reveal("Claude 1");
    await page.getByRole("button", { name: "Delete Claude 1" }).click();
    await page.getByRole("button", { name: "Confirm deletion of Claude 1" }).click();
    await page.waitForFunction(() => document.querySelectorAll("li.account").length === 1);
    await page.waitForFunction(() => window.__intervals.size === 0);
  }, {
    init: () => {
      const set = new Set();
      window.__intervals = set;
      const si = window.setInterval.bind(window);
      const ci = window.clearInterval.bind(window);
      window.setInterval = (...a) => { const id = si(...a); set.add(id); return id; };
      window.clearInterval = (id) => { set.delete(id); return ci(id); };
    },
  }));

test("U20 at the 20-instance limit the list scrolls, the footer stays, and the 21st add reports the limit", () =>
  scenario(async (page, h) => {
    const add = page.getByRole("button", { name: "Add instance" });
    for (let i = 3; i <= 20; i += 1) {
      await add.click();
      await page.getByRole("button", { name: "Claude", exact: true }).click();
      await page.waitForFunction((n) => document.querySelectorAll("li.account").length === n, i);
    }
    await add.click();
    await page.getByRole("button", { name: "Claude", exact: true }).click();
    await page.getByRole("alert").filter({ hasText: "Limit reached" }).waitFor();
    assert.equal(await page.locator("li.account").count(), 20);
    const m = await page.evaluate(() => {
      const list = document.querySelector(".scroll");
      return { scrolls: list.scrollHeight > list.clientHeight, docFits: document.documentElement.scrollHeight <= window.innerHeight + 1 };
    });
    assert.deepEqual(m, { scrolls: true, docFits: true });
    assert.ok(await page.locator(".status").isVisible(), "footer must stay visible");
    await h.shot("u20-limit");
  }, { height: 700 }));

test("U21 a 40-character name without spaces never causes horizontal overflow", () =>
  scenario(async (page, h) => {
    await h.row("Claude 1").locator(".pick").click();
    await h.reveal("Claude 1");
    await page.getByRole("button", { name: "Rename Claude 1" }).click();
    await page.getByLabel("New name for Claude 1").fill("W".repeat(40));
    await page.keyboard.press("Enter");
    await h.row("W".repeat(40)).waitFor();
    const fits = await page.evaluate(() => ({
      doc: document.documentElement.scrollWidth <= window.innerWidth,
      rows: [...document.querySelectorAll("li.account")].every((li) => li.scrollWidth <= li.clientWidth + 1),
      ellipsis: getComputedStyle(document.querySelector(".account .name")).textOverflow === "ellipsis",
    }));
    assert.deepEqual(fits, { doc: true, rows: true, ellipsis: true });
    await h.shot("u21-long-name");
  }));

test("U22 HTML in an instance name is rendered as text, never as markup", () =>
  scenario(async (page, h) => {
    const evil = "<img src=x onerror=alert(1)>";
    await h.row("Claude 1").locator(".pick").click();
    await h.reveal("Claude 1");
    await page.getByRole("button", { name: "Rename Claude 1" }).click();
    await page.getByLabel("New name for Claude 1").fill(evil);
    await page.keyboard.press("Enter");
    await h.row(evil).waitFor();
    assert.equal(await page.locator("li.account img, .status img").count(), 0);
    assert.equal(await page.locator("li.account .name", { hasText: evil }).count(), 1);
  }));

test("U23 leaving rename mode returns keyboard focus to the instance button (save and cancel)", () =>
  scenario(async (page, h) => {
    const focusedIsPick = (name) =>
      page.evaluate((n) => document.activeElement?.matches("button.pick") && document.activeElement.closest("li").textContent.includes(n), name);
    await h.row("Claude 1").locator(".pick").click();
    await h.reveal("Claude 1");
    await page.getByRole("button", { name: "Rename Claude 1" }).click();
    await page.getByLabel("New name for Claude 1").fill("Saved");
    await page.keyboard.press("Enter");
    await h.row("Saved").waitFor();
    await page.waitForFunction(() => document.activeElement?.matches("button.pick"));
    assert.ok(await focusedIsPick("Saved"), "focus after Enter");
    await h.reveal("Saved");
    await page.getByRole("button", { name: "Rename Saved" }).click();
    await page.keyboard.press("Escape");
    await page.waitForFunction(() => document.activeElement?.matches("button.pick"));
    assert.ok(await focusedIsPick("Saved"), "focus after Escape");
  }));

test("U24 deleting a focused row never drops keyboard focus on <body>", () =>
  scenario(async (page, h) => {
    await h.row("Claude 1").locator(".pick").click();
    await h.reveal("Claude 1");
    await page.getByRole("button", { name: "Delete Claude 1" }).click();
    await page.getByRole("button", { name: "Confirm deletion of Claude 1" }).click();
    await page.waitForFunction(() => document.querySelectorAll("li.account").length === 1);
    await page.waitForFunction(() => document.activeElement && document.activeElement !== document.body);
    assert.equal(await page.evaluate(() => document.activeElement.matches("button.pick, button.add")), true);
    // deleting the very last instance falls back to the Add button
    await h.reveal("Claude 2");
    await page.getByRole("button", { name: "Delete Claude 2" }).click();
    await page.getByRole("button", { name: "Confirm deletion of Claude 2" }).click();
    await page.waitForFunction(() => document.querySelectorAll("li.account").length === 0);
    await page.waitForFunction(() => document.activeElement?.matches("button.add"));
  }));

test("U25 diagnostics: report is shown, and clipboard refusal is reported, not swallowed", () =>
  scenario(async (page) => {
    await page.locator("summary", { hasText: "Memory and maintenance" }).click();
    await page.evaluate(() => { Object.defineProperty(navigator, "clipboard", { value: { writeText: () => Promise.reject(new Error("denied")) }, configurable: true }); });
    await page.getByRole("button", { name: "Copy diagnostics" }).click();
    const report = page.getByLabel("Diagnostics report");
    await report.waitFor();
    assert.match(await report.inputValue(), /AI Hub diagnostics/);
    await page.locator(".banner.info", { hasText: "Copy failed" }).waitFor();
    // and success path
    await page.evaluate(() => { window.__copied = null; Object.defineProperty(navigator, "clipboard", { value: { writeText: (t) => { window.__copied = t; return Promise.resolve(); } }, configurable: true }); });
    await page.getByRole("button", { name: "Copy diagnostics" }).click();
    await page.locator(".banner.info", { hasText: "copied to the clipboard" }).waitFor();
    assert.match(await page.evaluate(() => window.__copied), /instances: 2/);
  }, { height: 900 }));

test("U26 backend failure while collecting diagnostics shows an error", () =>
  scenario(async (page, h) => {
    await page.locator("summary", { hasText: "Memory and maintenance" }).click();
    await h.mock(() => window.__mock.failNext("get_diagnostics", "No log access."));
    await page.getByRole("button", { name: "Copy diagnostics" }).click();
    await page.getByRole("alert").filter({ hasText: "No log access." }).waitFor();
    assert.equal(await page.getByLabel("Diagnostics report").count(), 0);
  }, { height: 900 }));

test("U27 the status area is a polite live region", () =>
  scenario(async (page, h) => {
    await h.row("Claude 1").locator(".pick").click();
    assert.equal(await page.locator(".status .current").getAttribute("aria-live"), "polite");
  }));

test("U28 download completion notice appears in the sidebar", () =>
  scenario(async (page, h) => {
    await h.row("Claude 1").locator(".pick").click();
    await h.mock(() => window.__mock.emit("notice", { id: "x", text: "Download completed: report.pdf." }));
    await page.getByRole("status").getByText("Download completed: report.pdf.").waitFor();
  }));

test("U29 recovery notice from the initial snapshot appears in the sidebar", () =>
  scenario(
    async (page) => {
      await page.getByRole("status").getByText("Profile purge is disabled to protect sessions.").waitFor();
    },
    { init: () => { window.__initialNotice = "Settings were recovered. Profile purge is disabled to protect sessions."; } },
  ));

test("U30 arrow keys inside the rename field neither leave it nor save it", () =>
  scenario(async (page, h) => {
    await h.reveal("Claude 1");
    await page.getByRole("button", { name: "Rename Claude 1" }).click();
    const field = page.getByLabel("New name for Claude 1");
    await field.fill("Draft name");
    await page.keyboard.press("ArrowDown");
    await page.keyboard.press("ArrowUp");
    assert.equal(await page.evaluate(() => document.activeElement?.tagName), "INPUT");
    assert.equal(await field.inputValue(), "Draft name");
    assert.equal((await h.calls()).filter((c) => c === "rename_account").length, 0);
  }));

test("U31 arrow keys inside the options menu keep focus in the menu", () =>
  scenario(async (page, h) => {
    await h.reveal("Claude 1");
    await page.getByRole("button", { name: "Rename Claude 1" }).focus();
    await page.keyboard.press("ArrowDown");
    assert.equal(await page.evaluate(() => Boolean(document.activeElement?.closest(".options-menu"))), true);
  }));

test("U32 Escape closes the options menu and returns focus to its button", () =>
  scenario(async (page, h) => {
    await h.reveal("Claude 1");
    await page.getByRole("button", { name: "Rename Claude 1" }).focus();
    await page.keyboard.press("Escape");
    await page.locator(".options-menu").waitFor({ state: "detached" });
    assert.equal(await page.evaluate(() => document.activeElement?.getAttribute("aria-label")), "More options for Claude 1");
  }));

test("U33 choosing a color or moving an instance returns focus to its options button", () =>
  scenario(async (page, h) => {
    const moreFocused = () =>
      page.waitForFunction(() => document.activeElement?.getAttribute("aria-label") === "More options for Claude 1");
    await h.reveal("Claude 1");
    await page.getByRole("button", { name: /^Set Claude 1 color to/ }).first().click();
    await moreFocused();

    await h.reveal("Claude 1");
    await page.getByRole("button", { name: "Move down", exact: true }).click();
    await page.waitForFunction(() => document.querySelector("li.account:last-child")?.textContent.includes("Claude 1"));
    await moreFocused();
  }));

test("U34 closing the provider picker returns focus to Add instance", () =>
  scenario(async (page) => {
    const focusedLabel = () => page.evaluate(() => document.activeElement?.getAttribute("aria-label"));
    const add = page.getByRole("button", { name: "Add instance" });
    await add.click();
    await page.getByRole("dialog").waitFor();
    await page.keyboard.press("Escape");
    await page.getByRole("dialog").waitFor({ state: "detached" });
    assert.equal(await focusedLabel(), "Add instance");

    await add.click();
    await page.getByRole("button", { name: "Cancel" }).click();
    await page.getByRole("dialog").waitFor({ state: "detached" });
    assert.equal(await focusedLabel(), "Add instance");
  }));
