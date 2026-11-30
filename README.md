# AI Hub - Phase 2 POC (Windows)

One native window, a React sidebar, one child WebView2 per Claude instance, each in its own
WebView2 **named profile** (`profile_identifier`). No API, no iframe, no credential handling.

> STATUS: written against Tauri 2.13 docs but NOT compiled or run by the author (no Windows /
> WebView2 in the authoring environment). All test results below are **NOT RUN** until you fill them in.

## Prerequisites (Windows 10/11)
- Rust >= 1.92 (MSVC toolchain) + Visual Studio Build Tools (C++ workload)
- Node.js >= 20
- WebView2 Runtime (Evergreen, must be >= 101 for profiles; keep it current)

## Build and launch
```powershell
npm install
npm run tauri dev                      # dev mode, hot reload for the sidebar
npm run tauri build -- --no-bundle     # release exe: src-tauri\target\release\ai-hub-poc.exe
```
Data locations: instance list `%APPDATA%\dev.aihub.poc\accounts.json`;
WebView2 profiles under `%LOCALAPPDATA%\dev.aihub.poc\EBWebView\`.

## Likely compile adjustments (flagged in code)
1. `purge_profile()` in main.rs: signature of `AppHandle::remove_profile` is unverified (async? by value?).
2. `Webview::show()/hide()` are assumed to exist. If not, replace with `set_size(0,0)` parking.
3. `Webview::close()` / `eval()` / `url()` are standard but untested here.

## API stability map
| API | Status |
|---|---|
| `WebviewBuilder::profile_identifier`, `AppHandle::fetch_profile_identifiers/remove_profile` | Added in 2.13.0 (new; not behind `unstable` per release notes, but `WebviewBuilder` itself is) |
| `Window::add_child`, `WebviewBuilder`, `WindowBuilder`, `Manager::get_webview(s)` | **`unstable`** (multiwebview), desktop only |
| `on_page_load`, `on_new_window`, async commands, events | stable |

Risk: `unstable` may break between minor versions and maintainers have said multiwebview is
low priority. Pin `tauri = "=2.13.x"` once it works.

## Mandatory tests (fill in)
| # | Test | Procedure | Result |
|---|---|---|---|
| 1 | Isolation | Email-login account A in Claude 1, account B in Claude 2. Switch 10x. Check `claude.ai` shows the right account each time. | NOT RUN |
| 2 | Persistence | Fully quit (check Task Manager), relaunch, select each instance. | NOT RUN |
| 3 | Switching | Click between instances; confirm one OS window only; note switch latency. | NOT RUN |
| 4a | Email sign-in | Use claude.ai email login in an instance. | NOT RUN |
| 4b | Google sign-in | Click "Continue with Google". Record: works / blocked (`disallowed_useragent`) / popup denied. **Do not work around a block**; use email or "Open in browser". | NOT RUN |
| 5 | Memory | `.\BENCHMARK.ps1 -Label "..."` at: app idle (no instance selected), 1 session, 2 sessions (keep-alive), 2 sessions (unload-inactive ticked), each after 60 s idle. | NOT RUN |
| 6 | Multi-webview | Resize/maximize window; sidebar stays fixed, content follows; focus/keyboard/IME sane; no flicker. | NOT RUN |

Memory strategies compared by the toggle: **A keep-alive (hidden)** vs **B unload** (close webview;
cookies persist in the profile on disk, so login survives; cost is a reload on switch).

## Known limitations
- Loading/error UI lives in the sidebar: a child webview cannot be overlaid by React.
- `classify()` states are heuristics (URL based). "claude.ai loaded" is not proof of login.
- `window.open` popups are denied. If Google/Claude needs a popup flow, it will fail in this POC.
- Deleting an instance purges its profile only if `remove_profile` works (see above).
- Windows only. Android is not started.

## Android feasibility (research only)
- `add_child`/multiwebview is **desktop only**, so Tauri cannot host several webviews on Android.
- AndroidX WebKit has `ProfileStore`/`Profile` (separate data per profile) but it needs the
  MULTI_PROFILE feature on the device's WebView and must be set before content loads. Check at runtime.
- Google blocks OAuth in Android WebView by policy -> expect email login in-app; Google via Custom Tab
  (which does NOT share the in-app profile).
- Recommended: native Kotlin shell (one WebView per profile) + the React UI bundled as assets in a
  sidebar/bottom-bar WebView via `WebViewAssetLoader`. Shared: React UI + account model. Not shared: webview layer.
- Unverified: Claude working inside such profiles; profile persistence across restarts. Needs a prototype.

## Go / no-go (decide after tests)
GO if: tests 1, 2, 3, 6 pass; email login works; 2-session RAM is acceptable; and you accept pinning an
`unstable` API. NO-GO fallback: one native window per account (stable `WebviewWindow` + `profile_identifier`), or Electron `session.fromPartition`.
