# AI Hub (Windows) - v0.0.2

One native window, one React sidebar, and one **child WebView2 per AI instance**, each in its own
WebView2 **named profile** (`profile_identifier`). The provider instances open provider websites only: no API, no iframe,
no credential storage, no automated login, no user-agent spoofing. The separate **AI Companion** window is the
only part that talks to an AI provider API (§13).

> **Honest status.** Rust compilation/tests and the UI suite have been run on Windows. The UI tests use
> a mock backend; real provider/WebView2 sign-in, session restoration and download behavior still need
> manual verification.

## 1. What it does

| Area | Implemented |
|---|---|
| Window | One native window. Fixed-width React sidebar (260 px, or a 68 px icon rail) + one content webview per instance. Layout follows resize, minimise and DPI change. |
| Instances | Create, rename (inline), recolour from a palette, reorder, delete (two-step confirm). Max 20. Names are validated (trimmed, 40 chars). Automatic colours are spread out; palette colours are user-selected. |
| Isolation | Every instance = its own WebView2 profile, id = the account UUID. Remote pages get **no Tauri IPC** (the capability only targets the local `ui` webview). |
| Persistence | `state.json` (serialized atomic writes, `.bak` backup, corrupt-file copy, and v1 `accounts.json` migration). An unreadable file stops startup instead of silently creating accounts. |
| Switching | Other instances are hidden (`hide`) or closed depending on the unload policy; focus goes to the page so you can type immediately. Concurrent switches are serialised, stale snapshots are ignored, and the janitor never unloads the active instance. |
| Memory policy | Keep hidden (default) / unload after 5 min / after 15 min / immediately. Login survives unloading because it lives in the profile on disk. |
| Status | Loading indicator, "slow" after 20 s, sign-in/Google/other/error states, last switch time, page load time, live view count. |
| Providers | Claude, ChatGPT, Gemini, Perplexity, Copilot, Grok, DeepSeek, Le Chat, Meta AI, Poe and HuggingChat. Each instance retains its provider and opens its home page in an isolated profile. |
| Auth helpers | **Open in browser** (default browser, separate session). **Paste a provider link** (e.g. an email sign-in link) to open it *inside* the instance, so the session lands in the right profile. Only https links on that provider's allowlisted service domains are accepted. |
| Links / popups | HTTPS links opened by `target=_blank` use the default browser; Google sign-in and non-HTTPS popups are blocked with distinct notices. In-page navigation allows only `https:`, `http:`, `about:` and `blob:` schemes so sign-in redirects can work. |
| Privacy | Only the **host** of a page is sent to the UI or logged (paths/queries/fragments can hold sign-in tokens). |
| Cleanup | Deleting an instance clears its data and deletes its profile (with retries). Maintenance rechecks scanned orphan IDs before deletion, requires a second confirmation, and disables purge when state is degraded. |
| Persistence notices | A state write failure is shown without falsely reporting that an already-applied action was rolled back. |
| Robustness | Single-instance plugin (two app copies would fight over profiles), poisoned-lock recovery, documented lock discipline, creation failure leaves a visible error state. |
| Metrics | `metrics.log` (switch/load timings) + `BENCHMARK.ps1` (RAM/CPU/latency/disk). |
| Window | Last window size is saved on close and restored (clamped to sane bounds). Position and maximised state are not saved. |
| Support | Maintenance > **Copy diagnostics**: versions, WebView2 runtime, settings, per-instance state and the last log lines. Instance names and the user's home-directory path are omitted; falls back to a selectable text box if the clipboard is refused. |
| Accessibility | Focus returns to the instance after rename, never falls on `<body>` after delete, status area is a polite live region, all controls are named, text contrast >= 4.5:1 (tested). |

Not included in this version: themes, animations beyond status feedback, settings screens, favourites, history,
keyboard shortcuts across webviews, window-position persistence, Android.

### Session recovery and application identity

Do not change `identifier` in `src-tauri/tauri.conf.json`: it determines where the account list and
WebView2 sessions are stored. `npm run verify` checks it against `scripts/identity.json`.
The current pin migrates data from the previous `dev.aihub.poc` identifier into `dev.aihub` at
startup, without deleting the old folders or overwriting destination data. If a destination already
contains state or WebView2 profiles, that copy is skipped, a sidebar warning is shown, and profile
purging is disabled to protect untracked sessions. Other migration errors are logged to
`startup-error.log` and stop startup.

