//! Format des échanges avec un fournisseur « compatible OpenAI » (OpenAI, Ollama via `/v1`, et beaucoup d'autres).
//!
//! Pur : construit la requête et analyse la réponse, sans réseau. Le crate d'exécution (`ai-companion-runtime`)
//! envoie les octets ; les cas attendus sont dans `contract/companion/openai-wire-cases.json`.

use crate::conversation::{FailureKind, Message, Role};
use crate::text::{char_count, clean_multiline, clean_text};
use serde::Serialize;
use serde_json::Value;

wire_enum! {
    /// Réponse du fournisseur inutilisable.
    pub enum WireError {
        InvalidJson => "invalid_json",
        NoChoice => "no_choice",
        EmptyReply => "empty_reply",
    }
}

/// Plus long détail d'erreur du fournisseur affiché à l'utilisateur.
pub const MAX_DETAIL_CHARS: usize = 200;
/// Plus longue attente `Retry-After` retenue, en secondes.
pub const MAX_RETRY_AFTER_SECS: u64 = 3600;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WireMessage {
    pub role: &'static str,
    pub content: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ChatRequest {
    pub model: String,
    pub messages: Vec<WireMessage>,
    pub stream: bool,
}

/// Requête de complétion : la consigne système d'abord, puis le contexte. Aucun secret n'y figure ; pas de
/// `max_tokens` ni de température (les paramètres acceptés varient d'un modèle à l'autre).
pub fn build_chat_request(model: &str, system: &str, context: &[&Message]) -> ChatRequest {
    let mut messages = Vec::with_capacity(context.len() + 1);
    messages.push(WireMessage {
        role: "system",
        content: system.to_owned(),
    });
    for message in context {
        let role = match message.role {
            Role::User => "user",
            Role::Companion => "assistant",
        };
        messages.push(WireMessage {
            role,
            content: message.text.clone(),
        });
    }
    ChatRequest {
        model: model.to_owned(),
        messages,
        stream: false,
    }
}

/// Texte de la première réponse. Accepte un contenu textuel ou une liste de parties `{ "text": … }`.
pub fn parse_chat_response(body: &str) -> Result<String, WireError> {
    let value: Value = serde_json::from_str(body).map_err(|_| WireError::InvalidJson)?;
    let choice = value
        .get("choices")
        .and_then(Value::as_array)
        .and_then(|choices| choices.first())
        .ok_or(WireError::NoChoice)?;
    let raw = match choice.pointer("/message/content") {
        Some(Value::String(text)) => text.clone(),
        Some(Value::Array(parts)) => parts
            .iter()
            .filter_map(|p| p.get("text").and_then(Value::as_str))
            .collect::<Vec<_>>()
            .join(""),
        _ => String::new(),
    };
    let text = clean_multiline(&raw);
    if text.is_empty() {
        return Err(WireError::EmptyReply);
    }
    Ok(text)
}

/// Détail d'erreur lisible (`error.message`, `error` textuel ou `message`), nettoyé et borné ; `None` s'il n'y en a pas.
pub fn parse_error_detail(body: &str) -> Option<String> {
    let value: Value = serde_json::from_str(body).ok()?;
    let raw = value
        .pointer("/error/message")
        .or_else(|| value.get("error"))
        .or_else(|| value.get("message"))
        .and_then(Value::as_str)?;
    let text = clean_text(raw);
    if text.is_empty() {
        return None;
    }
    if char_count(&text) <= MAX_DETAIL_CHARS {
        return Some(text);
    }
    let mut cut: String = text.chars().take(MAX_DETAIL_CHARS - 1).collect();
    cut.push('…');
    Some(cut)
}

/// Raison d'échec correspondant à un code HTTP non réussi.
pub fn classify_status(status: u16) -> FailureKind {
    match status {
        401..=403 => FailureKind::Auth,
        408 => FailureKind::Timeout,
        429 => FailureKind::RateLimited,
        400 | 404 | 405 | 410 | 422 => FailureKind::InvalidConfig,
        500..=599 => FailureKind::Server,
        _ => FailureKind::BadResponse,
    }
}

/// `Retry-After` en secondes (forme numérique seulement), borné à [`MAX_RETRY_AFTER_SECS`] et d'au moins 1.
pub fn parse_retry_after(value: &str) -> Option<u64> {
    let trimmed = value.trim();
    if trimmed.is_empty() || !trimmed.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let secs: u64 = trimmed.parse().ok().unwrap_or(MAX_RETRY_AFTER_SECS);
    Some(secs.clamp(1, MAX_RETRY_AFTER_SECS))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::conversation::MessageStatus;

    fn msg(role: Role, text: &str) -> Message {
        Message {
            id: "i".into(),
            role,
            text: text.into(),
            created_at: 1,
            status: MessageStatus::Answered,
            failure: None,
        }
    }

    #[test]
    fn request_starts_with_the_system_prompt_and_maps_roles() {
        let (a, b) = (msg(Role::User, "salut"), msg(Role::Companion, "coucou"));
        let request = build_chat_request("m", "SYS", &[&a, &b]);
        assert_eq!(
            request.messages[0],
            WireMessage {
                role: "system",
                content: "SYS".into()
            }
        );
        assert_eq!(request.messages[1].role, "user");
        assert_eq!(request.messages[2].role, "assistant");
        assert!(!request.stream);
        let json = serde_json::to_string(&request).unwrap();
        assert!(!json.contains("api_key") && !json.contains("Authorization"));
    }

    #[test]
    fn response_text_content_and_parts_are_accepted() {
        let plain = r#"{"choices":[{"message":{"content":" Salut !\r\n"}}]}"#;
        assert_eq!(parse_chat_response(plain).unwrap(), "Salut !");
        let parts = r#"{"choices":[{"message":{"content":[{"type":"text","text":"A"},{"type":"text","text":"B"}]}}]}"#;
        assert_eq!(parse_chat_response(parts).unwrap(), "AB");
    }

    #[test]
    fn unusable_responses_are_classified() {
        assert_eq!(parse_chat_response("<html>"), Err(WireError::InvalidJson));
        assert_eq!(
            parse_chat_response(r#"{"choices":[]}"#),
            Err(WireError::NoChoice)
        );
        assert_eq!(
            parse_chat_response(r#"{"choices":[{"message":{"content":null}}]}"#),
            Err(WireError::EmptyReply)
        );
        assert_eq!(
            parse_chat_response(r#"{"choices":[{"message":{"content":"  \n "}}]}"#),
            Err(WireError::EmptyReply)
        );
    }

    #[test]
    fn error_detail_is_extracted_cleaned_and_bounded() {
        assert_eq!(
            parse_error_detail(r#"{"error":{"message":"Incorrect  API key"}}"#).as_deref(),
            Some("Incorrect API key")
        );
        assert_eq!(
            parse_error_detail(r#"{"error":"model not found"}"#).as_deref(),
            Some("model not found")
        );
        assert_eq!(parse_error_detail("not json"), None);
        assert_eq!(parse_error_detail(r#"{"error":{"code":1}}"#), None);
        let long = format!(r#"{{"error":{{"message":"{}"}}}}"#, "z".repeat(500));
        assert_eq!(
            parse_error_detail(&long).unwrap().chars().count(),
            MAX_DETAIL_CHARS
        );
    }

    #[test]
    fn statuses_and_retry_after() {
        assert_eq!(classify_status(401), FailureKind::Auth);
        assert_eq!(classify_status(429), FailureKind::RateLimited);
        assert_eq!(classify_status(404), FailureKind::InvalidConfig);
        assert_eq!(classify_status(503), FailureKind::Server);
        assert_eq!(classify_status(302), FailureKind::BadResponse);
        assert_eq!(parse_retry_after("30"), Some(30));
        assert_eq!(parse_retry_after("0"), Some(1));
        assert_eq!(
            parse_retry_after("999999999999999999999"),
            Some(MAX_RETRY_AFTER_SECS)
        );
        assert_eq!(parse_retry_after("Wed, 21 Oct 2026 07:28:00 GMT"), None);
        assert_eq!(parse_retry_after(""), None);
    }
}
