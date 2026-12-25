//! Coffre des clés d'API : le Gestionnaire d'identification de Windows (Credential Manager).
//!
//! Une clé n'est jamais écrite dans un fichier de l'application, jamais journalisée, jamais renvoyée à l'interface.
//! Hors Windows (développement), aucun coffre : les clés ne peuvent pas être enregistrées, et l'interface le dit.
//! Chaque entrée porte le service `ai-hub.companion` et le nom `provider-<identifiant du profil>`.

use ai_companion_store::SecretStore;
use std::sync::Arc;

#[cfg(windows)]
mod windows_store {
    use ai_companion_store::{SecretError, SecretStore, SECRET_SERVICE};

    pub struct WindowsCredentialStore;

    /// Pas de message du coffre (il pourrait citer le nom du secret) : seulement le genre d'erreur.
    fn backend(error: &keyring::Error) -> SecretError {
        let kind = match error {
            keyring::Error::NoStorageAccess(_) => "no_storage_access",
            keyring::Error::PlatformFailure(_) => "platform_failure",
            keyring::Error::TooLong(..) => "too_long",
            keyring::Error::BadEncoding(_) => "bad_encoding",
            _ => "other",
        };
        SecretError::Backend(kind.to_owned())
    }

    fn entry(name: &str) -> Result<keyring::Entry, SecretError> {
        keyring::Entry::new(SECRET_SERVICE, name).map_err(|e| backend(&e))
    }

    impl SecretStore for WindowsCredentialStore {
        fn set(&self, name: &str, value: &str) -> Result<(), SecretError> {
            entry(name)?.set_password(value).map_err(|e| backend(&e))
        }

        fn get(&self, name: &str) -> Result<Option<String>, SecretError> {
            match entry(name)?.get_password() {
                Ok(value) => Ok(Some(value)),
                Err(keyring::Error::NoEntry) => Ok(None),
                Err(error) => Err(backend(&error)),
            }
        }

        fn delete(&self, name: &str) -> Result<(), SecretError> {
            match entry(name)?.delete_credential() {
                Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
                Err(error) => Err(backend(&error)),
            }
        }
    }
}

#[cfg(not(windows))]
mod fallback_store {
    use ai_companion_store::{SecretError, SecretStore};

    /// Aucun coffre hors Windows : rien n'est enregistré, rien n'est lu.
    pub struct UnsupportedStore;

    impl SecretStore for UnsupportedStore {
        fn set(&self, _name: &str, _value: &str) -> Result<(), SecretError> {
            Err(SecretError::Unsupported)
        }

        fn get(&self, _name: &str) -> Result<Option<String>, SecretError> {
            Ok(None)
        }

        fn delete(&self, _name: &str) -> Result<(), SecretError> {
            Ok(())
        }
    }
}

/// Le coffre du système, ou un coffre qui refuse d'enregistrer là où il n'y en a pas.
pub fn platform_store() -> Arc<dyn SecretStore> {
    #[cfg(windows)]
    {
        Arc::new(windows_store::WindowsCredentialStore)
    }
    #[cfg(not(windows))]
    {
        Arc::new(fallback_store::UnsupportedStore)
    }
}

/// Vrai si les clés d'API peuvent être enregistrées sur ce système.
pub const fn available() -> bool {
    cfg!(windows)
}
