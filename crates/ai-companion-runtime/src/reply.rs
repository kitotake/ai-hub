//! Envoi d'un message : de la saisie de l'utilisateur à la réponse enregistrée dans l'historique.
//!
//! Ordre garanti :
//! 1. **Contrôles sans effet** : compagnon et profil existent, un fournisseur est lié, l'utilisateur a consenti à
//!    cet hôte, la clé se lit, le texte est valide. Un échec ici n'écrit rien (le texte reste dans la zone de saisie).
//! 2. Le message de l'utilisateur est **écrit avant** l'appel réseau (état `pending`).
//! 3. La consigne système (profil + souvenirs **autorisés**) est reconstruite à chaque envoi et **jamais
//!    enregistrée** : un souvenir supprimé ne survit pas dans l'historique.
//! 4. L'appel réseau tourne dans une tâche abandonnable ; l'issue (réponse, échec, annulation) est engagée
//!    atomiquement par [`Inflight::commit`].
//!
//! Une requête en cours par compagnon ; une réponse arrivée après la suppression du compagnon n'écrit rien.

use crate::{
    error::ProviderError,
    inflight::{BeginError, CancelOutcome, Inflight},
    provider::{ChatProvider, ProviderFactory},
    secret::Secret,
};
use ai_companion_core::{
    conversation::{
        validate_user_text, Conversation, ConversationError, FailureKind, MessageStatus,
    },
    memory::MemoryStore,
    profile::AgeStatus,
    prompt::{build_system_prompt, build_voice_system_prompt},
    text::char_count,
    wire_openai::build_chat_request,
};
use ai_companion_store::{
    consent_is_valid, new_id, secret_name, ProviderProfile, Repository, SecretStore, StoreError,
};
use std::{
    sync::Arc,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tokio::task::AbortHandle;

/// Attente maximale d'une annulation (l'abandon d'une requête muette est immédiat).
const CANCEL_WAIT: Duration = Duration::from_secs(1);
const CANCEL_COMPANION_WAIT: Duration = Duration::from_secs(2);

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Ce que l'utilisateur envoie.
#[derive(Debug, Clone)]
pub enum Input {
    /// Un nouveau message.
    New(String),
    /// Renvoyer le dernier message de l'utilisateur, resté sans réponse (échec, annulation, envoi interrompu) : pas de doublon.
    Retry(String),
}

#[derive(Debug, Clone)]
pub struct SendRequest {
    /// Identifiant de la requête, choisi par l'interface (UUID) : c'est lui qui permet d'annuler pendant l'attente.
    pub request_id: String,
    pub companion_id: String,
    /// Conversation existante ; absent pour en ouvrir une (avec un nouveau message seulement).
    pub conversation_id: Option<String>,
    pub input: Input,
    /// Âge connu de l'utilisateur (jamais déclaré par l'interface) : protège les profils réservés aux adultes.
    pub age: AgeStatus,
    /// Utilise des consignes adaptées à la conversation vocale.
    pub voice: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OutcomeStatus {
    Answered,
    Failed {
        kind: FailureKind,
        detail: Option<String>,
        retry_after: Option<u64>,
    },
    Cancelled,
}

#[derive(Debug, Clone)]
pub struct SendOutcome {
    pub conversation: Conversation,
    pub status: OutcomeStatus,
}

/// Refus avant tout effet (rien n'est écrit), ou compagnon disparu pendant l'envoi.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SendError {
    InvalidRequest,
    Busy,
    NotFound,
    NoProfile,
    NoProvider,
    NoConsent,
    SecretStore,
    /// Texte ou réglage invalide (code : `empty_message`, `message_too_long`, `invalid_config`, `not_retryable`…).
    Invalid(String),
    /// Le compagnon a été supprimé pendant l'envoi : rien n'a été recréé.
    Gone,
    Store(StoreError),
}

impl SendError {
    pub fn code(&self) -> String {
        match self {
            SendError::InvalidRequest => "invalid_request".into(),
            SendError::Busy => "busy".into(),
            SendError::NotFound => "not_found".into(),
            SendError::NoProfile => "no_profile".into(),
            SendError::NoProvider => "no_provider".into(),
            SendError::NoConsent => "no_consent".into(),
            SendError::SecretStore => "secret_store".into(),
            SendError::Invalid(code) => code.clone(),
            SendError::Gone => "gone".into(),
            SendError::Store(error) => error.to_string(),
        }
    }
}

impl std::fmt::Display for SendError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.code())
    }
}