If `state.json` is corrupt, the original is preserved as `state.json.corrupt-<timestamp>`; if valid,
the previous state is backed up as `state.json.bak`. Recovered state is marked degraded and profile
purging stays disabled until an intact state file is restored from the backup. While the state is marked degraded,
`state.json.bak` is not rewritten, so it keeps the last intact state. Do not use
Maintenance > Purge while recovering sessions. Otherwise, Purge only removes profiles from the most
recent scan that are still orphaned at execution time, and requires a second confirmation; scanning
again cancels that confirmation.

## 2. Architecture

```
src-tauri/src/main.rs   window + webviews, state, commands, janitor (unload policy)
src-tauri/src/logic.rs  pure helpers + Rust unit tests (classify, link validation, names, hues, window clamp)
crates/ai-hub-logic/   pure policy, reliable state I/O, and legacy profile migration
src-tauri/src/compat.rs the ONLY place that calls the profile-management APIs whose signatures are unverified
src/api.ts              typed invoke/listen layer (mirrors Rust structs)
src/hooks/useHub.ts     all UI state and actions; revision-gates snapshots
src/components/*        Sidebar, AccountList/Item, StatusPanel, Maintenance, Icon
src/styles/*.scss       tokens, base, sidebar, accounts, status, responsive (last on purpose), OLED dark
scripts/check-contract.mjs   static Rust<->TS contract check
scripts/check-identity.mjs   guards the persisted Tauri application identifier
scripts/check-tracked.mjs    fails if git tracks build output (target/, node_modules/, dist/), binaries or huge files
scripts/identity.json        current and legacy identifiers used by checks and startup migration
tests/*.test.*          unit tests (frontend logic, WCAG contrast guard on the SCSS tokens)
tests/ui/               Playwright UI tests + mock Tauri backend (real React app in Chromium)
.github/workflows/ci.yml  Ubuntu (verify, build, UI tests) + Windows (cargo test, release build)
BENCHMARK.ps1           measurements
```

Window = `[ ui webview (local React) | acc-<uuid> webview (selected provider, own profile) ]`.
Tauri APIs used: `profile_identifier` (stable since 2.13, Windows = WebView2 named profile),
`Window::add_child` / `WebviewBuilder` / `Manager::webviews` (**`unstable` feature**, desktop only).

## 2a. API verification

`docs/API-VERIFICATION.md` lists every Tauri call with its evidence level. Verified on docs.rs `tauri 2.13.0`: `WebviewBuilder::new`,
`profile_identifier`, `on_navigation`, `on_new_window` (incl. `NewWindowResponse::Deny`), `on_page_load`, `Window::add_child`,
`WindowBuilder::new`, the `unstable` requirement and the Windows deadlock rule (async commands only). Still unverified: the exact signatures of
`remove_profile` / `fetch_profile_identifiers` (isolated in `compat.rs`), `Webview` method arguments, `Manager`/`Emitter` helpers, `tauri::webview_version`.

## 2b. Security model

| Concern | Measure | Status |
|---|---|---|
| Remote content reaching native APIs | The capability targets only the local `ui` webview; provider pages get **no Tauri IPC**. | By config, not runtime-verified |
| Account isolation | One WebView2 named profile per account (UUID). Cookies, storage, cache are never shared. | NOT RUN (T1) |
| Credentials | The provider instances read, store, log or send no password, token or cookie, and there is no backend. The only network code of our own is the AI Companion HTTP client (Rust, §13): it sends the user's chat messages to the provider the user configured **and consented to**; its API key lives in the Windows Credential Manager (never in a file, never logged, never returned to the UI). | By design (code review) + Rust tests with fake local servers; Windows checks in `docs/COMPANION.md` §9 |
| Sign-in tokens in URLs | Only the host of a page leaves the webview layer (UI, logs). Pasted sign-in links are validated (https + Anthropic hosts) and never logged. | Unit-tested logic (Rust test NOT RUN; UI mock tested) |
| Dangerous navigation | Only `https:`, `http:`, `about:` and `blob:` navigations are allowed in instances; non-HTTPS popups are blocked; HTTPS external links open in the default browser except Google sign-in. | Not runtime-verified |
| Local UI hardening | Production CSP blocks objects, base URL changes, form submissions and framing; React escapes instance names; names are length/control/bidi-format validated server-side. | CSP still needs release verification |
| Bypassing site rules | None: no user-agent spoofing, no proxy, no CAPTCHA/MFA handling. Blocked flows are reported, with a browser fallback. | By design |
| Data removal | Delete = clear browsing data + delete profile (retried) + orphan scan. | NOT RUN (T7) |
| Local files | `state.json` (names, colours, active id, policy) and `metrics.log` (ids, timings, hosts). No secrets. | By design |

