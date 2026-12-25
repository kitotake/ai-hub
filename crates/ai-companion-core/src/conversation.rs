//! Conversation : messages, état de livraison et sélection du contexte envoyé au fournisseur d'IA.
//!
//! Pur : ni disque, ni réseau, ni horloge, ni générateur d'identifiants (la plateforme fournit `id` et `now`).
//! L'historique est stocké **à part** du profil et des souvenirs : le consigne système (profil + souvenirs
//! autorisés) est reconstruite à chaque envoi et n'est jamais enregistrée, sinon un souvenir supprimé survivrait
//! dans l'historique. Les valeurs ci-dessous sont reprises dans `contract/companion/conversation-cases.json`.

use crate::text::{char_count, clean_multiline, clean_text};
use serde::{Deserialize, Serialize};

/// Taille maximale d'un message de l'utilisateur, en points de code Unicode.
pub const MAX_MESSAGE_CHARS: usize = 4000;
/// Taille maximale d'une réponse conservée ; au-delà, elle est tronquée (le fournisseur est une source non fiable).
pub const MAX_REPLY_CHARS: usize = 16_000;
/// Nombre maximal de messages dans une conversation.
pub const MAX_CONVERSATION_MESSAGES: usize = 2000;
/// Nombre maximal de messages envoyés comme contexte.
pub const MAX_CONTEXT_MESSAGES: usize = 40;
/// Budget de caractères du contexte (consigne système comprise).
pub const MAX_CONTEXT_CHARS: usize = 24_000;
/// Taille maximale du titre automatique d'une conversation.
pub const MAX_TITLE_CHARS: usize = 60;

wire_enum! {
    /// Qui a écrit le message.
    pub enum Role {
        User => "user",
        Companion => "companion",
    }
}

wire_enum! {
    /// État d'un message. Pour une réponse du compagnon, toujours `answered`.
    pub enum MessageStatus {
        Pending => "pending",
        Answered => "answered",
        Failed => "failed",
        Cancelled => "cancelled",
    }
}

wire_enum! {
    /// Raison d'un échec d'envoi, sans détail technique ni donnée personnelle.
    pub enum FailureKind {
        InvalidConfig => "invalid_config",
        Auth => "auth",
        RateLimited => "rate_limited",
        Network => "network",
        Timeout => "timeout",
        Server => "server",
        BadResponse => "bad_response",
    }
}

