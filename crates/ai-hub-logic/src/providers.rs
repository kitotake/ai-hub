//! Registre des IA (fournisseurs) gérées par AI Hub : page d'accueil, hôtes autorisés pour les
//! liens collés, hôtes d'authentification et classification de page par fournisseur.
//!
//! ⚠ Les adresses et hôtes d'authentification ci-dessous viennent de la connaissance générale,
//! pas d'une vérification en direct : tester chaque connexion (tests manuels T4a/T4b du README)
//! et corriger ce registre si un fournisseur a changé de domaine. L'ordre compte : le premier
//! est le fournisseur par défaut (Claude), et `src/providers.ts` doit rester identique
//! (`scripts/check-providers.mjs` le vérifie).

use url::Url;

/// Une IA utilisable dans une instance.
#[derive(Debug)]
pub struct Provider {
    pub id: &'static str,
    pub name: &'static str,
    /// Page ouverte à la création, au bouton « Home » et en repli du bouton « Browser ».
    /// La valeur de Claude préserve l'ancienne page d'accueil de l'application.
    pub home: &'static str,
    /// Domaines (sous-domaines inclus) du service : seuls ces hôtes sont acceptés pour un lien
    /// collé dans la barre « Paste a link ».
    pub hosts: &'static [&'static str],
    /// Domaines de connexion propres au fournisseur (testés avant `hosts`).
    pub auth_hosts: &'static [&'static str],
    /// Préfixes de chemin, sur les hôtes du service, qui signifient « page de connexion ».
    pub login_paths: &'static [&'static str],
}

pub const DEFAULT_PROVIDER_ID: &str = "claude";

/// Connexion Google (Gemini, et « Continuer avec Google » ailleurs).
pub const GOOGLE_AUTH_HOST: &str = "accounts.google.com";

pub const PROVIDERS: &[Provider] = &[
    Provider {
        id: "claude",
        name: "Claude",
        home: "https://claude.ai/",
        hosts: &["claude.ai", "claude.com", "anthropic.com"],
        auth_hosts: &[],
        login_paths: &["/login"],
    },
    Provider {
        id: "chatgpt",
        name: "ChatGPT",
        home: "https://chatgpt.com/",
        hosts: &["chatgpt.com", "openai.com"],
        auth_hosts: &["auth.openai.com"],
        login_paths: &["/auth"],
    },
    Provider {
        id: "gemini",
        name: "Gemini",
        home: "https://gemini.google.com/app",
        hosts: &["gemini.google.com"],
        auth_hosts: &[],
        login_paths: &[],
    },
    Provider {
        id: "perplexity",
        name: "Perplexity",
        home: "https://www.perplexity.ai/",
        hosts: &["perplexity.ai"],
        auth_hosts: &[],
        login_paths: &[],
    },
    Provider {
        id: "copilot",
        name: "Copilot",
        home: "https://copilot.microsoft.com/",
        hosts: &["copilot.microsoft.com"],
        auth_hosts: &["login.microsoftonline.com", "login.live.com"],
        login_paths: &[],
    },
    Provider {
        id: "grok",
        name: "Grok",
        home: "https://grok.com/",
        hosts: &["grok.com", "x.ai"],
        auth_hosts: &["accounts.x.ai"],
        login_paths: &[],
    },
    Provider {
        id: "deepseek",
        name: "DeepSeek",
        home: "https://chat.deepseek.com/",
        hosts: &["deepseek.com"],
        auth_hosts: &[],
        login_paths: &[],
    },
    Provider {
        id: "mistral",
        name: "Le Chat",
        home: "https://chat.mistral.ai/chat",
        hosts: &["mistral.ai"],
        auth_hosts: &["auth.mistral.ai"],
        login_paths: &[],
    },
    Provider {
        id: "metaai",
        name: "Meta AI",
        home: "https://www.meta.ai/",
        hosts: &["meta.ai"],
        auth_hosts: &["facebook.com"],
        login_paths: &[],
    },
    Provider {
        id: "poe",
        name: "Poe",
        home: "https://poe.com/",
        hosts: &["poe.com"],
        auth_hosts: &[],
        login_paths: &[],
    },
    Provider {
        id: "huggingchat",
        name: "HuggingChat",
        home: "https://huggingface.co/chat",
        hosts: &["huggingface.co"],
        auth_hosts: &[],
        login_paths: &["/login"],
    },
];

/// Fournisseur par id exact, `None` si inconnu.
pub fn provider(id: &str) -> Option<&'static Provider> {
    PROVIDERS.iter().find(|p| p.id == id)
}

/// Fournisseur par id, ou Claude si l'id est inconnu (ancien `state.json`, id corrompu).
pub fn provider_or_default(id: &str) -> &'static Provider {
    provider(id).unwrap_or(&PROVIDERS[0])
}

/// `host` est `domain` ou un sous-domaine de `domain` (frontière de point :
/// `claude.ai.evil.com` ne correspond pas à `claude.ai`). Les deux sont en minuscules.
pub fn host_matches(host: &str, domain: &str) -> bool {
    let h = host.trim_end_matches('.');
    h == domain
        || (h.len() > domain.len()
            && h.ends_with(domain)
            && h.as_bytes()[h.len() - domain.len() - 1] == b'.')
}

impl Provider {
    /// L'hôte appartient-il au service de ce fournisseur ?
    pub fn owns_host(&self, host: &str) -> bool {
        self.hosts.iter().any(|d| host_matches(host, d))
    }

    /// L'hôte est-il une page de connexion propre à ce fournisseur ?
    pub fn is_auth_host(&self, host: &str) -> bool {
        self.auth_hosts.iter().any(|d| host_matches(host, d))
    }
}

