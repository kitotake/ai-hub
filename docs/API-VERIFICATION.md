# Tauri API verification log (target: tauri 2.13.0)

Why this file exists: the backend has never been compiled. When a compile error appears, find the call here first.
Status legend:
- **DOC** = read on docs.rs `tauri 2.13.0` during development (signature or worked example matches our usage)
- **LIST** = method/type name seen in docs.rs listings; exact signature not read
- **ANALOGY** = inferred from a deprecated twin or from release notes
- **NONE** = written from memory, not checked

| API used (file) | Status | Evidence / note |
|---|---|---|
| `WebviewBuilder::new(label: Into<String>, url: WebviewUrl)` (main.rs) | DOC | Requires feature `unstable`. **Deadlocks on Windows in synchronous commands or event handlers**: we only call it from `async` commands and `setup`. |
| `WebviewUrl::External(Url)` / `WebviewUrl::App(PathBuf)` | DOC | Used exactly like the docs examples. |
| `WebviewBuilder::profile_identifier([u8; 16])` | DOC | Windows: WebView2 profile named after the lowercase hex of the id, inside the data directory; webviews share one browser process; WebView2 Runtime >= 101, older runtimes ignore it silently. |
| `WebviewBuilder::on_navigation(Fn(&Url) -> bool + Send + 'static)` | DOC | |
| `WebviewBuilder::on_new_window(Fn(Url, NewWindowFeatures) -> NewWindowResponse<R> + Send + 'static)` | DOC | Not `Sync`. `NewWindowResponse::{Allow, Create{window}, Deny}` confirmed; we only return `Deny`. Fired by `window.open`. |
| `WebviewBuilder::on_page_load(Fn(Webview<R>, PageLoadPayload<'_>) + Send + Sync + 'static)`; `payload.event()`, `payload.url()`, `PageLoadEvent::{Started, Finished}` | DOC | There is **no success flag**: a failed load may still report `Finished` (see README limitation 4). |
| `Window::add_child(builder, position, size)` | DOC | Docs examples pass `LogicalPosition` + a size; we pass `LogicalPosition` + `LogicalSize`. |
| `tauri::window::WindowBuilder::new(app, "label").build()?` | DOC | Same as the docs setup-hook example. `.inner_size(..)` / `.min_inner_size(..)` / `.title(..)`: NONE. |
| `AppHandle::fetch_profile_identifiers`, `AppHandle::remove_profile` | ANALOGY | Exist since 2.13.0 (release notes; `WebviewBuilder::profile_identifier` docs say "use ... to manage the profiles"). Deprecated twin: `pub async fn fetch_data_store_identifiers(&self) -> Result<Vec<[u8; 16]>>`. **Only `compat.rs` calls them.** |
| `Webview::show/hide/close/set_position/set_size/set_focus/reload/navigate/url/clear_all_browsing_data` | LIST | Names confirmed on the `Webview` struct page; argument types assumed (`navigate(Url)`, positions/sizes via `Into<Position/Size>`). |
| `Manager::get_window / get_webview / webviews`, `Emitter::emit_to("ui", ..)` | NONE | `get_window`/`get_webview`/`webviews` are gated by `unstable`. |
| `Window::on_window_event`, `WindowEvent::{Resized, ScaleFactorChanged{..}, CloseRequested{..}}` | NONE | Standard Tauri 2 API. |
| `tauri::webview_version()` | NONE | Only used by diagnostics. Replace with a literal if it does not compile. |
| `tauri_plugin_opener::OpenerExt::opener().open_url(url, None::<&str>)` | NONE | |
| `tauri_plugin_single_instance::init(|app, args, cwd| ..)` | NONE | Must be the first plugin registered. |
| `tauri::async_runtime::spawn`, `tokio::time::sleep` (feature `time`) | NONE | Tauri's runtime is tokio. |

## Behaviours the docs make relevant (not yet exercised)

- `enable_clipboard_access()` (Windows/Linux): **off** in our builder on purpose. Enabling it would let pages read the clipboard without a prompt.
  If Claude's own "Copy" buttons fail inside an instance (test T15), that is the knob to evaluate.
- `on_download(..)`: **DOC** — `DownloadEvent::Finished` reports success and an optional path. The app preserves the default destination and shows the filename (not the full path) in the sidebar notice.
- `background_throttling(..)`: unsupported on Windows; a hidden instance is still throttled by Chromium's visibility rules.
- `browser_accelerator_keys` defaults to `true` (F5, Ctrl+R, Ctrl+P, Ctrl+F stay available in instances).
- `user_agent(..)` exists and is deliberately **not** used (no spoofing).
