//! Validation des réglages d'un fournisseur d'IA. Aucune requête n'est faite ici.

use ai_companion_core::text::{char_count, clean_text};
use url::{Host, Url};

pub const MAX_PROVIDERS: usize = 5;
pub const MAX_LABEL_CHARS: usize = 40;
pub const MAX_MODEL_CHARS: usize = 100;
pub const MAX_URL_CHARS: usize = 300;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BaseUrl {
    /// Forme normalisée : sans barre finale, sans port par défaut (`https://api.openai.com/v1`).
    pub url: String,
    /// Hôte en minuscules : c'est lui que couvre le consentement.
    pub host: String,
    /// `localhost`, `127.0.0.0/8` ou `::1` : seul cas où le HTTP en clair est accepté.
    pub loopback: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfigError {
    InvalidUrl,
    /// HTTP en clair vers un hôte qui n'est pas la machine locale.
    InsecureUrl,
    UrlHasCredentials,
    InvalidLabel,
    InvalidModel,
}

impl ConfigError {
    pub fn code(self) -> &'static str {
        match self {
            ConfigError::InvalidUrl => "invalid_url",
            ConfigError::InsecureUrl => "insecure_url",
            ConfigError::UrlHasCredentials => "url_has_credentials",
            ConfigError::InvalidLabel => "invalid_label",
            ConfigError::InvalidModel => "invalid_model",
        }
    }
}

/// Saisie de l'utilisateur pour créer (`id` absent) ou modifier un profil fournisseur.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderInput {
    pub id: Option<String>,
    pub label: String,
    pub base_url: String,
    pub model: String,
}

/// HTTPS partout ; HTTP seulement vers la machine locale (Ollama) ; ni identifiants, ni paramètres, ni fragment dans l'adresse.
pub fn validate_base_url(raw: &str) -> Result<BaseUrl, ConfigError> {
    let raw = raw.trim();
    if raw.is_empty() || char_count(raw) > MAX_URL_CHARS {
        return Err(ConfigError::InvalidUrl);
    }
    let url = Url::parse(raw).map_err(|_| ConfigError::InvalidUrl)?;
    if !matches!(url.scheme(), "http" | "https") {
        return Err(ConfigError::InvalidUrl);
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err(ConfigError::UrlHasCredentials);
    }
    if url.query().is_some() || url.fragment().is_some() {
        return Err(ConfigError::InvalidUrl);
    }
    let loopback = match url.host().ok_or(ConfigError::InvalidUrl)? {
        Host::Domain(domain) => {
            let domain = domain.to_ascii_lowercase();
            domain == "localhost" || domain.ends_with(".localhost")
        }
        Host::Ipv4(ip) => ip.is_loopback(),
        Host::Ipv6(ip) => ip.is_loopback(),
    };
    if url.scheme() == "http" && !loopback {
        return Err(ConfigError::InsecureUrl);
    }
    let host = url
        .host_str()
        .ok_or(ConfigError::InvalidUrl)?
        .to_ascii_lowercase();
    let path = url.path().trim_end_matches('/');
    Ok(BaseUrl {
        url: format!("{}{path}", url.origin().ascii_serialization()),
        host,
        loopback,
    })
}

pub fn validate_label(raw: &str) -> Result<String, ConfigError> {
    let label = clean_text(raw);
    if label.is_empty() || char_count(&label) > MAX_LABEL_CHARS {
        return Err(ConfigError::InvalidLabel);
    }
    Ok(label)
}

/// Nom de modèle : une seule « parole » (`gpt-4o`, `llama3.2:latest`), sans espace.
pub fn validate_model(raw: &str) -> Result<String, ConfigError> {
    let model = clean_text(raw);
    if model.is_empty() || char_count(&model) > MAX_MODEL_CHARS || model.contains(' ') {
        return Err(ConfigError::InvalidModel);
    }
    Ok(model)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn https_anywhere_and_normalised() {
        let ok = validate_base_url(" https://API.openai.com/v1/ ").unwrap();
        assert_eq!(
            ok,
            BaseUrl {
                url: "https://api.openai.com/v1".into(),
                host: "api.openai.com".into(),
                loopback: false
            }
        );
        assert_eq!(
            validate_base_url("https://example.com:443").unwrap().url,
            "https://example.com"
        );
        assert_eq!(
            validate_base_url("https://example.com:8443/a/b//")
                .unwrap()
                .url,
            "https://example.com:8443/a/b"
        );
    }

    #[test]
    fn plain_http_only_on_loopback() {
        for local in [
            "http://localhost:11434/v1",
            "http://127.0.0.1:11434",
            "http://[::1]:11434/v1",
            "http://ollama.localhost/v1",
        ] {
            let ok = validate_base_url(local).unwrap();
            assert!(ok.loopback, "{local}");
        }
        for remote in [
            "http://example.com/v1",
            "http://192.168.1.10:11434",
            "http://10.0.0.5",
            "http://localhost.evil.com/v1",
        ] {
            assert_eq!(
                validate_base_url(remote),
                Err(ConfigError::InsecureUrl),
                "{remote}"
            );
        }
    }

    #[test]
    fn credentials_queries_fragments_and_other_schemes_are_refused() {
        assert_eq!(
            validate_base_url("https://user:pw@example.com"),
            Err(ConfigError::UrlHasCredentials)
        );
        assert_eq!(
            validate_base_url("https://user@example.com"),
            Err(ConfigError::UrlHasCredentials)
        );
        assert_eq!(
            validate_base_url("https://example.com/v1?key=abc"),
            Err(ConfigError::InvalidUrl)
        );
        assert_eq!(
            validate_base_url("https://example.com/v1#x"),
            Err(ConfigError::InvalidUrl)
        );
        for bad in [
            "",
            "   ",
            "ftp://example.com",
            "file:///etc/passwd",
            "javascript:alert(1)",
            "not a url",
            "https://",
        ] {
            assert_eq!(
                validate_base_url(bad),
                Err(ConfigError::InvalidUrl),
                "{bad}"
            );
        }
        assert_eq!(
            validate_base_url(&format!("https://example.com/{}", "a".repeat(300))),
            Err(ConfigError::InvalidUrl)
        );
    }

    #[test]
    fn label_and_model_rules() {
        assert_eq!(validate_label("  Mon  Ollama ").unwrap(), "Mon Ollama");
        assert_eq!(validate_label(" "), Err(ConfigError::InvalidLabel));
        assert_eq!(
            validate_label(&"x".repeat(41)),
            Err(ConfigError::InvalidLabel)
        );
        assert_eq!(
            validate_model("llama3.2:latest").unwrap(),
            "llama3.2:latest"
        );
        assert_eq!(validate_model("gpt 4"), Err(ConfigError::InvalidModel));
        assert_eq!(validate_model(""), Err(ConfigError::InvalidModel));
    }
}
