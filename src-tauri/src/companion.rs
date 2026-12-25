//! AI Companion — colle Tauri mince.
//!
//! Toute la logique vit dans des crates testés en CI sans Tauri : `ai-companion-core` (règles pures),
//! `ai-companion-store` (disque : compagnons, historique, profils fournisseur, suppression complète) et
//! `ai-companion-runtime` (client HTTP, annulation réelle, envoi d'un message). Ce fichier ne fait que traduire
//! des commandes en appels à ces crates, et leurs erreurs en codes lisibles par l'interface.
//!
//! * Aucune commande ne touche au réseau autrement que par `ai-companion-runtime` : le webview n'envoie jamais de
//!   requête lui-même (la CSP n'autorise que l'IPC).
//! * Les commandes sont `async` : elles s'exécutent hors du thread principal (règle Windows du README).
//! * Les erreurs renvoyées sont des codes courts (`not_found`, `busy`, `no_consent`, `invalid: …`), sans chemin
//!   ni contenu ; l'interface choisit son texte.
//! * La clé d'API n'est jamais renvoyée ni journalisée : seul `has_key` sort d'ici.

use crate::{companion_window, credentials};
use ai_companion_core::{
    conversation::{Conversation, Message, MessageStatus, Role},
    memory::{MemoryError, MemoryItem, MemoryKind, MemoryState, MemoryStore},
    profile::{AffectionLevel, AgeStatus, CompanionProfile, Relationship},
    speakable::{speakable, Speakable},
    text::clean_text,
    voice::{choose_voice, may_read_aloud, readiness, InputMode, SpeechOrigin, VoiceBlock, VoiceCapabilities, VoiceChoice, VoiceSettings},
    voice_session::{step as voice_step, Transition, VoiceEvent, VoiceState},
    wire_openai::build_chat_request,
};
use ai_companion_runtime::{
    reply::Input, CancelOutcome, ChatProvider, Inflight, OpenAiFactory, OutcomeStatus,
    ProviderFactory, ReplyEngine, Secret, SendRequest,
};
use ai_companion_store::{
    consent_is_valid, new_id, secret_name, CompanionData, CompanionSummary, ConversationSummary,
    DeletionPreview, DeletionReport, ProviderInput, ProviderProfile, Repository, SecretStore,
    StoreError,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tauri::{AppHandle, State};

/// Âge de l'utilisateur tel que l'application le connaît. Aucune vérification d'âge n'existe encore : il reste
/// **inconnu**, donc les profils réservés aux adultes (affectueux, romantique) restent fermés, partout (création,
/// enregistrement, envoi). Quand une vérification sera décidée, elle remplacera cette seule fonction.
pub fn current_age_status() -> AgeStatus {
    AgeStatus::Unknown
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Phrase à saisir pour effacer toutes les données (le nom du compagnon sert pour un compagnon).
const WIPE_CONFIRMATION: &str = "SUPPRIMER";

/// État géré par Tauri : le dépôt, le coffre des clés et le moteur d'envoi.
pub struct CompanionRuntime {
    repo: Arc<Repository>,
    secrets: Arc<dyn SecretStore>,
    engine: Arc<ReplyEngine<OpenAiFactory>>,
    /// Codes d'avertissement de la reprise au démarrage (clé non effacée, suppression incomplète…).
    notices: Mutex<Vec<String>>,
    /// Conversation vocale ouverte par compagnon, gardée en mémoire seulement pour reprendre le contexte oral.
    voice_conversations: Mutex<HashMap<String, String>>,
}

pub type CompanionState<'a> = State<'a, CompanionRuntime>;

impl CompanionRuntime {
    /// `app_dir` : dossier de données de l'application ; Companion y range `companions/`.
    pub fn new(app_dir: PathBuf) -> Self {
        let repo = Arc::new(Repository::new(app_dir.join("companions")));
        let secrets = credentials::platform_store();
        let engine = Arc::new(ReplyEngine::new(
            repo.clone(),
            secrets.clone(),
            Arc::new(Inflight::new()),
            Arc::new(OpenAiFactory::default()),
        ));
        // Termine les suppressions interrompues et retente les clés restées en échec.
        let notices = match repo.recover_pending(&*secrets) {
            Ok(report) => report.warnings,
            Err(error) => vec![error.to_string()],
        };
        Self {
            repo,
            secrets,
            engine,
            notices: Mutex::new(notices),
            voice_conversations: Mutex::new(HashMap::new()),
        }
    }

    /// Abandonne toutes les requêtes en cours (fermeture de la fenêtre, rechargement de la page).
    pub fn cancel_all(&self) {
        self.engine.inflight().cancel_all();
    }

    fn notices(&self) -> Vec<String> {
        self.notices
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }
}

fn err(error: impl std::fmt::Display) -> String {
    error.to_string()
}

fn memory_error(error: MemoryError) -> StoreError {
    StoreError::Invalid(format!("memory: {}", error.wire()))
}

// ---------------------------------------------------------------------------------------------------------------
// Fenêtre

/// Ouvre la fenêtre Companion (ou la ramène au premier plan).
#[tauri::command]
pub async fn open_companion_window(app: AppHandle) -> Result<(), String> {
    companion_window::open(&app)
}

// ---------------------------------------------------------------------------------------------------------------
// Compagnons

#[derive(Debug, Serialize)]
pub struct CompanionOverview {
    pub companions: Vec<CompanionSummary>,
    pub active_id: Option<String>,
    pub notices: Vec<String>,
    /// Les clés d'API peuvent-elles être enregistrées sur ce système ?
    pub secret_store: bool,
    /// Âge connu de l'utilisateur et ce qu'il autorise : l'interface n'en recopie pas les règles, elle les affiche.
    pub age_status: AgeStatus,
    pub allowed_relationships: Vec<Relationship>,
    pub max_affection: AffectionLevel,
}

#[tauri::command]
pub async fn list_companions(rt: CompanionState<'_>) -> Result<CompanionOverview, String> {
    let companions = rt.repo.list_companions().map_err(err)?;
    let active_id = companions.iter().find(|c| c.active).map(|c| c.id.clone());
    let age = current_age_status();
    Ok(CompanionOverview {
        companions,
        active_id,
        notices: rt.notices(),
        secret_store: credentials::available(),
        age_status: age,
        allowed_relationships: Relationship::allowed_for(age),
        max_affection: AffectionLevel::cap_for(age),
    })
}

/// Crée un compagnon ; l'identifiant est fabriqué ici, jamais par l'interface.
#[tauri::command]
pub async fn create_companion(
    rt: CompanionState<'_>,
    profile: Option<CompanionProfile>,
) -> Result<String, String> {
    let profile = match profile {
        Some(profile) => Some(
            profile
                .normalize(current_age_status())
                .map_err(|e| format!("invalid: profile:{}", e.wire()))?,
        ),
        None => None,
    };
    rt.repo.create_companion(profile).map_err(err)
}

#[tauri::command]
pub async fn set_active_companion(
    rt: CompanionState<'_>,
    companion_id: String,
) -> Result<(), String> {
    rt.repo.set_active(&companion_id).map_err(err)
}

#[tauri::command]
pub async fn get_companion_state(
    rt: CompanionState<'_>,
    companion_id: String,
) -> Result<CompanionData, String> {
    rt.repo.read_companion(&companion_id).map_err(err)
}

#[tauri::command]
pub async fn save_companion_profile(
    rt: CompanionState<'_>,
    companion_id: String,
    profile: CompanionProfile,
) -> Result<CompanionData, String> {
    let normalized = profile
        .normalize(current_age_status())
        .map_err(|e| format!("invalid: profile:{}", e.wire()))?;
    rt.repo
        .update_companion(&companion_id, |data| {
            data.profile = Some(normalized);
            Ok(data.clone())
        })
        .map_err(err)
}

// ---------------------------------------------------------------------------------------------------------------
// Mémoire

fn edit_memory(
    rt: &CompanionRuntime,
    companion_id: &str,
    edit: impl FnOnce(&mut MemoryStore) -> Result<(), MemoryError>,
) -> Result<MemoryState, String> {
    rt.repo
        .update_companion(companion_id, |data| {
            let mut memory = MemoryStore::from_state(data.memory.clone()).map_err(memory_error)?;
            edit(&mut memory).map_err(memory_error)?;
            data.memory = memory.to_state();
            Ok(data.memory.clone())
        })
        .map_err(err)
}

#[tauri::command]
pub async fn set_companion_memory_enabled(
    rt: CompanionState<'_>,
    companion_id: String,
    enabled: bool,
) -> Result<MemoryState, String> {
    edit_memory(&rt, &companion_id, |memory| {
        memory.set_enabled(enabled);
        Ok(())
    })
}

#[tauri::command]
pub async fn set_companion_memory_kind_allowed(
    rt: CompanionState<'_>,
    companion_id: String,
    kind: MemoryKind,
    allowed: bool,
) -> Result<MemoryState, String> {
    edit_memory(&rt, &companion_id, |memory| {
        memory.set_kind_allowed(kind, allowed);
        Ok(())
    })
}

#[tauri::command]
pub async fn add_companion_memory(
    rt: CompanionState<'_>,
    companion_id: String,
    kind: MemoryKind,
    text: String,
) -> Result<Vec<MemoryItem>, String> {
    edit_memory(&rt, &companion_id, |memory| {
        memory.remember(&new_id(), kind, &text, unix_now())
    })
    .map(|m| m.items)
}

#[tauri::command]
pub async fn update_companion_memory(
    rt: CompanionState<'_>,
    companion_id: String,
    memory_id: String,
    text: String,
) -> Result<Vec<MemoryItem>, String> {
    edit_memory(&rt, &companion_id, |memory| {
        memory.update_text(&memory_id, &text, unix_now())
    })
    .map(|m| m.items)
}

#[tauri::command]
pub async fn delete_companion_memory(
    rt: CompanionState<'_>,
    companion_id: String,
    memory_id: String,
) -> Result<Vec<MemoryItem>, String> {
    edit_memory(&rt, &companion_id, |memory| memory.delete(&memory_id)).map(|m| m.items)
}

#[tauri::command]
pub async fn clear_companion_memory(
    rt: CompanionState<'_>,
    companion_id: String,
) -> Result<Vec<MemoryItem>, String> {
    edit_memory(&rt, &companion_id, |memory| {
        memory.delete_all();
        Ok(())
    })
    .map(|m| m.items)
}

// ---------------------------------------------------------------------------------------------------------------
// Fournisseurs d'IA et clés

/// Profil fournisseur tel que l'interface le voit : jamais la clé, seulement si elle existe.
#[derive(Debug, Serialize)]
pub struct ProviderView {
    #[serde(flatten)]
    pub profile: ProviderProfile,
    pub has_key: bool,
    /// L'utilisateur a consenti à l'envoi de ses messages à l'hôte actuel de ce profil.
    pub consent_valid: bool,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProviderInputDto {
    pub id: Option<String>,
    pub label: String,
    pub base_url: String,
    pub model: String,
}

fn provider_view(rt: &CompanionRuntime, profile: ProviderProfile) -> ProviderView {
    let has_key = rt
        .secrets
        .get(&secret_name(&profile.id))
        .map(|key| key.is_some())
        .unwrap_or(false);
    ProviderView {
        consent_valid: consent_is_valid(&profile),
        has_key,
        profile,
    }
}

#[tauri::command]
pub async fn list_providers(rt: CompanionState<'_>) -> Result<Vec<ProviderView>, String> {
    let profiles = rt.repo.list_providers().map_err(err)?;
    Ok(profiles
        .into_iter()
        .map(|p| provider_view(&rt, p))
        .collect())
}

#[tauri::command]
pub async fn save_provider(
    rt: CompanionState<'_>,
    input: ProviderInputDto,
) -> Result<ProviderView, String> {
    let saved = rt
        .repo
        .save_provider(ProviderInput {
            id: input.id,
            label: input.label,
            base_url: input.base_url,
            model: input.model,
        })
        .map_err(err)?;
    Ok(provider_view(&rt, saved))
}

/// Supprime un profil, délie ses compagnons et efface sa clé. Renvoie des avertissements (codes).
#[tauri::command]
pub async fn delete_provider(
    rt: CompanionState<'_>,
    provider_id: String,
) -> Result<Vec<String>, String> {
    rt.repo
        .delete_provider(&provider_id, &*rt.secrets)
        .map_err(err)
}

/// Enregistre la clé d'API d'un profil dans le Gestionnaire d'identification. La clé n'est jamais renvoyée.
#[tauri::command]
pub async fn set_provider_key(
    rt: CompanionState<'_>,
    provider_id: String,
    key: String,
) -> Result<(), String> {
    let key = key.trim();
    if key.is_empty() || key.chars().count() > 500 || key.chars().any(char::is_control) {
        return Err("invalid: key".into());
    }
    let profile = rt.repo.get_provider(&provider_id).map_err(err)?;
    rt.secrets
        .set(&secret_name(&profile.id), key)
        .map_err(|e| format!("secret_store: {e}"))
}

#[tauri::command]
pub async fn clear_provider_key(rt: CompanionState<'_>, provider_id: String) -> Result<(), String> {
    let profile = rt.repo.get_provider(&provider_id).map_err(err)?;
    rt.secrets
        .delete(&secret_name(&profile.id))
        .map_err(|e| format!("secret_store: {e}"))
}

/// Lie un compagnon à un profil fournisseur (ou le délie avec `null`).
#[tauri::command]
pub async fn bind_companion_provider(
    rt: CompanionState<'_>,
    companion_id: String,
    provider_id: Option<String>,
) -> Result<(), String> {
    rt.repo
        .bind_provider(&companion_id, provider_id.as_deref())
        .map_err(err)
}

/// L'utilisateur consent à envoyer ses messages à l'hôte actuel du profil (retiré si l'hôte change).
#[tauri::command]
pub async fn grant_provider_consent(
    rt: CompanionState<'_>,
    provider_id: String,
) -> Result<ProviderView, String> {
    let profile = rt
        .repo
        .grant_consent(&provider_id, unix_now())
        .map_err(err)?;
    Ok(provider_view(&rt, profile))
}

#[tauri::command]
pub async fn revoke_provider_consent(
    rt: CompanionState<'_>,
    provider_id: String,
) -> Result<ProviderView, String> {
    let profile = rt.repo.revoke_consent(&provider_id).map_err(err)?;
    Ok(provider_view(&rt, profile))
}

#[derive(Debug, Serialize)]
pub struct ConnectionTest {
    pub ok: bool,
    pub failure: Option<String>,
    pub detail: Option<String>,
    pub retry_after: Option<u64>,
    pub latency_ms: u64,
}

/// Envoie une toute petite requête de contrôle au fournisseur (après consentement). Délai court : 15 s.
#[tauri::command]
pub async fn test_provider_connection(
    rt: CompanionState<'_>,
    provider_id: String,
) -> Result<ConnectionTest, String> {
    let profile = rt.repo.get_provider(&provider_id).map_err(err)?;
    if !consent_is_valid(&profile) {
        return Err("no_consent".into());
    }
    let key = rt
        .secrets
        .get(&secret_name(&profile.id))
        .map_err(|_| "secret_store".to_owned())?
        .map(Secret::new);
    let factory = OpenAiFactory {
        connect_timeout: Duration::from_secs(5),
        request_timeout: Duration::from_secs(15),
    };
    let started = Instant::now();
    let failed = |error: ai_companion_runtime::ProviderError, started: Instant| ConnectionTest {
        ok: false,
        failure: Some(error.kind.wire().to_owned()),
        detail: error.detail,
        retry_after: error.retry_after,
        latency_ms: started.elapsed().as_millis() as u64,
    };
    let provider = match factory.build(&profile, key) {
        Ok(provider) => provider,
        Err(error) => return Ok(failed(error, started)),
    };
    let probe = Message {
        id: new_id(),
        role: Role::User,
        text: "Réponds simplement : ok.".into(),
        created_at: unix_now(),
        status: MessageStatus::Pending,
        failure: None,
    };
    let request = build_chat_request(&profile.model, "Tu réponds très brièvement.", &[&probe]);
    Ok(match provider.complete(request).await {
        Ok(_) => ConnectionTest {
            ok: true,
            failure: None,
            detail: None,
            retry_after: None,
            latency_ms: started.elapsed().as_millis() as u64,
        },
        Err(error) => failed(error, started),
    })
}

// ---------------------------------------------------------------------------------------------------------------
// Conversations et envoi

#[tauri::command]
pub async fn list_conversations(
    rt: CompanionState<'_>,
    companion_id: String,
) -> Result<Vec<ConversationSummary>, String> {
    rt.repo.list_conversations(&companion_id).map_err(err)
}

#[tauri::command]
pub async fn get_conversation(
    rt: CompanionState<'_>,
    companion_id: String,
    conversation_id: String,
) -> Result<Conversation, String> {
    rt.repo
        .get_conversation(&companion_id, &conversation_id)
        .map_err(err)
}

#[tauri::command]
pub async fn create_conversation(
    rt: CompanionState<'_>,
    companion_id: String,
) -> Result<Conversation, String> {
    rt.repo
        .create_conversation(&companion_id, unix_now())
        .map_err(err)
}

#[tauri::command]
pub async fn delete_conversation(
    rt: CompanionState<'_>,
    companion_id: String,
    conversation_id: String,
) -> Result<(), String> {
    rt.repo
        .delete_conversation(&companion_id, &conversation_id)
        .map_err(err)
}

/// Efface tout l'historique d'un compagnon (profil et souvenirs intacts). Renvoie le nombre de conversations.
#[tauri::command]
pub async fn clear_conversation_history(
    rt: CompanionState<'_>,
    companion_id: String,
) -> Result<usize, String> {
    rt.repo.clear_history(&companion_id).map_err(err)
}

/// Issue d'un envoi : la conversation à jour et ce qui s'est passé. Un échec du fournisseur n'est pas une erreur de
/// commande : le message est enregistré (état `failed`) et l'interface propose « Réessayer ».
#[derive(Debug, Serialize)]
pub struct SendResult {
    pub conversation: Conversation,
    /// `answered`, `failed` ou `cancelled`.
    pub status: String,
    pub failure: Option<String>,
    pub detail: Option<String>,
    pub retry_after: Option<u64>,
}

impl From<ai_companion_runtime::SendOutcome> for SendResult {
    fn from(outcome: ai_companion_runtime::SendOutcome) -> Self {
        let (status, failure, detail, retry_after) = match outcome.status {
            OutcomeStatus::Answered => ("answered", None, None, None),
            OutcomeStatus::Cancelled => ("cancelled", None, None, None),
            OutcomeStatus::Failed {
                kind,
                detail,
                retry_after,
            } => ("failed", Some(kind.wire().to_owned()), detail, retry_after),
        };
        SendResult {
            conversation: outcome.conversation,
            status: status.to_owned(),
            failure,
            detail,
            retry_after,
        }
    }
}

/// Envoie un message. `request_id` (UUID choisi par l'interface) permet de l'annuler pendant l'attente.
/// `conversation_id` absent : une nouvelle conversation est ouverte. Rien n'est écrit si un contrôle échoue.
#[tauri::command]
pub async fn send_companion_message(
    rt: CompanionState<'_>,
    request_id: String,
    companion_id: String,
    conversation_id: Option<String>,
    text: String,
) -> Result<SendResult, String> {
    let request = SendRequest {
        request_id,
        companion_id,
        conversation_id,
        input: Input::New(text),
        age: current_age_status(),
        voice: false,
    };
    rt.engine
        .send(request)
        .await
        .map(SendResult::from)
        .map_err(|e| e.code())
}

/// Renvoie le dernier message de l'utilisateur resté sans réponse (échec ou annulation), sans le dupliquer.
#[tauri::command]
pub async fn retry_companion_message(
    rt: CompanionState<'_>,
    request_id: String,
    companion_id: String,
    conversation_id: String,
    message_id: String,
) -> Result<SendResult, String> {
    let request = SendRequest {
        request_id,
        companion_id,
        conversation_id: Some(conversation_id),
        input: Input::Retry(message_id),
        age: current_age_status(),
        voice: false,
    };
    rt.engine
        .send(request)
        .await
        .map(SendResult::from)
        .map_err(|e| e.code())
}

/// Annule réellement la requête (la connexion au fournisseur est fermée) et attend, au plus 1 s, qu'elle soit finie.
/// Renvoie `cancelled`, ou `already_finished` si elle n'était plus en cours.
#[tauri::command]
pub async fn cancel_companion_reply(
    rt: CompanionState<'_>,
    request_id: String,
) -> Result<String, String> {
    let outcome = match rt.engine.cancel(&request_id).await {
        CancelOutcome::Cancelled => "cancelled",
        CancelOutcome::AlreadyFinished => "already_finished",
    };
    Ok(outcome.to_owned())
}

/// Enregistre les réglages vocaux après validation par le noyau commun.
#[tauri::command]
pub async fn save_companion_voice(
    rt: CompanionState<'_>,
    companion_id: String,
    voice: VoiceSettings,
) -> Result<CompanionData, String> {
    let voice = voice
        .normalize()
        .map_err(|error| format!("invalid: voice:{}", error.wire()))?;
    rt.repo
        .update_companion(&companion_id, |data| {
            data.voice = voice;
            Ok(data.clone())
        })
        .map_err(err)
}

/// L'interface annonce les capacités du navigateur ; le noyau seul décide si la session peut démarrer.
#[tauri::command]
pub fn companion_voice_readiness(
    settings: VoiceSettings,
    capabilities: VoiceCapabilities,
    language: String,
    call_active: bool,
) -> Option<VoiceBlock> {
    readiness(&settings, &capabilities, &language, call_active).err()
}

#[tauri::command]
pub fn companion_choose_voice(
    settings: VoiceSettings,
    capabilities: VoiceCapabilities,
    language: String,
) -> Option<VoiceChoice> {
    choose_voice(&settings, &capabilities, &language)
}

#[tauri::command]
pub fn companion_may_read_aloud(
    settings: VoiceSettings,
    capabilities: VoiceCapabilities,
    language: String,
    origin: SpeechOrigin,
) -> bool {
    may_read_aloud(&settings, &capabilities, &language, origin)
}

#[tauri::command]
pub fn companion_voice_step(
    state: VoiceState,
    event: String,
    mode: InputMode,
    may_start: bool,
) -> Result<Option<Transition>, String> {
    let event = VoiceEvent::from_wire(&event)
        .ok_or_else(|| format!("Unknown voice event: {event}"))?;
    Ok(voice_step(state, event, mode, may_start))
}

#[tauri::command]
pub fn companion_speakable(text: String) -> Speakable {
    speakable(&text)
}

/// Envoie la transcription dans l'historique normal et utilise le prompt vocal quand demandé.
#[tauri::command]
pub async fn companion_reply(
    rt: CompanionState<'_>,
    companion_id: String,
    transcript: String,
    voice: bool,
) -> Result<String, String> {
    let conversation_id = rt
        .voice_conversations
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .get(&companion_id)
        .cloned();
    let outcome = rt
        .engine
        .send(SendRequest {
            request_id: new_id(),
            companion_id: companion_id.clone(),
            conversation_id,
            input: Input::New(transcript),
            age: current_age_status(),
            voice,
        })
        .await
        .map_err(|error| {
            if matches!(&error, ai_companion_runtime::SendError::Gone) {
                rt.voice_conversations
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner())
                    .remove(&companion_id);
            }
            error.code()
        })?;
    match outcome.status {
        OutcomeStatus::Answered => {
            rt.voice_conversations
                .lock()
                .unwrap_or_else(|error| error.into_inner())
                .insert(companion_id, outcome.conversation.id.clone());
            outcome
                .conversation
                .messages
                .iter()
                .rev()
                .find(|message| message.role == Role::Companion)
                .map(|message| message.text.clone())
                .ok_or_else(|| "invalid_response".to_owned())
        }
        OutcomeStatus::Cancelled => Err("cancelled".into()),
        OutcomeStatus::Failed { kind, .. } => Err(format!("provider:{}", kind.wire())),
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Suppression

/// Ce que la suppression d'un compagnon emportera (à montrer avant de confirmer).
#[tauri::command]
pub async fn preview_companion_deletion(
    rt: CompanionState<'_>,
    companion_id: String,
) -> Result<DeletionPreview, String> {
    rt.repo.preview_deletion(&companion_id).map_err(err)
}

/// Même saisie, comparée sans tenir compte des majuscules ni des espaces en trop.
fn same_text(typed: &str, expected: &str) -> bool {
    clean_text(typed).to_lowercase() == clean_text(expected).to_lowercase()
}

/// Supprime un compagnon avec tout ce qui lui est associé : conversations, souvenirs, et, si plus personne ne
/// l'utilise, son profil fournisseur et sa clé. L'utilisateur doit saisir le nom du compagnon (`SUPPRIMER` pour un
/// compagnon sans nom) : la vérification est refaite ici, pas seulement dans l'interface.
#[tauri::command]
pub async fn delete_companion(
    rt: CompanionState<'_>,
    companion_id: String,
    confirm_name: String,
) -> Result<DeletionReport, String> {
    match rt.repo.preview_deletion(&companion_id) {
        Ok(preview) => {
            let expected = preview.name.unwrap_or_else(|| WIPE_CONFIRMATION.to_owned());
            if !same_text(&confirm_name, &expected) {
                return Err("confirmation_mismatch".into());
            }
        }
        // Déjà supprimé, ou suppression en cours : la commande reste idempotente.
        Err(StoreError::NotFound) => {}
        Err(other) => return Err(err(other)),
    }
    rt.engine.cancel_companion(&companion_id).await;
    let report = rt.repo
        .delete_companion(&companion_id, &*rt.secrets)
        .map_err(err)?;
    rt.voice_conversations
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .remove(&companion_id);
    Ok(report)
}

/// Efface TOUTES les données Companion (compagnons, conversations, profils fournisseur, clés). Exige la saisie de `SUPPRIMER`.
#[tauri::command]
pub async fn delete_all_companion_data(
    rt: CompanionState<'_>,
    confirm: String,
) -> Result<DeletionReport, String> {
    if !same_text(&confirm, WIPE_CONFIRMATION) {
        return Err("confirmation_mismatch".into());
    }
    rt.engine.cancel_everything().await;
    let report = rt.repo.delete_all(&*rt.secrets).map_err(err)?;
    rt.voice_conversations
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .clear();
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ai_companion_core::conversation::FailureKind;
    use ai_companion_runtime::SendOutcome;

    #[test]
    fn age_is_unknown_until_a_verification_exists() {
        assert_eq!(current_age_status(), AgeStatus::Unknown);
    }

    #[test]
    fn the_overview_exposes_what_an_unknown_age_allows() {
        let age = current_age_status();
        assert_eq!(
            Relationship::allowed_for(age),
            [
                Relationship::Friend,
                Relationship::Confidant,
                Relationship::Neutral
            ]
        );
        assert_eq!(AffectionLevel::cap_for(age), AffectionLevel::Medium);
    }

    #[test]
    fn confirmation_ignores_case_and_extra_spaces_but_not_the_name() {
        assert!(same_text("  luna   ", "Luna"));
        assert!(same_text("supprimer", WIPE_CONFIRMATION));
        assert!(same_text("ÉLÉA", "Éléa"));
        assert!(!same_text("Lun", "Luna"));
        assert!(!same_text("", "Luna"));
    }

    #[test]
    fn a_provider_failure_is_a_result_not_an_error() {
        let conversation = Conversation::new("c", "k", 1);
        let result = SendResult::from(SendOutcome {
            conversation,
            status: OutcomeStatus::Failed {
                kind: FailureKind::RateLimited,
                detail: Some("trop vite".into()),
                retry_after: Some(7),
            },
        });
        assert_eq!(result.status, "failed");
        assert_eq!(result.failure.as_deref(), Some("rate_limited"));
        assert_eq!(result.retry_after, Some(7));
    }

    #[test]
    fn the_provider_view_never_serialises_a_key() {
        let view = ProviderView {
            profile: ProviderProfile {
                id: "p".into(),
                label: "L".into(),
                kind: ai_companion_store::ProviderKind::OpenaiCompatible,
                base_url: "https://api.example.com/v1".into(),
                model: "m".into(),
                consent: None,
            },
            has_key: true,
            consent_valid: false,
        };
        let json = serde_json::to_value(&view).unwrap();
        assert_eq!(json["has_key"], true);
        assert_eq!(json["kind"], "openai_compatible");
        assert!(json.get("api_key").is_none() && json.get("key").is_none());
    }

    #[test]
    fn the_runtime_starts_on_an_empty_directory_and_lists_nothing() {
        let tmp = ai_companion_store::testing::TempDir::new("glue");
        let runtime = CompanionRuntime::new(tmp.path().to_path_buf());
        assert!(runtime.repo.list_companions().unwrap().is_empty());
        assert!(runtime.notices().is_empty());
        let id = runtime.repo.create_companion(None).unwrap();
        assert_eq!(
            runtime.repo.active_companion().unwrap().as_deref(),
            Some(id.as_str())
        );
        assert!(
            tmp.root().join(format!("{id}.json")).exists(),
            "les fichiers vivent dans <données>/companions/"
        );
    }
}

#[cfg(test)]
mod ipc_tests;
