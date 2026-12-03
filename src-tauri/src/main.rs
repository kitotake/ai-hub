// AI Hub - one native window, one local React sidebar webview ("ui"), and one child
// webview per Claude instance, each in its own WebView2 named profile.
//
// Needs Tauri >= 2.13 (profile_identifier) with the `unstable` feature (multiwebview).
//
// LOCK DISCIPLINE (prevents deadlocks, keep it when editing):
//   * `Store.ops`   serialises every command that creates / shows / hides / closes webviews.
//                   It is never taken from event callbacks (on_page_load, on_new_window).
//   * `Store.inner` protects plain data only. It is held for a few instructions and NEVER
//                   while calling a Tauri webview/window API (those can wait on the main
//                   thread, which may itself be waiting on `inner` in a page-load callback).
//   * No std guard is ever held across an `.await`.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod compat;
mod logic;

use ai_hub_logic::{read_state, report_startup_error, ReadOutcome, StateWriter};
use logic::{
    clamp_window_size, classify, is_google_host, nav_scheme_ok, next_hue, normalize_name,
    parse_navigable, redact, sidebar_width, DEFAULT_WINDOW, HOME, MAX_ACCOUNTS, MIN_WINDOW,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    fs::{self, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tauri::{
    webview::{DownloadEvent, NewWindowResponse, PageLoadEvent, WebviewBuilder},
    window::WindowBuilder,
    AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, Url, WebviewUrl, WindowEvent,
};
use tauri_plugin_opener::OpenerExt;
use uuid::Uuid;

const PREFIX: &str = "acc-";
const JANITOR_PERIOD: Duration = Duration::from_secs(15);

// ------------------------------------------------------------------ data model

#[derive(Clone, Serialize, Deserialize)]
struct Account {
    /// UUID v4. Its 16 bytes are the WebView2 profile identifier (one profile per account).
    id: String,
    name: String,
    /// Identification colour, 0..360.
    #[serde(default)]
    hue: u16,
    /// True once a webview was ever created for it (so a profile exists on disk).
    #[serde(default)]
    used: bool,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
struct WinSize {
    w: f64,
    h: f64,
}

#[derive(Clone, Serialize, Deserialize)]
struct Persisted {
    #[serde(default)]
    accounts: Vec<Account>,
    #[serde(default)]
    active: Option<String>,
    /// -1 = keep inactive instances alive (hidden). 0 = unload immediately. n>0 = unload after n s.
    #[serde(default = "keep_alive")]
    unload_after_secs: i64,
    #[serde(default)]
    compact: bool,
    /// Last logical inner size of the main window.
    #[serde(default)]
    window: Option<WinSize>,
    /// State was rebuilt or sanitized; orphaned profiles must not be purged automatically.
    #[serde(default)]
    degraded: bool,
}

fn keep_alive() -> i64 {
    -1
}

impl Default for Persisted {
    fn default() -> Self {
        Persisted {
            accounts: vec![],
            active: None,
            unload_after_secs: -1,
            compact: false,
            window: None,
            degraded: false,
        }
    }
}

#[derive(Clone, Serialize)]
struct PageState {
    id: String,
    state: &'static str,
    /// Host only. Paths, queries and fragments may contain sign-in tokens, so they are dropped.
    host: String,
    load_ms: Option<u64>,
}

impl PageState {
    fn new(id: &str, state: &'static str, host: &str) -> Self {
        PageState {
            id: id.to_string(),
            state,
            host: host.to_string(),
            load_ms: None,
        }
    }
}

#[derive(Clone, Serialize)]
struct Notice {
    id: String,
    text: String,
}

struct Inner {
    data: Persisted,
    pages: HashMap<String, PageState>,
    hidden_since: HashMap<String, Instant>,
    load_started: HashMap<String, Instant>,
    last_switch_ms: Option<u64>,
}

struct Store {
    inner: Mutex<Inner>,
    ops: Mutex<()>,
    dir: PathBuf,
    writer: StateWriter,
    degraded: bool,
    startup_notice: Option<String>,
}

#[derive(Deserialize)]
struct IdentityPin {
    identifier: String,
    legacy_identifiers: Vec<String>,
}

const IDENTITY_PIN: &str = include_str!("../../scripts/identity.json");

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    // A panic elsewhere must not brick the app: recover the data from a poisoned lock.
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Store {
    fn persist(&self) -> Result<(), String> {
        self.writer
            .write_with(&self.dir.join("state.json"), || {
                let g = lock(&self.inner);
                serde_json::to_vec_pretty(&g.data).map_err(io::Error::other)
            })
            .map_err(|e| format!("Could not save settings: {e}"))
    }

    /// Tab-separated metrics/events log, rotated at 512 KiB. BENCHMARK.ps1 -Latency reads it.
    fn log(&self, line: &str) {
        let path = self.dir.join("metrics.log");
        if fs::metadata(&path)
            .map(|m| m.len() > 512 * 1024)
            .unwrap_or(false)
        {
            let _ = fs::rename(&path, self.dir.join("metrics.old.log"));
        }
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&path) {
            let _ = writeln!(f, "{ts}\t{line}");
        }
    }
}

fn preserve_corrupt(path: &Path, dir: &Path, reason: &str) -> Result<(), String> {
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let file_name = path
        .file_name()
        .ok_or_else(|| format!("Could not preserve invalid state at {}", path.display()))?;
    let backup = path.with_file_name(format!("{}.corrupt-{ts}", file_name.to_string_lossy()));
    fs::copy(path, &backup).map_err(|e| {
        format!(
            "Could not preserve invalid state at {}: {e}",
            path.display()
        )
    })?;
    let message = format!("{reason}; invalid file preserved at {}", backup.display());
    report_startup_error(dir, &message)
        .ok_or_else(|| format!("{message}; could not write startup-error.log"))?;
    Ok(())
}

fn accounts_removed_by_sanitize(data: &Persisted) -> usize {
    let mut seen = HashSet::new();
    let valid = data
        .accounts
        .iter()
        .filter(|account| Uuid::parse_str(&account.id).is_ok() && seen.insert(account.id.as_str()))
        .count();
    data.accounts.len() - valid.min(MAX_ACCOUNTS)
}

/// Loads settings without treating an I/O failure as a first launch.
fn load_persisted(dir: &Path, writer: &StateWriter) -> Result<(Persisted, bool), String> {
    let state = dir.join("state.json");
    let mut data = match read_state(&state, 3, Duration::from_millis(150), |path| fs::read(path))
        .map_err(|e| format!("Could not read settings at {}: {e}", state.display()))?
    {
        ReadOutcome::Data(bytes) => match serde_json::from_slice::<Persisted>(&bytes) {
            Ok(data) => {
                writer.backup_once(&state).map_err(|e| {
                    format!("Could not back up settings at {}: {e}", state.display())
                })?;
                data
            }
            Err(error) => {
                preserve_corrupt(
                    &state,
                    dir,
                    &format!("Could not parse settings at {}: {error}", state.display()),
                )?;
                Persisted {
                    degraded: true,
                    ..Persisted::default()
                }
            }
        },
        ReadOutcome::Missing => {
            let legacy = dir.join("accounts.json");
            match read_state(&legacy, 3, Duration::from_millis(150), |path| {
                fs::read(path)
            })
            .map_err(|e| {
                format!(
                    "Could not read legacy settings at {}: {e}",
                    legacy.display()
                )
            })? {
                ReadOutcome::Data(bytes) => match serde_json::from_slice::<Vec<Account>>(&bytes) {
                    Ok(mut accounts) => {
                        migrate_legacy(&mut accounts);
                        Persisted {
                            accounts,
                            ..Persisted::default()
                        }
                    }
                    Err(error) => {
                        preserve_corrupt(
                            &legacy,
                            dir,
                            &format!(
                                "Could not parse legacy settings at {}: {error}",
                                legacy.display()
                            ),
                        )?;
                        Persisted {
                            degraded: true,
                            ..Persisted::default()
                        }
                    }
                },
                ReadOutcome::Missing => Persisted::default(),
            }
        }
    };
    let removed = accounts_removed_by_sanitize(&data);
    if removed > 0 {
        let message =
            format!("State sanitization will remove {removed} invalid or excess account(s).");
        report_startup_error(dir, &message)
            .ok_or_else(|| format!("{message}; could not write startup-error.log"))?;
        data.degraded = true;
    }
    let degraded = data.degraded;
    sanitize(&mut data);
    Ok((data, degraded))
}

/// Initial AI Hub accounts had no colour and no `used` flag; they already own profiles on disk.
fn migrate_legacy(accounts: &mut [Account]) {
    let mut assigned: Vec<u16> = vec![];
    for a in accounts.iter_mut() {
        a.hue = next_hue(&assigned);
        a.used = true;
        assigned.push(a.hue);
    }
}

/// Drops invalid/duplicate ids, clamps values, repairs dangling references.
fn sanitize(data: &mut Persisted) {
    let mut seen = HashSet::new();
    data.accounts
        .retain(|a| Uuid::parse_str(&a.id).is_ok() && seen.insert(a.id.clone()));
    data.accounts.truncate(MAX_ACCOUNTS);
    for a in data.accounts.iter_mut() {
        a.name = normalize_name(&a.name).unwrap_or_else(|_| "Claude".to_string());
        a.hue %= 360;
    }
    if let Some(active) = &data.active {
        if !data.accounts.iter().any(|a| &a.id == active) {
            data.active = None;
        }
    }
    if data.unload_after_secs < -1 {
        data.unload_after_secs = -1;
    }
    if let Some(size) = data.window {
        let (w, h) = clamp_window_size(size.w, size.h);
        data.window = Some(WinSize { w, h });
    }
}

#[derive(Serialize)]
struct Snapshot {
    accounts: Vec<Account>,
    active: Option<String>,
    unload_after_secs: i64,
    compact: bool,
    sidebar_width: f64,
    pages: HashMap<String, PageState>,
    last_switch_ms: Option<u64>,
    /// Ids that currently own a live webview.
    loaded: Vec<String>,
    notice: Option<String>,
    /// Set by create_account so the UI can select the new instance.
    created: Option<String>,
}

fn snapshot(app: &AppHandle, notice: Option<String>) -> Snapshot {
    let st = app.state::<Store>();
    let (data, pages, last) = {
        let g = lock(&st.inner);
        (g.data.clone(), g.pages.clone(), g.last_switch_ms)
    };
    let loaded: Vec<String> = app
        .webviews()
        .keys()
        .filter_map(|l| l.strip_prefix(PREFIX).map(str::to_string))
        .collect();
    Snapshot {
        sidebar_width: sidebar_width(data.compact),
        accounts: data.accounts,
        active: data.active,
        unload_after_secs: data.unload_after_secs,
        compact: data.compact,
        pages,
        last_switch_ms: last,
        loaded,
        notice,
        created: None,
    }
}

// ------------------------------------------------------------------ helpers

fn label(id: &str) -> String {
    format!("{PREFIX}{id}")
}

fn profile_bytes(id: &str) -> Result<[u8; 16], String> {
    Uuid::parse_str(id)
        .map(|u| u.into_bytes())
        .map_err(|e| format!("Invalid instance id: {e}"))
}

fn require_account(app: &AppHandle, id: &str) -> Result<Account, String> {
    let st = app.state::<Store>();
    let found = {
        let g = lock(&st.inner);
        g.data.accounts.iter().find(|a| a.id == id).cloned()
    };
    found.ok_or_else(|| "Unknown instance.".to_string())
}

fn publish_page(app: &AppHandle, ps: PageState) {
    let st = app.state::<Store>();
    lock(&st.inner).pages.insert(ps.id.clone(), ps.clone());
    let _ = app.emit_to("ui", "page-state", ps);
}

fn notify(app: &AppHandle, id: &str, text: String) {
    let _ = app.emit_to(
        "ui",
        "notice",
        Notice {
            id: id.to_string(),
            text,
        },
    );
}

/// Window inner size in logical pixels; None while minimised (0x0).
fn geometry(app: &AppHandle) -> Option<(f64, f64)> {
    let win = app.get_window("main")?;
    let size = win.inner_size().ok()?;
    if size.width == 0 || size.height == 0 {
        return None;
    }
    let scale = win.scale_factor().unwrap_or(1.0);
    Some((size.width as f64 / scale, size.height as f64 / scale))
}

fn current_sidebar(app: &AppHandle) -> f64 {
    let st = app.state::<Store>();
    let compact = lock(&st.inner).data.compact;
    sidebar_width(compact)
}

/// Fixed-width sidebar on the left, every instance webview fills the rest.
fn layout(app: &AppHandle) {
    let Some((w, h)) = geometry(app) else { return };
    let sb = current_sidebar(app);
    if let Some(ui) = app.get_webview("ui") {
        let _ = ui.set_position(LogicalPosition::new(0.0, 0.0));
        let _ = ui.set_size(LogicalSize::new(sb, h));
    }
    for (lbl, wv) in app.webviews() {
        if lbl.starts_with(PREFIX) {
            let _ = wv.set_position(LogicalPosition::new(sb, 0.0));
            let _ = wv.set_size(LogicalSize::new((w - sb).max(1.0), h));
        }
    }
}

/// Called when the window is closing: remember its size for the next start.
fn remember_window_size(app: &AppHandle) {
    let Some((w, h)) = geometry(app) else { return };
    let st = app.state::<Store>();
    lock(&st.inner).data.window = Some(WinSize { w, h });
    let _ = st.persist();
}

fn handle_page_load(app: &AppHandle, id: &str, event: PageLoadEvent, url: &Url) {
    let st = app.state::<Store>();
    let (state, load_ms) = match event {
        PageLoadEvent::Started => {
            lock(&st.inner)
                .load_started
                .insert(id.to_string(), Instant::now());
            ("loading", None)
        }
        PageLoadEvent::Finished => {
            let ms = lock(&st.inner)
                .load_started
                .remove(id)
                .map(|t| t.elapsed().as_millis() as u64);
            (classify(url), ms)
        }
    };
    let host = redact(url);
    if let Some(ms) = load_ms {
        st.log(&format!("load\t{id}\t{ms}\t{host}\t{state}"));
    }
    publish_page(
        app,
        PageState {
            id: id.to_string(),
            state,
            host,
            load_ms,
        },
    );
}

/// Popups are not supported. Plain https links go to the default browser.
fn handle_new_window(app: &AppHandle, id: &str, url: Url) -> NewWindowResponse<tauri::Wry> {
    let host = url.host_str().unwrap_or("?").to_string();
    let text = if url.scheme() == "https" && !is_google_host(&host) {
        match app.opener().open_url(url.as_str(), None::<&str>) {
            Ok(()) => format!("A link was opened in your default browser ({host})."),
            Err(e) => format!("A link could not be opened ({host}): {e}"),
        }
    } else {
        format!("A popup to {host} was blocked: popups are not supported in this prototype. Use email sign-in or Open in browser.")
    };
    notify(app, id, text);
    NewWindowResponse::Deny
}

/// Shows the instance's webview, creating it (in its own profile) if it does not exist.
/// Callers must hold `Store.ops`.
fn ensure_webview(app: &AppHandle, id: &str) -> Result<(), String> {
    let lbl = label(id);
    if let Some(wv) = app.get_webview(&lbl) {
        wv.show()
            .map_err(|e| format!("Could not show the instance: {e}"))?;
        layout(app);
        let _ = wv.set_focus();
        return Ok(());
    }
    let win = app
        .get_window("main")
        .ok_or_else(|| "The main window is not available.".to_string())?;
    let bytes = profile_bytes(id)?;
    let (w, h) = geometry(app).unwrap_or((1280.0, 820.0));
    let sb = current_sidebar(app);
    let home = Url::parse(HOME).map_err(|e| e.to_string())?;

    publish_page(app, PageState::new(id, "loading", &redact(&home)));

    let (app_load, id_load) = (app.clone(), id.to_string());
    let (app_download, id_download) = (app.clone(), id.to_string());
    let (app_win, id_win) = (app.clone(), id.to_string());
    let builder = WebviewBuilder::new(lbl, WebviewUrl::External(home))
        .profile_identifier(bytes) // isolated cookies / localStorage / IndexedDB / cache
        .on_navigation(nav_scheme_ok)
        .on_download(move |_wv, event| {
            if let DownloadEvent::Finished { path, success, .. } = event {
                let file_name = path
                    .as_deref()
                    .and_then(Path::file_name)
                    .map(|name| name.to_string_lossy().into_owned());
                let result = if success { "completed" } else { "failed" };
                let text = match file_name {
                    Some(name) => format!("Download {result}: {name}."),
                    None => format!("Download {result}."),
                };
                notify(&app_download, &id_download, text);
            }
            true
        })
        .on_new_window(move |url, _features| handle_new_window(&app_win, &id_win, url))
        .on_page_load(move |_wv, payload| {
            handle_page_load(&app_load, &id_load, payload.event(), payload.url())
        });

    let wv = match win.add_child(
        builder,
        LogicalPosition::new(sb, 0.0),
        LogicalSize::new((w - sb).max(1.0), h),
    ) {
        Ok(wv) => wv,
        Err(e) => {
            publish_page(app, PageState::new(id, "error", ""));
            return Err(format!("Could not create the instance view: {e}"));
        }
    };
    let _ = wv.set_focus();

    let st = app.state::<Store>();
    let first_use = {
        let mut g = lock(&st.inner);
        match g.data.accounts.iter_mut().find(|a| a.id == id) {
            Some(a) if !a.used => {
                a.used = true;
                true
            }
            _ => false,
        }
    };
    if first_use {
        let _ = st.persist(); // best effort: only affects whether delete tries to purge a profile
    }
    Ok(())
}

/// Closes hidden instances that exceeded the unload policy. Takes `ops` itself.
fn unload_idle(app: &AppHandle) {
    let st = app.state::<Store>();
    let due: Vec<String> = {
        let g = lock(&st.inner);
        let p = g.data.unload_after_secs;
        if p < 0 {
            vec![]
        } else {
            g.hidden_since
                .iter()
                .filter(|(_, since)| since.elapsed().as_secs() >= p as u64)
                .map(|(id, _)| id.clone())
                .collect()
        }
    };
    if due.is_empty() {
        return;
    }
    let _ops = lock(&st.ops);
    for id in due {
        if let Some(wv) = app.get_webview(&label(&id)) {
            let _ = wv.close();
        }
        lock(&st.inner).hidden_since.remove(&id);
        st.log(&format!("unload\t{id}"));
        publish_page(app, PageState::new(&id, "unloaded", ""));
    }
}

async fn janitor(app: AppHandle) {
    loop {
        tokio::time::sleep(JANITOR_PERIOD).await;
        unload_idle(&app);
    }
}

// ------------------------------------------------------------------ commands
// `async` on purpose: creating webviews from a synchronous command deadlocks on Windows.

#[tauri::command]
async fn get_state(app: AppHandle) -> Result<Snapshot, String> {
    let notice = app.state::<Store>().startup_notice.clone();
    Ok(snapshot(&app, notice))
}

#[tauri::command]
async fn create_account(app: AppHandle, name: String) -> Result<Snapshot, String> {
    let name = normalize_name(&name)?;
    let id = Uuid::new_v4().to_string();
    {
        let st = app.state::<Store>();
        {
            let mut g = lock(&st.inner);
            if g.data.accounts.len() >= MAX_ACCOUNTS {
                return Err(format!("Limit reached: {MAX_ACCOUNTS} instances."));
            }
            let hues: Vec<u16> = g.data.accounts.iter().map(|a| a.hue).collect();
            let hue = next_hue(&hues);
            g.data.accounts.push(Account {
                id: id.clone(),
                name,
                hue,
                used: false,
            });
        }
        st.persist()?;
        st.log(&format!("create\t{id}"));
    }
    let mut snap = snapshot(&app, None);
    snap.created = Some(id);
    Ok(snap)
}

#[tauri::command]
async fn rename_account(app: AppHandle, id: String, name: String) -> Result<Snapshot, String> {
    let name = normalize_name(&name)?;
    let st = app.state::<Store>();
    {
        let mut g = lock(&st.inner);
        let acc = g
            .data
            .accounts
            .iter_mut()
            .find(|a| a.id == id)
            .ok_or_else(|| "Unknown instance.".to_string())?;
        acc.name = name;
    }
    st.persist()?;
    Ok(snapshot(&app, None))
}

#[tauri::command]
async fn set_account_color(app: AppHandle, id: String, hue: u16) -> Result<Snapshot, String> {
    let st = app.state::<Store>();
    {
        let mut g = lock(&st.inner);
        let acc = g
            .data
            .accounts
            .iter_mut()
            .find(|a| a.id == id)
            .ok_or_else(|| "Unknown instance.".to_string())?;
        acc.hue = hue % 360;
    }
    st.persist()?;
    Ok(snapshot(&app, None))
}

#[tauri::command]
async fn select_account(app: AppHandle, id: String) -> Result<Snapshot, String> {
    let started = Instant::now();
    {
        let st = app.state::<Store>();
        let _ops = lock(&st.ops);
        require_account(&app, &id)?;
        let policy = lock(&st.inner).data.unload_after_secs;

        // Park every other instance (also repairs any inconsistent state).
        for (lbl, wv) in app.webviews() {
            let Some(other) = lbl.strip_prefix(PREFIX) else {
                continue;
            };
            if other == id {
                continue;
            }
            if policy == 0 {
                let _ = wv.close();
                publish_page(&app, PageState::new(other, "unloaded", ""));
            } else {
                let _ = wv.hide();
                lock(&st.inner)
                    .hidden_since
                    .entry(other.to_string())
                    .or_insert_with(Instant::now);
            }
        }

        ensure_webview(&app, &id)?;

        let ms = started.elapsed().as_millis() as u64;
        {
            let mut g = lock(&st.inner);
            g.hidden_since.remove(&id);
            g.data.active = Some(id.clone());
            g.last_switch_ms = Some(ms);
        }
        st.persist()?;
        st.log(&format!("switch\t{id}\t{ms}"));
    }
    Ok(snapshot(&app, None))
}

#[tauri::command]
async fn reload_account(app: AppHandle, id: String) -> Result<Snapshot, String> {
    require_account(&app, &id)?;
    let wv = app
        .get_webview(&label(&id))
        .ok_or_else(|| "This instance is not loaded. Select it first.".to_string())?;
    wv.reload().map_err(|e| format!("Reload failed: {e}"))?;
    publish_page(&app, PageState::new(&id, "loading", ""));
    Ok(snapshot(&app, None))
}

#[tauri::command]
async fn home_account(app: AppHandle, id: String) -> Result<Snapshot, String> {
    require_account(&app, &id)?;
    let wv = app
        .get_webview(&label(&id))
        .ok_or_else(|| "This instance is not loaded. Select it first.".to_string())?;
    let home = Url::parse(HOME).map_err(|e| e.to_string())?;
    wv.navigate(home)
        .map_err(|e| format!("Navigation failed: {e}"))?;
    Ok(snapshot(&app, None))
}

/// Opens a pasted claude.ai link (e.g. an email sign-in link) INSIDE the instance's own profile.
#[tauri::command]
async fn navigate_account(app: AppHandle, id: String, url: String) -> Result<Snapshot, String> {
    require_account(&app, &id)?;
    let target = parse_navigable(&url)?;
    let wv = app
        .get_webview(&label(&id))
        .ok_or_else(|| "This instance is not loaded. Select it first.".to_string())?;
    wv.navigate(target)
        .map_err(|e| format!("Navigation failed: {e}"))?;
    Ok(snapshot(&app, None))
}

#[tauri::command]
async fn open_external(app: AppHandle, id: String) -> Result<Snapshot, String> {
    require_account(&app, &id)?;
    let current = app.get_webview(&label(&id)).and_then(|w| w.url().ok());
    let url = match current {
        Some(u) if u.scheme() == "https" => u.to_string(),
        _ => HOME.to_string(),
    };
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|e| format!("Could not open the browser: {e}"))?;
    Ok(snapshot(&app, None))
}

#[tauri::command]
async fn set_unload_policy(app: AppHandle, secs: i64) -> Result<Snapshot, String> {
    if !(-1..=86_400).contains(&secs) {
        return Err("Unload delay must be -1 (never) or between 0 and 86400 seconds.".into());
    }
    let st = app.state::<Store>();
    lock(&st.inner).data.unload_after_secs = secs;
    st.persist()?;
    Ok(snapshot(&app, None))
}

#[tauri::command]
async fn set_compact(app: AppHandle, compact: bool) -> Result<Snapshot, String> {
    {
        let st = app.state::<Store>();
        lock(&st.inner).data.compact = compact;
        st.persist()?;
    }
    layout(&app);
    Ok(snapshot(&app, None))
}

/// Removes an instance AND its browsing data. Profile deletion needs the webview fully closed,
/// so it is retried with a growing delay.
#[tauri::command]
async fn delete_account(app: AppHandle, id: String) -> Result<Snapshot, String> {
    let bytes = profile_bytes(&id)?;
    let had_profile = {
        let st = app.state::<Store>();
        let _ops = lock(&st.ops);
        let acc = require_account(&app, &id)?;
        if let Some(wv) = app.get_webview(&label(&id)) {
            let _ = wv.clear_all_browsing_data(); // belt and braces before the profile is deleted
            let _ = wv.close();
        }
        {
            let mut g = lock(&st.inner);
            g.data.accounts.retain(|a| a.id != id);
            if g.data.active.as_deref() == Some(id.as_str()) {
                g.data.active = None;
            }
            g.pages.remove(&id);
            g.hidden_since.remove(&id);
            g.load_started.remove(&id);
        }
        st.persist()?;
        st.log(&format!("delete\t{id}"));
        acc.used
    };

    let mut notice = None;
    if had_profile {
        let mut last_err = String::new();
        let mut purged = false;
        for attempt in 0..6u64 {
            tokio::time::sleep(Duration::from_millis(400 + attempt * 300)).await;
            match compat::remove_profile(&app, bytes).await {
                Ok(()) => {
                    purged = true;
                    break;
                }
                Err(e) => last_err = e.to_string(),
            }
        }
        if !purged {
            notice = Some(format!(
                "Instance removed, but its browser profile could not be deleted yet ({last_err}). Use Maintenance > Scan orphaned profiles."
            ));
        }
    }
    Ok(snapshot(&app, notice))
}

/// Profiles that exist on disk but belong to no instance.
async fn orphan_ids(app: &AppHandle) -> Result<Vec<[u8; 16]>, String> {
    let all = compat::list_profiles(app).await?;
    let known: HashSet<[u8; 16]> = {
        let st = app.state::<Store>();
        let g = lock(&st.inner);
        let set = g
            .data
            .accounts
            .iter()
            .filter_map(|a| profile_bytes(&a.id).ok())
            .collect();
        set
    };
    Ok(all.into_iter().filter(|b| !known.contains(b)).collect())
}

#[tauri::command]
async fn scan_orphans(app: AppHandle) -> Result<Vec<String>, String> {
    let ids = orphan_ids(&app).await?;
    Ok(ids
        .into_iter()
        .map(|b| Uuid::from_bytes(b).to_string())
        .collect())
}

#[tauri::command]
async fn purge_orphans(app: AppHandle) -> Result<Snapshot, String> {
    if app.state::<Store>().degraded {
        return Err(
            "State was rebuilt or sanitized; purge refused to protect browser profiles.".into(),
        );
    }
    let ids = orphan_ids(&app).await?;
    let mut ok = 0usize;
    let mut failed: Vec<String> = vec![];
    for b in ids {
        match compat::remove_profile(&app, b).await {
            Ok(()) => ok += 1,
            Err(e) => failed.push(e.to_string()),
        }
    }
    let notice = if failed.is_empty() {
        format!("Purged {ok} orphaned profile(s).")
    } else {
        format!(
            "Purged {ok}; {} failed: {}",
            failed.len(),
            failed.join("; ")
        )
    };
    Ok(snapshot(&app, Some(notice)))
}

fn read_log_tail(path: &Path, max_lines: usize) -> String {
    match fs::read_to_string(path) {
        Ok(text) => {
            let lines: Vec<&str> = text.lines().collect();
            let start = lines.len().saturating_sub(max_lines);
            lines[start..].join("\n")
        }
        Err(_) => "(no log yet)".to_string(),
    }
}

/// Plain-text report to paste into a bug report. Instance names are omitted (they may contain
/// e-mail addresses); the log only holds ids, timings and host names.
#[tauri::command]
async fn get_diagnostics(app: AppHandle) -> Result<String, String> {
    let st = app.state::<Store>();
    let (data, pages) = {
        let g = lock(&st.inner);
        (g.data.clone(), g.pages.clone())
    };
    let loaded: HashSet<String> = app
        .webviews()
        .keys()
        .filter_map(|l| l.strip_prefix(PREFIX).map(str::to_string))
        .collect();
    let webview = tauri::webview_version().unwrap_or_else(|e| format!("unknown ({e})"));
    let saved = data
        .window
        .map(|s| format!("{:.0}x{:.0}", s.w, s.h))
        .unwrap_or_else(|| "none".to_string());
    let mut lines = vec![
        "AI Hub diagnostics".to_string(),
        format!("version: {}", env!("CARGO_PKG_VERSION")),
        format!("os: {} {}", std::env::consts::OS, std::env::consts::ARCH),
        format!("webview runtime: {webview}"),
        format!(
            "instances: {} (live views: {})",
            data.accounts.len(),
            loaded.len()
        ),
        format!("unload policy (s, -1 = never): {}", data.unload_after_secs),
        format!("compact sidebar: {}", data.compact),
        format!("saved window size: {saved}"),
        "-- instances (names omitted) --".to_string(),
    ];
    for (i, a) in data.accounts.iter().enumerate() {
        let page = pages.get(&a.id);
        let short: String = a.id.chars().take(8).collect();
        lines.push(format!(
            "#{} id={} hue={} used={} live={} active={} state={} host={} load_ms={}",
            i + 1,
            short,
            a.hue,
            a.used,
            loaded.contains(&a.id),
            data.active.as_deref() == Some(a.id.as_str()),
            page.map(|p| p.state).unwrap_or("none"),
            page.map(|p| p.host.as_str()).unwrap_or("-"),
            page.and_then(|p| p.load_ms)
                .map(|m| m.to_string())
                .unwrap_or_else(|| "-".to_string()),
        ));
    }
    lines.push("-- last log lines (ts_ms, event, id, ...) --".to_string());
    lines.push(read_log_tail(&st.dir.join("metrics.log"), 40));
    Ok(lines.join("\n"))
}

// ------------------------------------------------------------------ entry point

fn migrate_user_data(identifier: &str) -> Result<(Vec<PathBuf>, usize), String> {
    let pin: IdentityPin = serde_json::from_str(IDENTITY_PIN)
        .map_err(|e| format!("Could not read the pinned legacy identifiers: {e}"))?;
    if pin.identifier != identifier {
        return Err(format!(
            "Configured identifier \"{identifier}\" does not match pinned identifier \"{}\".",
            pin.identifier
        ));
    }
    let bases: Vec<PathBuf> = ["APPDATA", "LOCALAPPDATA"]
        .iter()
        .filter_map(std::env::var_os)
        .map(PathBuf::from)
        .collect();
    let base_refs: Vec<&Path> = bases.iter().map(PathBuf::as_path).collect();
    let legacy_ids: Vec<&str> = pin.legacy_identifiers.iter().map(String::as_str).collect();
    let report = ai_hub_logic::migrate_legacy_data(&base_refs, identifier, &legacy_ids);
    if !report.errors.is_empty() {
        return Err(format!(
            "Legacy data migration failed: {}",
            report.errors.join("; ")
        ));
    }
    Ok((report.migrated, report.skipped))
}

fn main() {
    let context = tauri::generate_context!();
    let identifier = context.config().identifier.clone();
    let (migrated_sources, migration_skipped) = match migrate_user_data(&identifier) {
        Ok(report) => report,
        Err(error) => {
            let data_dir = std::env::var_os("APPDATA")
                .map(PathBuf::from)
                .unwrap_or_else(std::env::temp_dir)
                .join(&identifier);
            let log = report_startup_error(&data_dir, &error)
                .map(|path| format!(" See {}.", path.display()))
                .unwrap_or_else(|| " Could not write startup-error.log.".to_string());
            eprintln!("{error}.{log}");
            std::process::exit(1);
        }
    };

    tauri::Builder::default()
        // Must be first: two app instances would fight over the same WebView2 profiles.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(w) = app.get_window("main") {
                let _ = w.unminimize();
                let _ = w.show();
                let _ = w.set_focus();
            }
        }))
        .plugin(tauri_plugin_opener::init())
        .setup(move |app| {
            let dir = app.path().app_data_dir()?;
            fs::create_dir_all(&dir)?;
            let writer = StateWriter::new();
            let (mut data, mut degraded) = match load_persisted(&dir, &writer) {
                Ok(loaded) => loaded,
                Err(error) => {
                    let log = report_startup_error(&dir, &error)
                        .map(|path| format!(" See {}.", path.display()))
                        .unwrap_or_else(|| " Could not write startup-error.log.".to_string());
                    return Err(io::Error::other(format!("{error}.{log}")).into());
                }
            };
            if migration_skipped > 0 {
                degraded = true;
                data.degraded = true;
            }
            if data.accounts.is_empty() {
                for i in 1..=2 {
                    let hues: Vec<u16> = data.accounts.iter().map(|a| a.hue).collect();
                    data.accounts.push(Account {
                        id: Uuid::new_v4().to_string(),
                        name: format!("Claude {i}"),
                        hue: next_hue(&hues),
                        used: false,
                    });
                }
            }
            let restore = data.active.clone();
            let (win_w, win_h) = data
                .window
                .map(|s| clamp_window_size(s.w, s.h))
                .unwrap_or(DEFAULT_WINDOW);
            let store = Store {
                inner: Mutex::new(Inner {
                    data,
                    pages: HashMap::new(),
                    hidden_since: HashMap::new(),
                    load_started: HashMap::new(),
                    last_switch_ms: None,
                }),
                ops: Mutex::new(()),
                dir,
                writer,
                degraded,
                startup_notice: if migration_skipped > 0 {
                    Some(
                        "Legacy session data was not copied because this app already has data. \
                         Existing files were kept; profile purge is disabled."
                            .to_string(),
                    )
                } else if degraded {
                    Some(
                        "Settings were recovered from damaged data. Profile purge is disabled to protect sessions."
                            .to_string(),
                    )
                } else {
                    None
                },
            };
            store.persist()?;
            store.log("start");
            for source in &migrated_sources {
                store.log(&format!("migration\t{}", source.display()));
            }
            if migration_skipped > 0 {
                store.log(&format!("migration-skipped\t{migration_skipped}"));
            }
            let sidebar = sidebar_width(lock(&store.inner).data.compact);
            app.manage(store);

            let win = WindowBuilder::new(app, "main")
                .title("AI Hub by kitotake")
                .inner_size(win_w, win_h)
                .min_inner_size(MIN_WINDOW.0, MIN_WINDOW.1)
                .build()?;
            win.add_child(
                WebviewBuilder::new("ui", WebviewUrl::App("index.html".into())),
                LogicalPosition::new(0.0, 0.0),
                LogicalSize::new(sidebar, win_h),
            )?;

            let handle = app.handle().clone();
            win.on_window_event(move |event| match event {
                WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => layout(&handle),
                WindowEvent::CloseRequested { .. } => remember_window_size(&handle),
                _ => {}
            });

            // Re-open the last active instance (its profile restores the session).
            if let Some(id) = restore {
                let st = app.state::<Store>();
                let _ops = lock(&st.ops);
                if let Err(e) = ensure_webview(app.handle(), &id) {
                    st.log(&format!("restore-failed\t{id}\t{e}"));
                }
            }

            tauri::async_runtime::spawn(janitor(app.handle().clone()));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_state,
            create_account,
            rename_account,
            set_account_color,
            select_account,
            reload_account,
            home_account,
            navigate_account,
            open_external,
            set_unload_policy,
            set_compact,
            delete_account,
            scan_orphans,
            purge_orphans,
            get_diagnostics
        ])
        .run(context)
        .expect("error while running AI Hub");
}

