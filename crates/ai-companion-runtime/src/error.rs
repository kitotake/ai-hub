use ai_companion_core::conversation::FailureKind;
use std::fmt;

/// Échec d'un appel au fournisseur : une raison, un détail lisible déjà nettoyé et sans secret, et l'attente
/// demandée par le fournisseur (`Retry-After`) si elle existe.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderError {
    pub kind: FailureKind,
    pub detail: Option<String>,
    pub retry_after: Option<u64>,
}

impl ProviderError {
    pub fn new(kind: FailureKind) -> Self {
        Self {
            kind,
            detail: None,
            retry_after: None,
        }
    }

    pub fn with_detail(kind: FailureKind, detail: Option<String>) -> Self {
        Self {
            kind,
            detail,
            retry_after: None,
        }
    }
}

impl fmt::Display for ProviderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.detail {
            Some(detail) => write!(f, "{}: {detail}", self.kind.wire()),
            None => f.write_str(self.kind.wire()),
        }
    }
}

impl std::error::Error for ProviderError {}