## 3. Prerequisites (Windows 10/11)

- Rust >= 1.92, MSVC toolchain, Visual Studio Build Tools (C++ workload)
- Node.js >= 22.6 (>= 20 is enough to run the app; the `npm test` script uses `--experimental-strip-types`)
- WebView2 Runtime, Evergreen, kept up to date (profiles need >= 101)

## 4. Install, run, build

```powershell
npm install
npm run verify                        # contract, lock, identity, providers, tracked files, typecheck, lint, and unit tests
npm run test:ui                       # real React app in Chromium vs a mock backend (needs: npx playwright install chromium)
npm run test:rust                     # persistence/migration and backend recovery tests (needs Rust)
npm run tauri dev                     # development (hot reload for the sidebar)
npm run tauri build -- --no-bundle    # release exe: src-tauri\target\release\ai-hub.exe
```

`.github/workflows/ci.yml` runs all of this on GitHub (Ubuntu for frontend + UI tests with the real Sass, Windows for
`cargo test` and the release build). If you have no local Rust, pushing the project is the quickest way to see compile errors.
Lock files are committed (`package-lock.json`, `crates/ai-hub-logic/Cargo.lock`, `src-tauri/Cargo.lock`): `npm ci` and the
`--locked` cargo commands use them, and `npm run check:lock` keeps each `Cargo.lock` in step with its `Cargo.toml`.

