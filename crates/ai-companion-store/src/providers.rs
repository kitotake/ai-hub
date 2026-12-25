//! Profils fournisseur : réglages partagés par plusieurs compagnons, consentement, liaison. La clé d'API reste
//! dans le [`SecretStore`] ; ce fichier ne la voit jamais.

use crate::{
    error::StoreError,
    layout::{new_id, parse_id},
    meta::{Consent, ProviderKind, ProviderProfile},
    provider::{
        validate_base_url, validate_label, validate_model, ConfigError, ProviderInput,
        MAX_PROVIDERS,
    },
    repository::Repository,
    secrets::{secret_name, SecretStore},
};

fn config(error: ConfigError) -> StoreError {
    StoreError::Invalid(error.code().to_owned())
}

/// Vrai si l'utilisateur a consenti à l'envoi vers l'hôte **actuel** du profil.
pub fn consent_is_valid(profile: &ProviderProfile) -> bool {
    match (
        validate_base_url(&profile.base_url),
        profile.consent.as_ref(),
    ) {
        (Ok(base), Some(consent)) => base.host == consent.host,
        _ => false,
    }
}

impl Repository {
    pub fn list_providers(&self) -> Result<Vec<ProviderProfile>, StoreError> {
        let _guard = self.guard();
        Ok(self.read_meta()?.providers)
    }

    pub fn get_provider(&self, id: &str) -> Result<ProviderProfile, StoreError> {
        let id = parse_id(id)?;
        let _guard = self.guard();
        self.read_meta()?
            .provider(&id)
            .cloned()
            .ok_or(StoreError::NotFound)
    }

    /// Crée (sans `id`) ou modifie un profil. Changer d'hôte retire le consentement. Le premier profil créé est
    /// appliqué aux compagnons qui n'en avaient pas.
    pub fn save_provider(&self, input: ProviderInput) -> Result<ProviderProfile, StoreError> {
        let label = validate_label(&input.label).map_err(config)?;
        let model = validate_model(&input.model).map_err(config)?;
        let base = validate_base_url(&input.base_url).map_err(config)?;
        let _guard = self.guard();
        let mut meta = self.read_meta()?;
        let saved = match input.id {
            Some(id) => {
                let id = parse_id(&id)?;
                let profile = meta
                    .providers
                    .iter_mut()
                    .find(|p| p.id == id)
                    .ok_or(StoreError::NotFound)?;
                profile.label = label;
                profile.model = model;
                profile.base_url = base.url;
                if profile
                    .consent
                    .as_ref()
                    .is_some_and(|c| c.host != base.host)
                {
                    profile.consent = None;
                }
                profile.clone()
            }
            None => {
                if meta.providers.len() >= MAX_PROVIDERS {
                    return Err(StoreError::Limit("providers"));
                }
                let profile = ProviderProfile {
                    id: new_id(),
                    label,
                    kind: ProviderKind::OpenaiCompatible,
                    base_url: base.url,
                    model,
                    consent: None,
                };
                meta.providers.push(profile.clone());
                if meta.providers.len() == 1 {
                    for companion in self.existing_ids(&meta)? {
                        meta.bindings
                            .entry(companion)
                            .or_insert_with(|| profile.id.clone());
                    }
                }
                profile
            }
        };
        self.write_meta(&meta)?;
        Ok(saved)
    }

    /// Lie un compagnon à un profil (ou le délie avec `None`).
    pub fn bind_provider(
        &self,
        companion_id: &str,
        provider_id: Option<&str>,
    ) -> Result<(), StoreError> {
        let companion_id = parse_id(companion_id)?;
        let _guard = self.guard();
        let mut meta = self.read_meta()?;
        self.require_companion(&meta, &companion_id)?;
        match provider_id {
            Some(provider_id) => {
                let provider_id = parse_id(provider_id)?;
                if meta.provider(&provider_id).is_none() {
                    return Err(StoreError::NotFound);
                }
                meta.bindings.insert(companion_id, provider_id);
            }
            None => {
                meta.bindings.remove(&companion_id);
            }
        }
        self.write_meta(&meta)
    }

    pub fn provider_for(&self, companion_id: &str) -> Result<Option<ProviderProfile>, StoreError> {
        let companion_id = parse_id(companion_id)?;
        let _guard = self.guard();
        let meta = self.read_meta()?;
        self.require_companion(&meta, &companion_id)?;
        Ok(meta
            .bindings
            .get(&companion_id)
            .and_then(|id| meta.provider(id))
            .cloned())
    }

    /// Enregistre le consentement de l'utilisateur à envoyer ses messages à l'hôte actuel du profil.
    pub fn grant_consent(
        &self,
        provider_id: &str,
        now: u64,
    ) -> Result<ProviderProfile, StoreError> {
        let provider_id = parse_id(provider_id)?;
        let _guard = self.guard();
        let mut meta = self.read_meta()?;
        let profile = meta
            .providers
            .iter_mut()
            .find(|p| p.id == provider_id)
            .ok_or(StoreError::NotFound)?;
        let base = validate_base_url(&profile.base_url).map_err(config)?;
        profile.consent = Some(Consent {
            host: base.host,
            at: now,
        });
        let saved = profile.clone();
        self.write_meta(&meta)?;
        Ok(saved)
    }

    pub fn revoke_consent(&self, provider_id: &str) -> Result<ProviderProfile, StoreError> {
        let provider_id = parse_id(provider_id)?;
        let _guard = self.guard();
        let mut meta = self.read_meta()?;
        let profile = meta
            .providers
            .iter_mut()
            .find(|p| p.id == provider_id)
            .ok_or(StoreError::NotFound)?;
        profile.consent = None;
        let saved = profile.clone();
        self.write_meta(&meta)?;
        Ok(saved)
    }

    /// Supprime un profil, délie ses compagnons et efface sa clé. Renvoie des avertissements (codes) si le coffre a
    /// refusé : la suppression de la clé est alors retentée à chaque reprise.
    pub fn delete_provider(
        &self,
        provider_id: &str,
        secrets: &dyn SecretStore,
    ) -> Result<Vec<String>, StoreError> {
        let provider_id = parse_id(provider_id)?;
        let _guard = self.guard();
        let mut meta = self.read_meta()?;
        let position = meta
            .providers
            .iter()
            .position(|p| p.id == provider_id)
            .ok_or(StoreError::NotFound)?;
        meta.providers.remove(position);
        meta.bindings.retain(|_, bound| bound != &provider_id);
        let name = secret_name(&provider_id);
        if !meta.pending_secret_deletions.contains(&name) {
            meta.pending_secret_deletions.push(name);
        }
        self.write_meta(&meta)?;
        let mut report = crate::deletion::DeletionReport::default();
        self.process_secrets(&mut meta, secrets, &mut report)?;
        Ok(report.warnings)
    }
}
