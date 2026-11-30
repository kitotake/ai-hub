// AI Hub POC - one native window, one local React sidebar webview ("ui"),
// and one child webview per Claude instance, each in its own WebView2 profile.
//
// Needs Tauri >= 2.13 (profile_identifier) with the `unstable` feature (multiwebview).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
    time::Duration,
};
use tauri::{
    webview::{NewWindowResponse, PageLoadEvent, WebviewBuilder},
    window::WindowBuilder,
    AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, State, Url, WebviewUrl, WindowEvent,
};
use tauri_plugin_opener::OpenerExt;
use uuid::Uuid;

const SIDEBAR_W: f64 = 260.0;
const HOME: &str = "https://claude.ai/";
const PREFIX: &str = "acc-";

#[derive(Clone, Serialize, Deserialize)]
struct Account {
    id: String, // UUID v4; its 16 bytes are the WebView2 profile identifier
    name: String,
}

struct Store {
    accounts: Mutex<Vec<Account>>,
    active: Mutex<Option<String>>,
    unload_inactive: AtomicBool,
    file: PathBuf,
}

impl Store {
    fn save(&self) {
        let list = self.accounts.lock().unwrap();
        if let Ok(bytes) = serde_json::to_vec_pretty(&*list) {
            let _ = fs::write(&self.file, bytes);
        }
    }
}

#[derive(Serialize)]
struct Snapshot {
    accounts: Vec<Account>,
    active: Option<String>,
    unload_inactive: bool,
    notice: Option<String>,
}

#[derive(Clone, Serialize)]
struct PageState {
    id: String,
    state: &'static str,
    url: String,
}

fn snapshot(store: &Store, notice: Option<String>) -> Snapshot {
    Snapshot {
        accounts: store.accounts.lock().unwrap().clone(),
        active: store.active.lock().unwrap().clone(),
        unload_inactive: store.unload_inactive.load(Ordering::Relaxed),
        notice,
    }
}

fn label(id: &str) -> String {
    format!("{PREFIX}{id}")
}

fn profile_bytes(id: &str) -> Result<[u8; 16], String> {
    Uuid::parse_str(id).map(|u| u.into_bytes()).map_err(|e| e.to_string())
}

/// Coarse classification of where a page is. This is NOT proof of authentication.
fn classify(url: &Url) -> &'static str {
    if url.scheme() != "https" && url.scheme() != "http" {
        return "error"; // e.g. WebView2 error pages (chrome-error://...). Heuristic.
    }
    match url.host_str().unwrap_or("") {
        "accounts.google.com" => "google",
        "claude.ai" | "www.claude.ai" => {
            if url.path().starts_with("/login") {
                "login"
            } else {
                "ready"
            }
        }
        _ => "other",
    }
}

/// Keeps the sidebar fixed-width and every account webview filling the rest.
fn layout(app: &AppHandle) {
    let Some(win) = app.get_window("main") else { return };
    let Ok(size) = win.inner_size() else { return };
    let scale = win.scale_factor().unwrap_or(1.0);
    let (w, h) = (size.width as f64 / scale, size.height as f64 / scale);
    if let Some(ui) = app.get_webview("ui") {
        let _ = ui.set_position(LogicalPosition::new(0.0, 0.0));
        let _ = ui.set_size(LogicalSize::new(SIDEBAR_W, h));
    }
    for (lbl, wv) in app.webviews() {
        if lbl.starts_with(PREFIX) {
            let _ = wv.set_position(LogicalPosition::new(SIDEBAR_W, 0.0));
            let _ = wv.set_size(LogicalSize::new((w - SIDEBAR_W).max(1.0), h));
        }
    }
}

fn ensure_webview(app: &AppHandle, id: &str) -> Result<(), String> {
    let win = app.get_window("main").ok_or("main window missing")?;
    let lbl = label(id);
    if let Some(wv) = app.get_webview(&lbl) {
        wv.show().map_err(|e| e.to_string())?;
        layout(app);
        return Ok(());
    }
    let bytes = profile_bytes(id)?;
    let (h, idc) = (app.clone(), id.to_string());
    let _ = app.emit("page-state", PageState { id: id.into(), state: "loading", url: HOME.into() });

    let builder = WebviewBuilder::new(lbl, WebviewUrl::External(HOME.parse().unwrap()))
        .profile_identifier(bytes) // isolated cookies/localStorage/IndexedDB/cache
        .on_new_window(|_url, _features| NewWindowResponse::Deny) // no stray popups in the POC
        .on_page_load(move |_wv, payload| {
            let state = match payload.event() {
                PageLoadEvent::Started => "loading",
                PageLoadEvent::Finished => classify(payload.url()),
            };
            let _ = h.emit(
                "page-state",
                PageState { id: idc.clone(), state, url: payload.url().to_string() },
            );
        });

    win.add_child(builder, LogicalPosition::new(SIDEBAR_W, 0.0), LogicalSize::new(100.0, 100.0))
        .map_err(|e| e.to_string())?;
    layout(app);
    Ok(())
}

// ---- Commands. They are `async` on purpose: building webviews inside sync commands
// deadlocks on Windows (documented Tauri/wry known issue). ----

