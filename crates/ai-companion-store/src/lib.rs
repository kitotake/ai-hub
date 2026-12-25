//! Stockage natif d'AI Companion : tout ce qui touche au disque, rien qui touche à Tauri ou au réseau.
//!
//! Disposition (racine = `<données de l'application>/companions`) :
//!
//! ```text
//! <id>.json                         profil + souvenirs d'un compagnon (format historique, inchangé)
//! meta.json                         index : compagnon actif, ordre, profils fournisseur, liaisons, suppressions en attente
//! conversations/<id>/<conv>.json    historique, séparé du profil et des souvenirs
//! trash/<id>-<nonce>/               données en cours de suppression (jamais lues)
//! ```
//!
//! * Écritures atomiques et sérialisées ([`ai_hub_logic::StateWriter`]), **sans** copie `.bak` : une suppression ne
//!   laisse aucune copie récupérable par l'application.
//! * Un compagnon supprimé ne peut pas être « ressuscité » par une écriture tardive : chaque écriture vérifie que le
//!   compagnon existe et n'est pas en cours de suppression.
//! * La suppression est idempotente et reprend après une interruption ([`Repository::recover_pending`]).
//! * Les secrets (clés d'API) ne sont jamais écrits ici : ils vivent dans un [`SecretStore`] (le Gestionnaire
//!   d'identification de Windows en production).

mod deletion;
mod history;
mod providers;
mod repository;

pub mod error;
pub mod layout;
pub mod meta;
pub mod provider;
pub mod secrets;
#[doc(hidden)]
pub mod testing;

pub use deletion::{scan_for_id, DeletionPreview, DeletionReport, FailPoint, ProviderImpact};
pub use error::StoreError;
pub use history::{ConversationSummary, ReplySnapshot};
pub use layout::{new_id, MAX_COMPANIONS, MAX_CONVERSATIONS};
pub use meta::{Consent, Meta, PendingDeletion, ProviderKind, ProviderProfile};
pub use provider::{validate_base_url, BaseUrl, ConfigError, ProviderInput, MAX_PROVIDERS};
pub use providers::consent_is_valid;
pub use repository::{CompanionData, CompanionSummary, Repository};
pub use secrets::{secret_name, InMemorySecretStore, SecretError, SecretStore, SECRET_SERVICE};
