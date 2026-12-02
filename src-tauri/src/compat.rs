//! Adapter for Tauri APIs whose exact signatures could not be verified offline (Tauri 2.13.0).
//!
//! Evidence: the 2.13.0 release notes add `AppHandle::fetch_profile_identifiers` and
//! `AppHandle::remove_profile` (profiles = WebView2 named profiles on Windows). Their deprecated
//! predecessor was `pub async fn fetch_data_store_identifiers(&self) -> Result<Vec<[u8; 16]>>`, so the
//! new pair is assumed to be `async` and to use `[u8; 16]` identifiers. If compilation fails on a
//! call below, fix ONLY this file: the rest of the program goes through these two functions.
use tauri::AppHandle;

pub async fn list_profiles(app: &AppHandle) -> Result<Vec<[u8; 16]>, String> {
    app.fetch_profile_identifiers()
        .await
        .map_err(|e| e.to_string())
}

pub async fn remove_profile(app: &AppHandle, id: [u8; 16]) -> Result<(), String> {
    app.remove_profile(id).await.map_err(|e| e.to_string())
}
