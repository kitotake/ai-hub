//! Fenêtre AI Companion : une vraie fenêtre Tauri, indépendante de la fenêtre principale d'AI Hub.
//!
//! * Elle charge `companion.html` (entrée frontend à part) : la sidebar ne charge aucun code de Companion.
//! * Elle n'entre jamais dans `layout()` : son libellé (`companion`) n'a pas le préfixe `acc-`, et les fonctions
//!   qui dimensionnent la sidebar et la fenêtre principale ne la connaissent pas.
//! * La fermer, la recharger, ou fermer la fenêtre principale **annule réellement** les requêtes en cours.
//!
//! Les fonctions de ce fichier ne sont pas des commandes : la commande `open_companion_window` est dans
//! `companion.rs`. Toute création de fenêtre se fait depuis une commande `async` (règle Windows du README).

use crate::companion::CompanionRuntime;
use tauri::{
    webview::PageLoadEvent, AppHandle, Manager, WebviewUrl, WebviewWindowBuilder, Window,
    WindowEvent,
};

pub const LABEL: &str = "companion";
const PAGE: &str = "companion.html";

fn cancel_everything(app: &AppHandle) {
    if let Some(runtime) = app.try_state::<CompanionRuntime>() {
        runtime.cancel_all();
    }
}

/// Ouvre la fenêtre, ou la ramène au premier plan si elle existe déjà.
pub fn open(app: &AppHandle) -> Result<(), String> {
    if let Some(window) = app.get_webview_window(LABEL) {
        let _ = window.unminimize();
        let _ = window.show();
        return window.set_focus().map_err(|e| e.to_string());
    }
    let handle = app.clone();
    WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App(PAGE.into()))
        .title("AI Companion")
        .inner_size(1040.0, 720.0)
        .min_inner_size(680.0, 480.0)
        .center()
        // Un rechargement de la page abandonne la requête dont plus personne n'attend la réponse.
        .on_page_load(move |_, payload| {
            if payload.event() == PageLoadEvent::Started {
                cancel_everything(&handle);
            }
        })
        .build()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// Branché une fois sur l'application : réagit aux fenêtres Companion et principale **sans rien changer** au
/// gestionnaire d'événements propre de la fenêtre principale.
pub fn on_window_event(window: &Window, event: &WindowEvent) {
    let closing = matches!(
        event,
        WindowEvent::CloseRequested { .. } | WindowEvent::Destroyed
    );
    if !closing {
        return;
    }
    let app = window.app_handle();
    match window.label() {
        LABEL => cancel_everything(app),
        // Fermer AI Hub ferme Companion (sinon le processus resterait vivant avec une seule fenêtre).
        "main" => {
            cancel_everything(app);
            if let Some(companion) = app.get_webview_window(LABEL) {
                let _ = companion.destroy();
            }
        }
        _ => {}
    }
}
