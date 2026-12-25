//! Secrets (clés d'API). Le trait est ici, l'implémentation Windows (Gestionnaire d'identification) dans l'application ;
//! [`InMemorySecretStore`] sert aux tests, de ce crate comme du crate d'exécution.

use std::{
    collections::HashMap,
    fmt,
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
};

/// Nom de service sous lequel les clés sont rangées dans le coffre du système.
pub const SECRET_SERVICE: &str = "ai-hub.companion";

/// Nom du secret d'un profil fournisseur.
pub fn secret_name(provider_id: &str) -> String {
    format!("provider-{provider_id}")
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SecretError {
    /// Pas de coffre sur ce système.
    Unsupported,
    /// Le coffre a refusé (message sans secret).
    Backend(String),
}

impl fmt::Display for SecretError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SecretError::Unsupported => f.write_str("secret_store_unsupported"),
            SecretError::Backend(detail) => write!(f, "secret_store: {detail}"),
        }
    }
}

impl std::error::Error for SecretError {}

pub trait SecretStore: Send + Sync {
    fn set(&self, name: &str, value: &str) -> Result<(), SecretError>;
    /// `None` si le secret n'existe pas.
    fn get(&self, name: &str) -> Result<Option<String>, SecretError>;
    /// Réussit aussi si le secret n'existe pas.
    fn delete(&self, name: &str) -> Result<(), SecretError>;
}

/// Coffre en mémoire (tests). `set_failing(true)` fait échouer toutes les opérations.
#[derive(Default)]
pub struct InMemorySecretStore {
    map: Mutex<HashMap<String, String>>,
    failing: AtomicBool,
}

impl InMemorySecretStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_failing(&self, failing: bool) {
        self.failing.store(failing, Ordering::SeqCst);
    }

    pub fn names(&self) -> Vec<String> {
        let mut names: Vec<String> = self
            .map
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .keys()
            .cloned()
            .collect();
        names.sort();
        names
    }

    fn check(&self) -> Result<(), SecretError> {
        if self.failing.load(Ordering::SeqCst) {
            Err(SecretError::Backend("simulated failure".into()))
        } else {
            Ok(())
        }
    }
}

impl fmt::Debug for InMemorySecretStore {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "InMemorySecretStore({} secrets)", self.names().len())
    }
}

impl SecretStore for InMemorySecretStore {
    fn set(&self, name: &str, value: &str) -> Result<(), SecretError> {
        self.check()?;
        self.map
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(name.to_owned(), value.to_owned());
        Ok(())
    }

    fn get(&self, name: &str) -> Result<Option<String>, SecretError> {
        self.check()?;
        Ok(self
            .map
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(name)
            .cloned())
    }

    fn delete(&self, name: &str) -> Result<(), SecretError> {
        self.check()?;
        self.map
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(name);
        Ok(())
    }
}
