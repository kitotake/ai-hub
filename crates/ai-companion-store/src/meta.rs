//! Index `meta.json` : compagnon actif, ordre, profils fournisseur et leurs liaisons, suppressions en attente.
//! Il ne contient ni souvenir, ni message, ni secret.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProviderKind {
    /// API « compatible OpenAI » : OpenAI, Ollama (`/v1`), et beaucoup d'autres.
    OpenaiCompatible,
}

/// Consentement de l'utilisateur à envoyer ses messages à cet hôte. Changer d'hôte l'invalide.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Consent {
    pub host: String,
    /// Secondes Unix.
    pub at: u64,
}

/// Profil fournisseur, partagé par plusieurs compagnons. La clé d'API n'est **pas** ici : voir [`crate::secrets`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProviderProfile {
    pub id: String,
    pub label: String,
    pub kind: ProviderKind,
    pub base_url: String,
    pub model: String,
    #[serde(default)]
    pub consent: Option<Consent>,
}

/// Suppression engagée mais pas terminée : reprise au prochain démarrage.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PendingDeletion {
    pub id: String,
    pub nonce: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Meta {
    #[serde(default = "one")]
    pub version: u32,
    #[serde(default)]
    pub active: Option<String>,
    #[serde(default)]
    pub order: Vec<String>,
    #[serde(default)]
    pub providers: Vec<ProviderProfile>,
    /// compagnon → profil fournisseur
    #[serde(default)]
    pub bindings: BTreeMap<String, String>,
    #[serde(default)]
    pub pending_deletions: Vec<PendingDeletion>,
    /// Noms de secrets à supprimer (échec précédent) : retentés à chaque reprise.
    #[serde(default)]
    pub pending_secret_deletions: Vec<String>,
}

fn one() -> u32 {
    1
}

impl Default for Meta {
    fn default() -> Self {
        Meta {
            version: 1,
            active: None,
            order: Vec::new(),
            providers: Vec::new(),
            bindings: BTreeMap::new(),
            pending_deletions: Vec::new(),
            pending_secret_deletions: Vec::new(),
        }
    }
}

impl Meta {
    pub fn provider(&self, id: &str) -> Option<&ProviderProfile> {
        self.providers.iter().find(|p| p.id == id)
    }

    /// Nombre de compagnons liés à ce profil fournisseur.
    pub fn references(&self, provider_id: &str) -> usize {
        self.bindings
            .values()
            .filter(|p| p.as_str() == provider_id)
            .count()
    }
}