wire_enum! {
    /// Refus d'une opération sur une conversation.
    pub enum ConversationError {
        EmptyMessage => "empty_message",
        MessageTooLong => "message_too_long",
        ConversationFull => "conversation_full",
        MessageNotFound => "message_not_found",
        InvalidId => "invalid_id",
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Message {
    pub id: String,
    pub role: Role,
    pub text: String,
    /// Secondes Unix.
    pub created_at: u64,
    pub status: MessageStatus,
    #[serde(default)]
    pub failure: Option<FailureKind>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Conversation {
    pub id: String,
    pub companion_id: String,
    #[serde(default)]
    pub title: Option<String>,
    pub created_at: u64,
    pub updated_at: u64,
    #[serde(default)]
    pub messages: Vec<Message>,
}

/// Valide et nettoie le texte d'un message de l'utilisateur (retours à la ligne conservés).
pub fn validate_user_text(raw: &str) -> Result<String, ConversationError> {
    let text = clean_multiline(raw);
    if text.is_empty() {
        return Err(ConversationError::EmptyMessage);
    }
    if char_count(&text) > MAX_MESSAGE_CHARS {
        return Err(ConversationError::MessageTooLong);
    }
    Ok(text)
}

/// Nettoie une réponse du fournisseur et la tronque à [`MAX_REPLY_CHARS`] (avec « … »).
pub fn clean_reply(raw: &str) -> Result<String, ConversationError> {
    let text = clean_multiline(raw);
    if text.is_empty() {
        return Err(ConversationError::EmptyMessage);
    }
    if char_count(&text) <= MAX_REPLY_CHARS {
        return Ok(text);
    }
    let mut cut: String = text.chars().take(MAX_REPLY_CHARS - 1).collect();
    cut.push('…');
    Ok(cut)
}

fn title_from(text: &str) -> String {
    let first = clean_text(text.lines().next().unwrap_or_default());
    let first = first.as_str();
    if char_count(first) <= MAX_TITLE_CHARS {
        return first.to_owned();
    }
    let mut cut: String = first.chars().take(MAX_TITLE_CHARS - 1).collect();
    cut.push('…');
    cut
}

fn eligible(message: &Message) -> bool {
    match message.role {
        Role::Companion => true,
        Role::User => matches!(
            message.status,
            MessageStatus::Answered | MessageStatus::Pending
        ),
    }
}

/// Messages envoyés comme contexte, dans l'ordre chronologique : les plus récents d'abord retenus, dans la limite
/// de [`MAX_CONTEXT_MESSAGES`] et du budget de caractères (`system_chars` : taille de la consigne système).
/// Les messages de l'utilisateur restés sans réponse (échec, annulation) sont écartés ; le message le plus récent
/// est toujours conservé ; le contexte commence par un message de l'utilisateur.
pub fn select_context(messages: &[Message], system_chars: usize) -> Vec<&Message> {
    let budget = MAX_CONTEXT_CHARS.saturating_sub(system_chars);
    let mut picked: Vec<&Message> = Vec::new();
    let mut used = 0usize;
    for message in messages.iter().rev() {
        if !eligible(message) {
            continue;
        }
        let len = char_count(&message.text);
        if !picked.is_empty() && (picked.len() >= MAX_CONTEXT_MESSAGES || used + len > budget) {
            break;
        }
        used += len;
        picked.push(message);
    }
    picked.reverse();
    while picked.first().is_some_and(|m| m.role == Role::Companion) {
        picked.remove(0);
    }
    picked
}

impl Conversation {
    pub fn new(id: &str, companion_id: &str, now: u64) -> Conversation {
        Conversation {
            id: id.to_owned(),
            companion_id: companion_id.to_owned(),
            title: None,
            created_at: now,
            updated_at: now,
            messages: Vec::new(),
        }
    }

    fn ensure_room(&self, id: &str) -> Result<(), ConversationError> {
        if id.trim().is_empty() {
            return Err(ConversationError::InvalidId);
        }
        if self.messages.len() >= MAX_CONVERSATION_MESSAGES {
            return Err(ConversationError::ConversationFull);
        }
        Ok(())
    }

    /// Ajoute un message de l'utilisateur, en attente de réponse. Le premier message donne son titre à la conversation.
    pub fn push_user(&mut self, id: &str, raw: &str, now: u64) -> Result<(), ConversationError> {
        self.ensure_room(id)?;
        let text = validate_user_text(raw)?;
        if self.title.is_none() {
            self.title = Some(title_from(&text));
        }
        self.messages.push(Message {
            id: id.to_owned(),
            role: Role::User,
            text,
            created_at: now,
            status: MessageStatus::Pending,
            failure: None,
        });
        self.updated_at = now;
        Ok(())
    }

    /// Enregistre la réponse du compagnon **et** marque le message de l'utilisateur comme répondu, d'un seul geste :
    /// un message « répondu » a toujours sa réponse.
    pub fn complete(
        &mut self,
        user_message_id: &str,
        reply_id: &str,
        raw_reply: &str,
        now: u64,
    ) -> Result<(), ConversationError> {
        self.ensure_room(reply_id)?;
        let position = self
            .messages
            .iter()
            .position(|m| m.id == user_message_id && m.role == Role::User)
            .ok_or(ConversationError::MessageNotFound)?;
        let text = clean_reply(raw_reply)?;
        self.messages[position].status = MessageStatus::Answered;
        self.messages[position].failure = None;
        self.messages.push(Message {
            id: reply_id.to_owned(),
            role: Role::Companion,
            text,
            created_at: now,
            status: MessageStatus::Answered,
            failure: None,
        });
        self.updated_at = now;
        Ok(())
    }

    /// Change l'état d'un message de l'utilisateur (`pending`, `failed`, `cancelled`). `failure` n'a de sens que pour `failed`.
    pub fn set_status(
        &mut self,
        message_id: &str,
        status: MessageStatus,
        failure: Option<FailureKind>,
        now: u64,
    ) -> Result<(), ConversationError> {
        let message = self
            .messages
            .iter_mut()
            .find(|m| m.id == message_id && m.role == Role::User)
            .ok_or(ConversationError::MessageNotFound)?;
        message.status = status;
        message.failure = if status == MessageStatus::Failed {
            failure
        } else {
            None
        };
        self.updated_at = now;
        Ok(())
    }

    pub fn last_user(&self) -> Option<&Message> {
        self.messages.iter().rev().find(|m| m.role == Role::User)
    }

    pub fn context(&self, system_chars: usize) -> Vec<&Message> {
        select_context(&self.messages, system_chars)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn user(id: &str, status: MessageStatus, text: &str) -> Message {
        Message {
            id: id.into(),
            role: Role::User,
            text: text.into(),
            created_at: 1,
            status,
            failure: None,
        }
    }
    fn bot(id: &str, text: &str) -> Message {
        Message {
            id: id.into(),
            role: Role::Companion,
            text: text.into(),
            created_at: 1,
            status: MessageStatus::Answered,
            failure: None,
        }
    }

    #[test]
    fn user_text_is_cleaned_and_bounded() {
        assert_eq!(validate_user_text("a\r\n\r\n\r\nb  ").unwrap(), "a\n\nb");
        assert_eq!(
            validate_user_text(" \n\t "),
            Err(ConversationError::EmptyMessage)
        );
        assert_eq!(
            validate_user_text(&"x".repeat(MAX_MESSAGE_CHARS))
                .unwrap()
                .chars()
                .count(),
            MAX_MESSAGE_CHARS
        );
        assert_eq!(
            validate_user_text(&"x".repeat(MAX_MESSAGE_CHARS + 1)),
            Err(ConversationError::MessageTooLong)
        );
    }

    #[test]
    fn hidden_tag_characters_never_reach_the_model() {
        let hidden = format!("salut{}{}", '\u{E0041}', '\u{200B}');
        assert_eq!(validate_user_text(&hidden).unwrap(), "salut");
    }

    #[test]
    fn long_reply_is_truncated_with_an_ellipsis() {
        let reply = clean_reply(&"y".repeat(MAX_REPLY_CHARS + 50)).unwrap();
        assert_eq!(reply.chars().count(), MAX_REPLY_CHARS);
        assert!(reply.ends_with('…'));
    }

    #[test]
    fn exchange_flow_keeps_the_invariant_answered_means_replied() {
        let mut c = Conversation::new("c1", "k1", 10);
        c.push_user("m1", "Bonjour\nça va ?", 11).unwrap();
        assert_eq!(c.title.as_deref(), Some("Bonjour"));
        assert_eq!(c.messages[0].status, MessageStatus::Pending);
        c.complete("m1", "m2", "Très bien !", 12).unwrap();
        assert_eq!(c.messages[0].status, MessageStatus::Answered);
        assert_eq!(c.messages[1].role, Role::Companion);
        assert_eq!(c.updated_at, 12);
        assert_eq!(
            c.complete("nope", "m3", "x", 13),
            Err(ConversationError::MessageNotFound)
        );
    }

    #[test]
    fn failure_kind_is_only_kept_for_failed_messages() {
        let mut c = Conversation::new("c1", "k1", 1);
        c.push_user("m1", "hi", 2).unwrap();
        c.set_status("m1", MessageStatus::Failed, Some(FailureKind::Auth), 3)
            .unwrap();
        assert_eq!(c.messages[0].failure, Some(FailureKind::Auth));
        c.set_status("m1", MessageStatus::Cancelled, Some(FailureKind::Auth), 4)
            .unwrap();
        assert_eq!(c.messages[0].failure, None);
    }

    #[test]
    fn conversation_is_bounded() {
        let mut c = Conversation::new("c1", "k1", 1);
        for i in 0..MAX_CONVERSATION_MESSAGES {
            c.messages.push(bot(&format!("b{i}"), "x"));
        }
        assert_eq!(
            c.push_user("m", "hi", 2),
            Err(ConversationError::ConversationFull)
        );
        assert_eq!(c.push_user(" ", "hi", 2), Err(ConversationError::InvalidId));
    }

    #[test]
    fn context_skips_unanswered_messages_and_starts_with_the_user() {
        let messages = vec![
            bot("b0", "orphan reply"),
            user("u1", MessageStatus::Answered, "q1"),
            bot("b1", "a1"),
            user("u2", MessageStatus::Failed, "lost"),
            user("u3", MessageStatus::Cancelled, "lost too"),
            user("u4", MessageStatus::Pending, "q4"),
        ];
        let ids: Vec<&str> = select_context(&messages, 0)
            .iter()
            .map(|m| m.id.as_str())
            .collect();
        assert_eq!(ids, ["u1", "b1", "u4"]);
    }

    #[test]
    fn context_respects_count_and_budget_but_keeps_the_latest_message() {
        let mut messages: Vec<Message> = Vec::new();
        for i in 0..60 {
            messages.push(user(&format!("u{i}"), MessageStatus::Answered, "q"));
            messages.push(bot(&format!("b{i}"), "a"));
        }
        messages.push(user("last", MessageStatus::Pending, "q"));
        let picked = select_context(&messages, 0);
        assert!(picked.len() <= MAX_CONTEXT_MESSAGES);
        assert_eq!(picked.last().unwrap().id, "last");
        assert_eq!(picked.first().unwrap().role, Role::User);

        let big = vec![
            user("a", MessageStatus::Answered, &"x".repeat(100)),
            user("b", MessageStatus::Pending, &"y".repeat(100)),
        ];
        let tight = select_context(&big, MAX_CONTEXT_CHARS - 100);
        assert_eq!(
            tight.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(),
            ["b"]
        );
        let over = select_context(&big, MAX_CONTEXT_CHARS * 2);
        assert_eq!(
            over.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(),
            ["b"],
            "le message le plus récent est toujours envoyé"
        );
    }
}
