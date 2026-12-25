use crate::{error::ProviderError, secret::Secret};
use ai_companion_core::wire_openai::ChatRequest;
use ai_companion_store::ProviderProfile;
use std::future::Future;

/// Un fournisseur d'IA : reçoit une requête déjà construite (et validée) par le noyau, renvoie le texte brut de la
/// réponse. Le futur est abandonnable à tout moment : l'abandonner ferme la connexion.
pub trait ChatProvider: Send + Sync + 'static {
    fn complete(
        &self,
        request: ChatRequest,
    ) -> impl Future<Output = Result<String, ProviderError>> + Send;
}

/// Fabrique le fournisseur d'un profil. Les tests injectent un faux fournisseur ici.
pub trait ProviderFactory: Send + Sync + 'static {
    type Provider: ChatProvider;

    fn build(
        &self,
        profile: &ProviderProfile,
        api_key: Option<Secret>,
    ) -> Result<Self::Provider, ProviderError>;
}