Locations (expected, confirm with `.\BENCHMARK.ps1 -DiskUsage`):
settings and `metrics.log` in `%APPDATA%\dev.aihub\`, WebView2 data in `%LOCALAPPDATA%\dev.aihub\EBWebView\`.

## 5. Using it

1. Click an instance: its selected provider loads in its own profile. Sign in once; the session persists.
2. Click another: it appears in the same window. Hidden instances keep their page state (default policy).
3. Open an instance's options menu for Rename, Colour, Move up/down and Delete. Delete asks for a second click (expires in 4 s).
4. Collapse the sidebar with the panel button for an icon rail.
5. Email sign-in: if the emailed link opens in your normal browser, copy it and paste it into the
   "Paste a provider link" box of the right instance.
6. Google sign-in may be refused inside a WebView (Google's policy). Do not work around it: use email
   sign-in or **Browser** (that session is separate from the instance).

## 6. Manual test protocol (Windows)

Run in order; record results in section 8. Mark **FAIL** with the exact observation, never "PASS" from memory.

| # | Test | Procedure | Pass criterion |
|---|---|---|---|
| T1 | Isolation | Sign in account A in instance 1, B in instance 2. Switch 10 times. | Each instance always shows its own account; no cross-login. |
| T2 | Persistence | Quit (check Task Manager for leftovers), relaunch, open each instance. | Still signed in to the same account each; last active instance reopens. |
| T3 | Switching | Switch repeatedly; check Alt-Tab / taskbar. | Single OS window; `Last switch` shown; no flicker. |
| T4a | Email sign-in | Sign in with email in a fresh instance (use the paste box if needed). | Reaches the chat inside the instance. |
| T4b | Google sign-in | "Continue with Google". Record: works / `disallowed_useragent` / popup message. | Any outcome is valid if recorded. Do not bypass. |
| T5 | Memory | `.\BENCHMARK.ps1 -Label "<scenario>" -SettleSec 60` for: no instance, 1, 2 (keep), 2 (unload immediately), 5. | CSV rows recorded. Compare policies. |
| T6 | Multi-webview | Resize, maximise, minimise/restore, move between monitors/DPI, collapse sidebar. | Sidebar fixed, content fills the rest, no stale sizes. |
| T7 | Delete purges | Note `-DiskUsage`, delete a used instance, wait ~10 s, `-DiskUsage` again, then Maintenance > Scan. | Folder gone or reported; Scan finds 0. Re-creating gives a signed-out instance. |
| T8 | Single instance | Start the exe twice. | Second start focuses the first. |
| T9 | Link paste | Paste a valid and an invalid link (http, other domain). | Valid navigates inside the instance; invalid shows an error. |
| T10 | Unload keeps login | Policy "Immediately", switch away and back. | Page reloads, still signed in. |
| T11 | Failure state | Disconnect the network, refresh. | Error or slow state visible; recovers after reconnect + Refresh. **Record exactly what the sidebar says**: WebView2 may report the original URL for a failed load, in which case the page is wrongly classified as loaded (see limitation 4). |
| T12 | Deadlock check | Add 5 instances quickly, select each rapidly. | App stays responsive. |
| T13 | Window size | Resize, close, relaunch. Also hand-edit `state.json` with absurd sizes (e.g. 1, 99999999). | Size restored; absurd values clamped (720x480 min). |
| T14 | Diagnostics | Maintenance > Copy diagnostics, paste in a text editor. | Report present, no instance names; WebView2 version shown (or `unknown (...)`). |
| T15 | In-page clipboard | In an instance, use the provider's own Copy button on a reply or code block, then paste elsewhere. | Copy works. If not, see `docs/API-VERIFICATION.md` (`enable_clipboard_access`). |
| T16 | Downloads | Trigger a file/artifact download from the provider. | Completes with the WebView2 default behaviour and shows a success/failure notice in the sidebar. |

## 7. Troubleshooting

| Symptom | Likely cause / action |
|---|---|
| Compile error on `remove_profile` / `fetch_profile_identifiers` | Fix **only `src-tauri/src/compat.rs`**: every call goes through its two functions. Both APIs exist in Tauri 2.13.0 (release notes); their exact signatures are unverified, assumed `async` + `[u8; 16]` by analogy with the deprecated `fetch_data_store_identifiers`. JS twins `removeProfile` / `fetchProfileIdentifiers` also exist (they would need a `core:app` permission). |
| Compile error on `tauri::webview_version()` | Used only by `get_diagnostics`; replace with a literal "unknown". |
| `icons/icon.ico not found` | `npx tauri icon <png>` to regenerate. |
| `frontendDist ../dist doesn't exist` | Run `npm run build` once (or use `tauri build`). |
| Blank sidebar in the release build only | Production CSP in `tauri.conf.json`. Set `"csp": null` to confirm, then relax precisely. |
| Instance webview never appears | Check `%APPDATA%\dev.aihub\metrics.log` for `restore-failed`; the sidebar shows the error banner. Confirm WebView2 >= 101. |
| Port 1420 busy | Change it in `vite.config.ts` **and** `tauri.conf.json` (`devUrl`). |
| Google refuses sign-in | Expected on some setups. Use email sign-in / Browser. |
| Emailed link logs in the wrong place | It opened in your browser: paste it in the instance's link box instead. |
| Profile not deleted | Close the instance first; use Maintenance > Scan then Purge. If Scan reports >= 1 on a clean install, do **not** purge and report it (it might be listing a non-account profile). |
| SmartScreen warning | The exe is unsigned. |
| `npm test` fails on old Node | Needs Node >= 22.6. |

## 8. Results

### Verified in the current Windows environment

