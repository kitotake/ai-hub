//! Décisions pures : navigation, popups, janitor, purge, identifiants.

use std::collections::{HashMap, HashSet};
use url::Url;
use uuid::Uuid;

/// M4 — liste blanche de schémas pour la navigation d'une webview de compte.
/// Ajouter un schéma seulement si les tests manuels T4a/T4b/T9 prouvent qu'il est nécessaire.
pub fn nav_scheme_ok(url: &Url) -> bool {
    matches!(url.scheme(), "https" | "http" | "about" | "blob")
}

/// M3 — que faire d'une demande `window.open` / `target=_blank`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PopupAction {
    /// Ouvrir l'URL dans le navigateur par défaut.
    OpenExternally,
    /// Popup de connexion Google (accounts.google.com) : bloquée, message « email sign-in ».
    BlockGoogleSignIn,
    /// Schéma non https (http, mailto, tel, …) : bloqué, message distinct.
    BlockScheme,
}

pub fn popup_policy(url: &Url) -> PopupAction {
    if url.scheme() != "https" {
        return PopupAction::BlockScheme;
    }
    match url.host_str() {
        Some(h) if h.trim_end_matches('.') == "accounts.google.com" => {
            PopupAction::BlockGoogleSignIn
        }
        _ => PopupAction::OpenExternally,
    }
}

/// E3 — ids à décharger, calculés de façon pure.
/// À appeler **sous le verrou `ops`** puis, juste avant chaque `close()`, de nouveau pour
/// revalider. Ignore l'instance active et les ids qui n'existent plus (`known`).
/// `threshold_secs` est déjà résolu par l'appelant (ne pas appeler si la politique est « jamais »).
pub fn due_ids(
    hidden_since: &HashMap<String, u64>,
    active: Option<&str>,
    known: &HashSet<String>,
    threshold_secs: u64,
    now_secs: u64,
) -> Vec<String> {
    let mut out: Vec<String> = hidden_since
        .iter()
        .filter(|(id, since)| {
            known.contains(id.as_str())
                && active != Some(id.as_str())
                && now_secs.saturating_sub(**since) >= threshold_secs
        })
        .map(|(id, _)| id.clone())
        .collect();
    out.sort();
    out
}

/// M5 — ne purger que l'intersection {ids demandés} ∩ {orphelins actuels}.
#[derive(Debug, PartialEq, Eq)]
pub enum PurgeRefused {
    /// L'état a été reconstruit (lecture/parse raté) : tout profil paraît orphelin, on refuse.
    Degraded,
}

pub fn purge_targets(
    requested: &[String],
    orphans: &[String],
    degraded: bool,
) -> Result<Vec<String>, PurgeRefused> {
    if degraded {
        return Err(PurgeRefused::Degraded);
    }
    let orphan_set: HashSet<&str> = orphans.iter().map(String::as_str).collect();
    let mut seen: HashSet<&str> = HashSet::new();
    Ok(requested
        .iter()
        .filter(|id| orphan_set.contains(id.as_str()) && seen.insert(id.as_str()))
        .cloned()
        .collect())
}

/// L4 — accepte uniquement la forme canonique (minuscules, avec tirets). Rejette
/// `{…}`, `urn:uuid:…`, sans tirets, majuscules : une seule chaîne par profil.
pub fn canonical_uuid(s: &str) -> Option<String> {
    let parsed = Uuid::parse_str(s).ok()?;
    let canonical = parsed.hyphenated().to_string();
    (canonical == s).then_some(canonical)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn u(s: &str) -> Url {
        Url::parse(s).unwrap()
    }

    #[test]
    fn nav_whitelist() {
        for ok in [
            "https://claude.ai/",
            "http://x.test/",
            "about:blank",
            "blob:https://claude.ai/abc",
        ] {
            assert!(nav_scheme_ok(&u(ok)), "{ok}");
        }
        for ko in [
            "file:///c:/x",
            "tauri://localhost",
            "ipc://x",
            "asset://x",
            "ftp://x",
            "javascript:alert(1)",
            "data:text/html,hi",
            "view-source:https://x",
            "mailto:a@b.c",
            "ms-settings:network",
        ] {
            assert!(!nav_scheme_ok(&u(ko)), "{ko}");
        }
    }

    #[test]
    fn popup_cases() {
        use PopupAction::*;
        assert_eq!(
            popup_policy(&u("https://docs.google.com/document/d/1")),
            OpenExternally
        );
        assert_eq!(
            popup_policy(&u("https://www.google.com/search?q=x")),
            OpenExternally
        );
        assert_eq!(popup_policy(&u("https://maps.google.com/")), OpenExternally);
        assert_eq!(
            popup_policy(&u("https://accounts.google.com/o/oauth2/auth")),
            BlockGoogleSignIn
        );
        assert_eq!(
            popup_policy(&u("https://ACCOUNTS.google.com./signin")),
            BlockGoogleSignIn
        );
        assert_eq!(
            popup_policy(&u("https://accounts.google.com.evil.com/")),
            OpenExternally
        );
        assert_eq!(popup_policy(&u("http://docs.google.com/")), BlockScheme);
        assert_eq!(popup_policy(&u("mailto:a@b.c")), BlockScheme);
        assert_eq!(popup_policy(&u("tel:+33123456789")), BlockScheme);
    }

    #[test]
    fn due_ids_cases() {
        let hs: HashMap<String, u64> = [("a", 0u64), ("b", 90), ("c", 0), ("gone", 0), ("act", 0)]
            .into_iter()
            .map(|(k, v)| (k.to_string(), v))
            .collect();
        let known: HashSet<String> = ["a", "b", "c", "act"]
            .into_iter()
            .map(String::from)
            .collect();
        // seuil 60 s, now = 100 : a, c échus ; b (10 s) non ; act actif ; gone inconnu.
        assert_eq!(due_ids(&hs, Some("act"), &known, 60, 100), vec!["a", "c"]);
        // l'instance qui vient d'être sélectionnée n'est plus dans hidden_since
        let mut hs2 = hs.clone();
        hs2.remove("a");
        assert_eq!(due_ids(&hs2, Some("act"), &known, 60, 100), vec!["c"]);
        // horloge qui recule : pas de panique
        assert!(due_ids(&hs, None, &known, 60, 0).is_empty());
    }

    #[test]
    fn purge_cases() {
        let req: Vec<String> = ["a", "b", "a", "zzz"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let orph: Vec<String> = ["a", "b", "c"].iter().map(|s| s.to_string()).collect();
        assert_eq!(purge_targets(&req, &orph, false).unwrap(), vec!["a", "b"]);
        assert_eq!(
            purge_targets(&req, &orph, true),
            Err(PurgeRefused::Degraded)
        );
        assert!(purge_targets(&[], &orph, false).unwrap().is_empty());
    }

    #[test]
    fn uuid_canonical() {
        let ok = "123e4567-e89b-42d3-a456-426614174000";
        assert_eq!(canonical_uuid(ok).as_deref(), Some(ok));
        assert!(canonical_uuid("123e4567e89b42d3a456426614174000").is_none());
        assert!(canonical_uuid("{123e4567-e89b-42d3-a456-426614174000}").is_none());
        assert!(canonical_uuid("urn:uuid:123e4567-e89b-42d3-a456-426614174000").is_none());
        assert!(canonical_uuid("123E4567-E89B-42D3-A456-426614174000").is_none());
        assert!(canonical_uuid("nope").is_none());
    }
}