#[tauri::command]
async fn get_state(store: State<'_, Store>) -> Result<Snapshot, String> {
    Ok(snapshot(&store, None))
}

#[tauri::command]
async fn create_account(store: State<'_, Store>, name: String) -> Result<Snapshot, String> {
    store.accounts.lock().unwrap().push(Account { id: Uuid::new_v4().to_string(), name });
    store.save();
    Ok(snapshot(&store, None))
}

#[tauri::command]
async fn rename_account(store: State<'_, Store>, id: String, name: String) -> Result<Snapshot, String> {
    if let Some(a) = store.accounts.lock().unwrap().iter_mut().find(|a| a.id == id) {
        a.name = name;
    }
    store.save();
    Ok(snapshot(&store, None))
}

#[tauri::command]
async fn select_account(app: AppHandle, store: State<'_, Store>, id: String) -> Result<Snapshot, String> {
    let unload = store.unload_inactive.load(Ordering::Relaxed);
    let prev = store.active.lock().unwrap().replace(id.clone());
    if let Some(p) = prev.filter(|p| *p != id) {
        if let Some(wv) = app.get_webview(&label(&p)) {
            // Strategy A: keep alive but hidden. Strategy B: destroy (cookies stay in the profile on disk).
            let _ = if unload { wv.close() } else { wv.hide() };
        }
    }
    ensure_webview(&app, &id)?;
    Ok(snapshot(&store, None))
}

#[tauri::command]
async fn reload_account(app: AppHandle, store: State<'_, Store>, id: String) -> Result<Snapshot, String> {
    if let Some(wv) = app.get_webview(&label(&id)) {
        let _ = app.emit("page-state", PageState { id: id.clone(), state: "loading", url: String::new() });
        wv.eval("window.location.reload()").map_err(|e| e.to_string())?;
    }
    Ok(snapshot(&store, None))
}

#[tauri::command]
async fn open_external(app: AppHandle, store: State<'_, Store>, id: String) -> Result<Snapshot, String> {
    let url = match app.get_webview(&label(&id)).and_then(|w| w.url().ok()) {
        Some(u) => u.to_string(),
        None => HOME.to_string(),
    };
    app.opener().open_url(url, None::<&str>).map_err(|e| e.to_string())?;
    Ok(snapshot(&store, None))
}

#[tauri::command]
async fn set_unload_inactive(store: State<'_, Store>, on: bool) -> Result<Snapshot, String> {
    store.unload_inactive.store(on, Ordering::Relaxed);
    Ok(snapshot(&store, None))
}

/// !!! UNVERIFIED SIGNATURE !!!  Tauri 2.13 added AppHandle::remove_profile, but I could not
/// confirm whether it is async or takes `[u8; 16]` by value. If this line fails to compile,
/// adjust ONLY this function (check docs.rs/tauri/2.13.0/tauri/struct.AppHandle.html).
async fn purge_profile(app: &AppHandle, id: &str) -> Result<(), String> {
    let bytes = profile_bytes(id)?;
    app.remove_profile(bytes).await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn delete_account(app: AppHandle, store: State<'_, Store>, id: String) -> Result<Snapshot, String> {
    if let Some(wv) = app.get_webview(&label(&id)) {
        let _ = wv.close();
    }
    store.accounts.lock().unwrap().retain(|a| a.id != id);
    {
        let mut active = store.active.lock().unwrap();
        if active.as_deref() == Some(id.as_str()) {
            *active = None;
        }
    }
    store.save();
    // A WebView2 profile can only be deleted once no webview uses it.
    tokio::time::sleep(Duration::from_millis(600)).await;
    let notice = purge_profile(&app, &id).await.err().map(|e| format!("Account removed, but profile data was not purged: {e}"));
    Ok(snapshot(&store, notice))
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            fs::create_dir_all(&dir)?;
            let file = dir.join("accounts.json");
            let mut accounts: Vec<Account> = fs::read(&file)
                .ok()
                .and_then(|b| serde_json::from_slice(&b).ok())
                .unwrap_or_default();
            if accounts.is_empty() {
                accounts = (1..=2)
                    .map(|i| Account { id: Uuid::new_v4().to_string(), name: format!("Claude {i}") })
                    .collect();
            }
            let store = Store {
                accounts: Mutex::new(accounts),
                active: Mutex::new(None),
                unload_inactive: AtomicBool::new(false),
                file,
            };
            store.save();
            app.manage(store);

            let win = WindowBuilder::new(app, "main")
                .title("AI Hub - POC")
                .inner_size(1280.0, 820.0)
                .build()?;
            win.add_child(
                WebviewBuilder::new("ui", WebviewUrl::App("index.html".into())),
                LogicalPosition::new(0.0, 0.0),
                LogicalSize::new(SIDEBAR_W, 820.0),
            )?;
            let h = app.handle().clone();
            win.on_window_event(move |e| {
                if let WindowEvent::Resized(_) = e {
                    layout(&h);
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_state,
            create_account,
            rename_account,
            select_account,
            reload_account,
            open_external,
            set_unload_inactive,
            delete_account
        ])
        .run(tauri::generate_context!())
        .expect("error while running AI Hub POC");
}
