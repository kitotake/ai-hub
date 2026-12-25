//! Client d'un fournisseur « compatible OpenAI » : `POST {base}/chat/completions`.
//!
//! Garanties (testées sans clé réelle, contre de faux serveurs locaux) :
//! * la clé n'est envoyée que dans l'en-tête `Authorization`, jamais dans l'URL, jamais dans une erreur ;
//! * **aucune redirection n'est suivie** : une réponse 3xx n'envoie la clé nulle part ailleurs ;
//! * délais de connexion et total, plus une enveloppe de secours qui borne l'appel même si un maillon (résolution
//!   DNS bloquante, par exemple) ignore les délais de reqwest ;
//! * réponse bornée en taille ; texte de réponse traité comme donnée non fiable par l'appelant ;
//! * abandonner le futur de [`ChatProvider::complete`] abandonne la requête et ferme la connexion.

use crate::{
    config::ProviderConfig,
    error::ProviderError,
    provider::{ChatProvider, ProviderFactory},
    secret::Secret,
};
use ai_companion_core::{
    conversation::FailureKind,
    wire_openai::{
        classify_status, parse_chat_response, parse_error_detail, parse_retry_after, ChatRequest,
    },
};
use ai_companion_store::{validate_base_url, ProviderProfile};
use std::time::Duration;

/// Marge de l'enveloppe de secours au-delà du délai total de reqwest.
const BACKSTOP_MARGIN: Duration = Duration::from_secs(5);

pub struct OpenAiCompatible {
    client: reqwest::Client,
    endpoint: String,
    api_key: Option<Secret>,
    total_timeout: Duration,
    max_bytes: usize,
}

fn map_error(error: &reqwest::Error) -> ProviderError {
    // Jamais `error.to_string()` : il peut citer l'adresse complète.
    let kind = if error.is_timeout() {
        FailureKind::Timeout
    } else if error.is_builder() {
        FailureKind::InvalidConfig
    } else if error.is_decode() {
        FailureKind::BadResponse
    } else {
        FailureKind::Network
    };
    ProviderError::new(kind)
}

impl OpenAiCompatible {
    pub fn new(config: ProviderConfig) -> Result<Self, ProviderError> {
        let mut builder = reqwest::Client::builder()
            .connect_timeout(config.connect_timeout)
            .timeout(config.request_timeout)
            .redirect(reqwest::redirect::Policy::none())
            .pool_max_idle_per_host(0)
            .user_agent(concat!("AI-Hub-Companion/", env!("CARGO_PKG_VERSION")));
        if config.loopback {
            builder = builder.no_proxy();
        }
        let client = builder
            .build()
            .map_err(|_| ProviderError::new(FailureKind::InvalidConfig))?;
        Ok(Self {
            client,
            endpoint: format!("{}/chat/completions", config.base_url.trim_end_matches('/')),
            api_key: config.api_key,
            total_timeout: config.request_timeout,
            max_bytes: config.max_response_bytes,
        })
    }

    fn redact(&self, text: &str) -> String {
        match &self.api_key {
            Some(key) => key.redact(text),
            None => text.to_owned(),
        }
    }

    async fn call(&self, request: &ChatRequest) -> Result<String, ProviderError> {
        let mut builder = self.client.post(&self.endpoint).json(request);
        if let Some(key) = &self.api_key {
            builder = builder.bearer_auth(key.expose());
        }
        let mut response = builder.send().await.map_err(|e| map_error(&e))?;
        let status = response.status();
        let retry_after = response
            .headers()
            .get(reqwest::header::RETRY_AFTER)
            .and_then(|v| v.to_str().ok())
            .and_then(parse_retry_after);

        // Lecture bornée : `None` si la réponse dépasse la limite.
        let mut body: Option<Vec<u8>> = Some(Vec::new());
        if response
            .content_length()
            .is_some_and(|n| n > self.max_bytes as u64)
        {
            body = None;
        }
        while body.is_some() {
            match response.chunk().await.map_err(|e| map_error(&e))? {
                Some(chunk) => {
                    let buffer = body.as_mut().expect("tampon présent");
                    if buffer.len() + chunk.len() > self.max_bytes {
                        body = None;
                    } else {
                        buffer.extend_from_slice(&chunk);
                    }
                }
                None => break,
            }
        }
        let text = body.map(|bytes| String::from_utf8_lossy(&bytes).into_owned());

        if !status.is_success() {
            let detail = text
                .as_deref()
                .and_then(parse_error_detail)
                .map(|d| self.redact(&d));
            return Err(ProviderError {
                kind: classify_status(status.as_u16()),
                detail,
                retry_after,
            });
        }
        let text = text.ok_or_else(|| ProviderError::new(FailureKind::BadResponse))?;
        parse_chat_response(&text).map_err(|_| ProviderError::new(FailureKind::BadResponse))
    }
}

impl ChatProvider for OpenAiCompatible {
    async fn complete(&self, request: ChatRequest) -> Result<String, ProviderError> {
        match tokio::time::timeout(self.total_timeout + BACKSTOP_MARGIN, self.call(&request)).await
        {
            Ok(result) => result,
            Err(_) => Err(ProviderError::new(FailureKind::Timeout)),
        }
    }
}

impl std::fmt::Debug for OpenAiCompatible {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OpenAiCompatible")
            .field("endpoint", &self.endpoint)
            .field("api_key", &self.api_key.as_ref().map(|_| "***"))
            .finish()
    }
}

/// Fabrique de production : un client par envoi, configuré depuis le profil fournisseur.
#[derive(Debug, Clone)]
pub struct OpenAiFactory {
    pub connect_timeout: Duration,
    pub request_timeout: Duration,
}

impl Default for OpenAiFactory {
    fn default() -> Self {
        Self {
            connect_timeout: crate::DEFAULT_CONNECT_TIMEOUT,
            request_timeout: crate::DEFAULT_REQUEST_TIMEOUT,
        }
    }
}

impl ProviderFactory for OpenAiFactory {
    type Provider = OpenAiCompatible;

    fn build(
        &self,
        profile: &ProviderProfile,
        api_key: Option<Secret>,
    ) -> Result<OpenAiCompatible, ProviderError> {
        let base = validate_base_url(&profile.base_url)
            .map_err(|_| ProviderError::new(FailureKind::InvalidConfig))?;
        let mut config =
            ProviderConfig::new(base.url, profile.model.clone(), api_key, base.loopback);
        config.connect_timeout = self.connect_timeout;
        config.request_timeout = self.request_timeout;
        OpenAiCompatible::new(config)
    }
}