impl std::error::Error for SendError {}

fn from_store(error: StoreError) -> SendError {
    match error {
        StoreError::NotFound => SendError::NotFound,
        StoreError::InvalidId => SendError::InvalidRequest,
        StoreError::Invalid(code) => SendError::Invalid(code),
        other => SendError::Store(other),
    }
}

fn from_conversation(error: ConversationError) -> SendError {
    SendError::Invalid(error.wire().to_owned())
}

/// Libère la place du compagnon quoi qu'il arrive (retour anticipé, erreur, annulation).
struct Claim {
    inflight: Arc<Inflight>,
    id: String,
}

impl Drop for Claim {
    fn drop(&mut self) {
        self.inflight.finish(&self.id);
    }
}

/// Si le futur de `send` est abandonné, la requête réseau l'est aussi.
struct AbortOnDrop(AbortHandle);

impl Drop for AbortOnDrop {
    fn drop(&mut self) {
        self.0.abort();
    }
}

async fn wait_until(mut done: impl FnMut() -> bool, max: Duration) {
    let start = Instant::now();
    while !done() && start.elapsed() < max {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}

pub struct ReplyEngine<F: ProviderFactory> {
    repo: Arc<Repository>,
    secrets: Arc<dyn SecretStore>,
    inflight: Arc<Inflight>,
    factory: Arc<F>,
}

impl<F: ProviderFactory> ReplyEngine<F> {
    pub fn new(
        repo: Arc<Repository>,
        secrets: Arc<dyn SecretStore>,
        inflight: Arc<Inflight>,
        factory: Arc<F>,
    ) -> Self {
        Self {
            repo,
            secrets,
            inflight,
            factory,
        }
    }

    pub fn inflight(&self) -> &Arc<Inflight> {
        &self.inflight
    }

    /// Contrôles sans effet : rien n'est écrit tant qu'ils n'ont pas tous réussi.
    fn preflight(
        &self,
        request: &SendRequest,
    ) -> Result<(ProviderProfile, F::Provider), SendError> {
        let data = self
            .repo
            .read_companion(&request.companion_id)
            .map_err(from_store)?;
        if data.profile.is_none() {
            return Err(SendError::NoProfile);
        }
        let profile = self
            .repo
            .provider_for(&request.companion_id)
            .map_err(from_store)?
            .ok_or(SendError::NoProvider)?;
        if !consent_is_valid(&profile) {
            return Err(SendError::NoConsent);
        }
        let key = self
            .secrets
            .get(&secret_name(&profile.id))
            .map_err(|_| SendError::SecretStore)?
            .map(Secret::new);
        let provider = self
            .factory
            .build(&profile, key)
            .map_err(|e| SendError::Invalid(e.kind.wire().to_owned()))?;
        Ok((profile, provider))
    }

    /// Écrit un état d'échec ou d'annulation sur le message de l'utilisateur et renvoie la conversation.
    fn persist_status(
        &self,
        companion_id: &str,
        conversation_id: &str,
        message_id: &str,
        status: MessageStatus,
        failure: Option<FailureKind>,
    ) -> Result<Conversation, StoreError> {
        self.repo
            .modify_conversation(companion_id, conversation_id, |c| {
                c.set_status(message_id, status, failure, unix_now())?;
                Ok(c.clone())
            })
    }

    fn finished_cancelled(
        &self,
        companion_id: &str,
        conversation_id: &str,
        message_id: &str,
    ) -> Result<SendOutcome, SendError> {
        let conversation = self
            .persist_status(
                companion_id,
                conversation_id,
                message_id,
                MessageStatus::Cancelled,
                None,
            )
            .map_err(|e| {
                if e == StoreError::NotFound {
                    SendError::Gone
                } else {
                    from_store(e)
                }
            })?;
        Ok(SendOutcome {
            conversation,
            status: OutcomeStatus::Cancelled,
        })
    }

    fn failed(
        &self,
        companion_id: &str,
        conversation_id: &str,
        message_id: &str,
        error: ProviderError,
    ) -> Result<SendOutcome, SendError> {
        let conversation = self
            .persist_status(
                companion_id,
                conversation_id,
                message_id,
                MessageStatus::Failed,
                Some(error.kind),
            )
            .map_err(|e| {
                if e == StoreError::NotFound {
                    SendError::Gone
                } else {
                    from_store(e)
                }
            })?;
        Ok(SendOutcome {
            conversation,
            status: OutcomeStatus::Failed {
                kind: error.kind,
                detail: error.detail,
                retry_after: error.retry_after,
            },
        })
    }

    pub async fn send(&self, request: SendRequest) -> Result<SendOutcome, SendError> {
        let request_id =
            ai_companion_store::layout::parse_id(&request.request_id).map_err(from_store)?;
        let companion_id =
            ai_companion_store::layout::parse_id(&request.companion_id).map_err(from_store)?;
        if let Input::New(text) = &request.input {
            validate_user_text(text).map_err(from_conversation)?;
        }

        // 1. Place du compagnon, puis contrôles sans effet.
        self.inflight
            .begin(&request_id, &companion_id)
            .map_err(|e| match e {
                BeginError::Busy => SendError::Busy,
                BeginError::Duplicate => SendError::InvalidRequest,
            })?;
        let _claim = Claim {
            inflight: Arc::clone(&self.inflight),
            id: request_id.clone(),
        };
        let (provider_profile, provider) = self.preflight(&request)?;

        // 2. Le message de l'utilisateur est écrit avant l'appel réseau.
        let now = unix_now();
        let (conversation_id, message_id) = match &request.input {
            Input::New(text) => {
                let conversation_id = match &request.conversation_id {
                    Some(id) => id.clone(),
                    None => {
                        self.repo
                            .create_conversation(&companion_id, now)
                            .map_err(from_store)?
                            .id
                    }
                };
                let message_id = new_id();
                self.repo
                    .modify_conversation(&companion_id, &conversation_id, |c| {
                        Ok(c.push_user(&message_id, text, now)?)
                    })
                    .map_err(from_store)?;
                (conversation_id, message_id)
            }
            Input::Retry(message_id) => {
                let conversation_id = request
                    .conversation_id
                    .clone()
                    .ok_or(SendError::InvalidRequest)?;
                self.repo
                    .modify_conversation(&companion_id, &conversation_id, |c| {
                        let last = c.last_user().ok_or(StoreError::NotFound)?;
                        // `pending` : envoi interrompu par un arrêt brutal. Aucune requête n'est en cours pour ce
                        // compagnon (`begin` l'a garanti) : le message n'attend plus rien, on peut le renvoyer.
                        let retryable = matches!(
                            last.status,
                            MessageStatus::Failed
                                | MessageStatus::Cancelled
                                | MessageStatus::Pending
                        );
                        if last.id != *message_id || !retryable {
                            return Err(StoreError::Invalid("not_retryable".into()));
                        }
                        c.set_status(message_id, MessageStatus::Pending, None, now)?;
                        Ok(())
                    })
                    .map_err(from_store)?;
                (conversation_id, message_id.clone())
            }
        };

        // 3. Consigne système reconstruite sur un état cohérent ; jamais enregistrée.
        let snapshot = self
            .repo
            .snapshot(&companion_id, &conversation_id)
            .map_err(|e| {
                if e == StoreError::NotFound {
                    SendError::Gone
                } else {
                    from_store(e)
                }
            })?;
        let prepared = match (
            &snapshot.data.profile,
            MemoryStore::from_state(snapshot.data.memory.clone()),
        ) {
            (Some(profile), Ok(memory)) => {
                if request.voice {
                    build_voice_system_prompt(profile, request.age, &memory.usable())
                } else {
                    build_system_prompt(profile, request.age, &memory.usable())
                }
                    .map_err(|_| ProviderError::new(FailureKind::InvalidConfig))
            }
            _ => Err(ProviderError::new(FailureKind::InvalidConfig)),
        };
        let system = match prepared {
            Ok(system) => system,
            Err(error) => return self.failed(&companion_id, &conversation_id, &message_id, error),
        };
        let context = snapshot.conversation.context(char_count(&system));
        let chat = build_chat_request(&provider_profile.model, &system, &context);

        // 4. Appel réseau abandonnable.
        let task = tokio::spawn(async move { provider.complete(chat).await });
        self.inflight.attach(&request_id, task.abort_handle());
        let _abort = AbortOnDrop(task.abort_handle());
        let joined = task.await;

        let outcome: Result<String, ProviderError> = match joined {
            Ok(result) => result,
            Err(join_error) if join_error.is_cancelled() => {
                self.inflight.finish(&request_id);
                return self.finished_cancelled(&companion_id, &conversation_id, &message_id);
            }
            Err(_) => Err(ProviderError::new(FailureKind::BadResponse)), // la tâche a paniqué
        };

        match outcome {
            Ok(text) => {
                let reply_id = new_id();
                let committed = self.inflight.commit(&request_id, || {
                    self.repo
                        .modify_conversation(&companion_id, &conversation_id, |c| {
                            c.complete(&message_id, &reply_id, &text, unix_now())?;
                            Ok(c.clone())
                        })
                });
                match committed {
                    Err(()) => {
                        self.finished_cancelled(&companion_id, &conversation_id, &message_id)
                    }
                    Ok(Ok(conversation)) => Ok(SendOutcome {
                        conversation,
                        status: OutcomeStatus::Answered,
                    }),
                    Ok(Err(StoreError::NotFound)) => Err(SendError::Gone),
                    Ok(Err(other)) => self.failed(
                        &companion_id,
                        &conversation_id,
                        &message_id,
                        ProviderError::with_detail(
                            FailureKind::BadResponse,
                            Some(other.to_string()),
                        ),
                    ),
                }
            }
            Err(error) => {
                let committed = self.inflight.commit(&request_id, || {
                    self.persist_status(
                        &companion_id,
                        &conversation_id,
                        &message_id,
                        MessageStatus::Failed,
                        Some(error.kind),
                    )
                });
                match committed {
                    Err(()) => {
                        self.finished_cancelled(&companion_id, &conversation_id, &message_id)
                    }
                    Ok(Ok(conversation)) => Ok(SendOutcome {
                        conversation,
                        status: OutcomeStatus::Failed {
                            kind: error.kind,
                            detail: error.detail,
                            retry_after: error.retry_after,
                        },
                    }),
                    Ok(Err(StoreError::NotFound)) => Err(SendError::Gone),
                    Ok(Err(other)) => Err(from_store(other)),
                }
            }
        }
    }

    /// Annule une requête et attend (au plus 1 s) qu'elle soit effectivement terminée.
    pub async fn cancel(&self, request_id: &str) -> CancelOutcome {
        let outcome = self.inflight.cancel(request_id);
        if outcome == CancelOutcome::Cancelled {
            wait_until(|| !self.inflight.contains(request_id), CANCEL_WAIT).await;
        }
        outcome
    }

    /// Annule toutes les requêtes en cours et attend qu'elles soient terminées (effacement de toutes les données).
    pub async fn cancel_everything(&self) -> usize {
        let count = self.inflight.cancel_all();
        if count > 0 {
            wait_until(|| self.inflight.is_empty(), CANCEL_COMPANION_WAIT).await;
        }
        count
    }

    /// Annule la requête en cours d'un compagnon et attend qu'elle soit terminée (suppression du compagnon).
    pub async fn cancel_companion(&self, companion_id: &str) -> usize {
        let count = self.inflight.cancel_for_companion(companion_id);
        if count > 0 {
            wait_until(
                || !self.inflight.is_busy(companion_id),
                CANCEL_COMPANION_WAIT,
            )
            .await;
        }
        count
    }
}