/// Valide un lien collé pour une instance de ce fournisseur (https + hôte du service).
/// Prend une `Url` déjà analysée : la partie syntaxe (trim, schéma implicite…) reste celle de
/// `parse_navigable` existant.
pub fn check_navigable(p: &Provider, url: Url) -> Result<Url, String> {
    if url.scheme() != "https" {
        return Err("Only https links can be opened inside an instance.".into());
    }
    match url.host_str() {
        Some(h) if p.owns_host(h) => Ok(url),
        _ => Err(format!(
            "Only {} links can be opened inside a {} instance.",
            p.hosts.join(", "),
            p.name
        )),
    }
}

/// Classe une page pour l'état affiché dans la barre latérale :
/// `"error" | "google" | "login" | "ready" | "other"`.
pub fn classify_for(p: &Provider, url: &Url) -> &'static str {
    if url.scheme() == "chrome-error" {
        return "error";
    }
    let Some(host) = url.host_str() else {
        return "other";
    };
    if host_matches(host, GOOGLE_AUTH_HOST) {
        return "google";
    }
    if p.is_auth_host(host) {
        return "login";
    }
    if p.owns_host(host) {
        if p.login_paths.iter().any(|lp| url.path().starts_with(lp)) {
            "login"
        } else {
            "ready"
        }
    } else {
        "other"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn u(s: &str) -> Url {
        Url::parse(s).unwrap()
    }

    #[test]
    fn registry_is_sane() {
        assert_eq!(PROVIDERS[0].id, DEFAULT_PROVIDER_ID);
        let mut ids = HashSet::new();
        for p in PROVIDERS {
            assert!(ids.insert(p.id), "id dupliqué : {}", p.id);
            assert!(
                p.id.chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()),
                "id invalide : {}",
                p.id
            );
            assert!(!p.name.is_empty());
            let home = u(p.home);
            assert_eq!(home.scheme(), "https", "{}", p.id);
            assert!(
                p.owns_host(home.host_str().unwrap()),
                "{} : home hors hosts",
                p.id
            );
            assert_eq!(
                classify_for(p, &home),
                "ready",
                "{} : home mal classée",
                p.id
            );
            for d in p.hosts.iter().chain(p.auth_hosts) {
                assert_eq!(*d, d.to_ascii_lowercase(), "{d} doit être en minuscules");
                assert!(
                    !d.contains("://") && !d.contains('/'),
                    "{d} doit être un domaine nu"
                );
            }
        }
    }

    #[test]
    fn lookup() {
        assert_eq!(provider("chatgpt").unwrap().name, "ChatGPT");
        assert!(provider("nope").is_none());
        assert!(provider("ChatGPT").is_none()); // id exact, pas de casse approximative
        assert_eq!(provider_or_default("nope").id, "claude");
    }

    #[test]
    fn host_boundary() {
        assert!(host_matches("claude.ai", "claude.ai"));
        assert!(host_matches("www.claude.ai", "claude.ai"));
        assert!(host_matches("claude.ai.", "claude.ai"));
        assert!(!host_matches("claude.ai.evil.com", "claude.ai"));
        assert!(!host_matches("evilclaude.ai", "claude.ai"));
        assert!(!host_matches("ai", "claude.ai"));
    }

    #[test]
    fn pasted_links_are_checked_per_provider() {
        let claude = provider("claude").unwrap();
        let gpt = provider("chatgpt").unwrap();
        assert!(check_navigable(claude, u("https://claude.ai/chat/abc")).is_ok());
        assert!(check_navigable(gpt, u("https://chatgpt.com/c/abc")).is_ok());
        // une instance ne reçoit pas les liens d'une autre IA
        assert!(check_navigable(gpt, u("https://claude.ai/chat/abc")).is_err());
        assert!(check_navigable(claude, u("https://chatgpt.com/c/abc")).is_err());
        // https obligatoire, frontière de point respectée
        assert!(check_navigable(gpt, u("http://chatgpt.com/")).is_err());
        assert!(check_navigable(gpt, u("https://chatgpt.com.evil.com/")).is_err());
        let msg = check_navigable(gpt, u("https://example.com/")).unwrap_err();
        assert!(msg.contains("chatgpt.com") && msg.contains("ChatGPT"));
    }

    #[test]
    fn classification() {
        let claude = provider("claude").unwrap();
        assert_eq!(classify_for(claude, &u("https://claude.ai/login")), "login");
        assert_eq!(classify_for(claude, &u("https://claude.ai/new")), "ready");
        assert_eq!(
            classify_for(claude, &u("https://accounts.google.com/o/oauth2/v2/auth")),
            "google"
        );
        assert_eq!(classify_for(claude, &u("https://example.com/")), "other");
        assert_eq!(classify_for(claude, &u("about:blank")), "other");
        assert_eq!(
            classify_for(claude, &u("chrome-error://chromewebdata/")),
            "error"
        );

        let gpt = provider("chatgpt").unwrap();
        assert_eq!(
            classify_for(gpt, &u("https://auth.openai.com/log-in")),
            "login"
        );
        assert_eq!(
            classify_for(gpt, &u("https://chatgpt.com/auth/login")),
            "login"
        );
        assert_eq!(classify_for(gpt, &u("https://chatgpt.com/c/1")), "ready");
        // un hôte d'un autre fournisseur est « other » ici
        assert_eq!(classify_for(gpt, &u("https://claude.ai/new")), "other");

        let copilot = provider("copilot").unwrap();
        assert_eq!(
            classify_for(
                copilot,
                &u("https://login.microsoftonline.com/common/oauth2")
            ),
            "login"
        );
    }
}
