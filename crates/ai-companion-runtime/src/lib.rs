//! Exécution d'AI Companion : tout ce qui parle à un fournisseur d'IA, sans Tauri.
//!
//! * [`openai`] — client d'un fournisseur « compatible OpenAI » (OpenAI, Ollama via `/v1`…), le seul code réseau de
//!   Companion : HTTPS (HTTP en boucle locale seulement), aucune redirection suivie, délais, réponse bornée.
//! * [`inflight`] — registre des requêtes en cours : annulation **réelle** (la requête HTTP est abandonnée, sa
//!   connexion se ferme), même quand le fournisseur ne répond pas.
//! * [`reply`] — orchestration d'un envoi : contrôles, historique, mémoire autorisée, requête, réponse.
//!
//! La clé d'API ne passe que par [`Secret`] (jamais affichée, jamais dans une erreur) ; le texte renvoyé par le
//! fournisseur est une donnée non fiable (nettoyé, tronqué, affiché comme texte brut).

pub mod config;
pub mod error;
pub mod inflight;
pub mod openai;
pub mod provider;
pub mod reply;
pub mod secret;

pub use config::{
    ProviderConfig, DEFAULT_CONNECT_TIMEOUT, DEFAULT_REQUEST_TIMEOUT, MAX_RESPONSE_BYTES,
};
pub use error::ProviderError;
pub use inflight::{CancelOutcome, Inflight};
pub use openai::{OpenAiCompatible, OpenAiFactory};
pub use provider::{ChatProvider, ProviderFactory};
pub use reply::{OutcomeStatus, ReplyEngine, SendError, SendOutcome, SendRequest};
pub use secret::Secret;