| Check | Result | Notes |
|---|---|---|
| `npm run verify` | **PASS** (19 JS tests) | Contract, Cargo lock, identity pin, strict TypeScript, ESLint and unit tests. |
| `npm run build` | **PASS** | Production Vite build, including Sass compilation. |
| `npm run test:ui` | **PASS** (31 UI tests) | Real React app in headless Chromium with a mock backend; not a WebView2 integration test. Includes purge confirmation, rescanning and degraded-state guards. |
| `cargo test --manifest-path crates/ai-hub-logic/Cargo.toml` | **PASS** (21 tests) | Pure persistence, migration, navigation, purge and name logic. |
| `cargo test --manifest-path src-tauri/Cargo.toml` | **PASS** (9 tests) | Backend startup recovery and helper tests. |
| `cargo check --manifest-path src-tauri/Cargo.toml` | **PASS** | Compiled the Tauri backend on Windows. |
| `cargo clippy --manifest-path crates/ai-hub-logic/Cargo.toml --all-targets -- -D warnings` | **PASS** | Pure logic crate, warnings denied. |
| `cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings` | **PASS** | Windows Rust backend compiles with warnings denied. |
| Tauri config / capability checks | **PASS** | Backend compilation validated the current Tauri configuration and capability permissions. |

### Still requires manual WebView2 / release verification

| Check | Result |
|---|---|
| Release packaging and production CSP in the actual Tauri WebView2 window | **NOT RUN** |
| `BENCHMARK.ps1` execution (all modes) | **NOT RUN** |
| T1 Isolation | **NOT RUN** |
| T2 Persistence | **NOT RUN** |
| T3 Switching | **NOT RUN** |
| T4a Email sign-in | **NOT RUN** |
| T4b Google sign-in | **NOT RUN** |
| T5 Memory (1/2/5 sessions, policies) | **NOT RUN** |
| T6 Multi-webview layout | **NOT RUN** |
| T7 Delete purges profile | **NOT RUN** |
| T8 Single instance | **NOT RUN** |
| T9 Link paste | **NOT RUN** |
| T10 Unload keeps login | **NOT RUN** |
| T11 Failure state | **NOT RUN** |
| T12 Rapid switching / deadlock | **NOT RUN** |
| T13 Window size persistence | **NOT RUN** |
| T14 Diagnostics report | **NOT RUN** |
| T15 In-page Copy button | **NOT RUN** |
| T16 Downloads | **NOT RUN** |

## 9. Known limitations and open risks

1. **Never compiled.** Expect a few compile errors; the riskiest spots are `remove_profile` / `fetch_profile_identifiers`
   (async + by-value `[u8;16]` inferred by analogy) and closure types for `on_new_window` / `on_navigation`.
2. **`unstable` multiwebview.** Can break on any Tauri minor release; pin the exact version once it works
   (`tauri = "=2.13.x"`). Desktop only.
3. **Status text lives in the sidebar**: a child webview cannot be overlaid by React, so errors cannot appear over the provider page.
4. **Classification is heuristic** (provider host/path based). A loaded provider page is not proof of being signed in, and a *failed* navigation could be classified as loaded if WebView2 reports the original URL instead of an error page (the page-load event has no success flag). T11 will show which it is; a fix would need an injected in-page probe or another signal.
5. **Popups unsupported.** A sign-in flow that needs `window.open` will fail with a visible message.
6. **Unloading loses an in-progress streamed answer** from view (the conversation stays on the provider site).
7. **No cross-webview keyboard shortcuts** (focus is inside the page; global shortcuts need another plugin).
8. **Orphan detection** assumes `fetch_profile_identifiers` lists only profiles created via `profile_identifier`; untested.
9. Window position and maximised state are not persisted (size is); no code signing; no installer (`bundle.active=false`).
10. Possible terms-of-service considerations of using several accounts are the user's responsibility; nothing here evades limits.

## 10. Android feasibility (research only, nothing built)

- Tauri multiwebview (`add_child`) is **desktop only**: Tauri cannot host several webviews in one Android window.
- AndroidX WebKit offers `Profile` / `ProfileStore` (separate cookies/storage per profile), but it requires the
  `MULTI_PROFILE` feature on the device's WebView (runtime check) and must be applied before content loads.
- Google blocks OAuth inside Android WebView by policy: plan on email sign-in in-app; Google via Custom Tab does **not** share the in-app profile.
- Unverified: whether every provider works fully in named profiles; whether profiles survive restarts on all devices. Provider home/auth URLs also need periodic verification.
- **Recommended Android design:** a native Kotlin app (Activity) with one WebView per profile, the React UI bundled as local
  assets and served by `WebViewAssetLoader` in a separate bottom-bar/drawer WebView, talking to Kotlin through
  `addJavascriptInterface` (same `api.ts` surface behind an adapter). Reused: React UI, account model, `logic` rules (re-implemented in Kotlin). Not reused: the webview layer.

