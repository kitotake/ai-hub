//! Erreurs du stockage. Les messages ne contiennent ni chemin ni contenu : ils se retrouvent tels quels dans
//! l'interface et peuvent être journalisés. `code()` sert à l'interface pour choisir son texte.

use ai_companion_core::conversation::ConversationError;
use std::{fmt, io};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StoreError {
    /// Identifiant qui n'est pas un UUID canonique (protège contre les chemins piégés).
    InvalidId,
    /// Compagnon ou conversation inexistant, ou en cours de suppression.
    NotFound,
    /// Données ou saisie invalides (la raison est un code, jamais un contenu).
    Invalid(String),
    /// Limite atteinte (nombre de compagnons, de conversations…).
    Limit(&'static str),
    /// Erreur d'entrée/sortie (seulement le genre d'erreur, pas le chemin).
    Io(String),
    /// Interruption simulée (tests de reprise).
    Injected,
}

impl StoreError {
    pub fn code(&self) -> &'static str {
        match self {
            StoreError::InvalidId => "invalid_id",
            StoreError::NotFound => "not_found",
            StoreError::Invalid(_) => "invalid",
            StoreError::Limit(_) => "limit",
            StoreError::Io(_) => "io",
            StoreError::Injected => "injected",
        }
    }
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StoreError::InvalidId | StoreError::NotFound | StoreError::Injected => {
                f.write_str(self.code())
            }
            StoreError::Invalid(detail) | StoreError::Io(detail) => {
                write!(f, "{}: {detail}", self.code())
            }
            StoreError::Limit(what) => write!(f, "limit: {what}"),
        }
    }
}

impl std::error::Error for StoreError {}

impl From<io::Error> for StoreError {
    fn from(error: io::Error) -> Self {
        StoreError::Io(error.kind().to_string())
    }
}

impl From<ConversationError> for StoreError {
    fn from(error: ConversationError) -> Self {
        StoreError::Invalid(error.wire().to_owned())
    }
}