#[cfg(test)]
mod startup_recovery_tests {
    use super::*;

    fn test_dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("ai-hub-startup-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn valid_state_is_backed_up_before_it_can_be_rewritten() {
        let dir = test_dir("valid");
        let state = dir.join("state.json");
        fs::write(&state, serde_json::to_vec(&Persisted::default()).unwrap()).unwrap();

        let (data, degraded) = load_persisted(&dir, &StateWriter::new()).unwrap();

        assert!(!degraded);
        assert!(!data.degraded);
        assert!(dir.join("state.json.bak").exists());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn corrupt_state_is_preserved_and_recovery_disables_purge() {
        let dir = test_dir("corrupt");
        fs::write(dir.join("state.json"), b"{invalid").unwrap();

        let (data, degraded) = load_persisted(&dir, &StateWriter::new()).unwrap();

        assert!(degraded);
        assert!(data.degraded);
        assert!(fs::read_dir(&dir).unwrap().any(|entry| {
            entry
                .unwrap()
                .file_name()
                .to_string_lossy()
                .starts_with("state.json.corrupt-")
        }));
        assert!(dir.join("startup-error.log").exists());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn state_read_error_is_not_treated_as_first_launch() {
        let dir = test_dir("unreadable");
        fs::create_dir(dir.join("state.json")).unwrap();

        assert!(load_persisted(&dir, &StateWriter::new()).is_err());
        assert!(!dir.join("accounts.json").exists());
        let _ = fs::remove_dir_all(dir);
    }
}