## 11. Recommended final architecture and go/no-go

- **Windows:** this design (single window, multiwebview, WebView2 profiles), once T1-T3, T6 pass. Fallback if multiwebview proves unstable:
  one stable `WebviewWindow` per instance (same `profile_identifier`) managed by the same sidebar, or Electron with `session.fromPartition`.
- **Shared core:** `state.json` schema, command surface (`api.ts`), UI components.
- **Decision: NO-GO / GO is undecided.** It cannot be decided without the Windows runs above.
  **GO** if: it compiles; T1, T2, T3, T6, T7 pass; email sign-in works (T4a); 2-session RAM is acceptable (T5); and you accept pinning an `unstable` API.
  **NO-GO for the single-window design** if T1 or T2 fail (profiles not isolated/persistent) or T6/T12 show instability; switch to the fallback above.

## 12. Changelog v0.0.1 -> v0.0.2

Backend: modular `logic.rs` with unit tests; atomic persisted state with corruption backup and legacy migration; per-account colour;
unload policy + background janitor; lock discipline (`ops` / `inner`) and serialised webview commands; robust parking of all other
instances on switch; focus handling; creation-failure state; `reload`/`navigate` via real `Webview` APIs (no JS eval);
Home and paste-link-into-instance commands; popup handling + notices; navigation scheme policy; host-only privacy redaction;
`clear_all_browsing_data` + retrying `remove_profile` on delete; orphan scan/purge; single-instance plugin; compact sidebar width;
switch/load metrics log; strict production CSP; minimum window size; ScaleFactorChanged handling.
Frontend: split into hook + components; inline rename with Escape handling; colour picker cycle; delete confirmation with timeout;
keyboard list navigation; status derivation (slow); compact rail with error indicator; maintenance panel; accessible labels; reduced-motion support;
modular SCSS. Tooling: contract checker, unit tests, rewritten `BENCHMARK.ps1`, `.gitignore`.

### Later in v0.0.2 (frontend hardening)
Fixed by testing: CSS cascade order (responsive rules), avatar contrast, a leaked 1 s ticker after deleting a loading instance.
UI test harness (Playwright + mock backend), contrast guard, cascade fix (responsive rules moved to a last partial),
avatar contrast fix (L30), numbered avatar glyphs ("Claude 3" shows "3"), shorter labels/placeholder, React 19 target,
CI workflow, Vite tweaks (ignore `src-tauri`, `chrome110` target), security model section.
Added afterwards: `compat.rs` adapter (single fix point for unverified APIs), window-size persistence (+ Rust unit test, NOT RUN), `get_diagnostics`,
focus management and live region (each proven by a failing mutation), project-level consistency checks (versions, identifier, capability scope, features, CSP).
Docs pass: `WebviewBuilder` / `NewWindowResponse` signatures verified against docs.rs 2.13.0; added `docs/API-VERIFICATION.md`, tests T15 (in-page Copy) and T16 (downloads).

## 13. AI Companion

A personal AI companion in its **own window** (Ctrl+Shift+C from the sidebar), independent of the sidebar: it has its own
frontend entry (`companion.html`), its own styles and its own Tauri window; the sidebar loads no Companion code.

* Several companions, four personalities (friendly, confidant, neutral; the affectionate one is reserved to adults and
  stays closed while no age verification exists), customisable profile, conversations with history, controllable memory.
* Written chat through an **OpenAI-compatible provider** (OpenAI, or Ollama on the same computer). Network calls are made
  by Rust only; the API key is kept in the Windows Credential Manager; the user must consent to each provider host.
* Cancelling a request really drops the HTTP connection, even when the provider does not answer.
* A companion can be deleted with everything attached to it (conversations, memories, profile, and the provider key when
  nobody else uses it), and the deletion resumes after an interruption.

Architecture, data layout, decisions, tests and the Windows checks that remain: `docs/COMPANION.md`.
Voice and calls (phases 4 and 5) are not started.
