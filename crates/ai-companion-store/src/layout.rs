//! Chemins de stockage. Tout identifiant est validé avant de servir dans un chemin.

use crate::error::StoreError;
use ai_hub_logic::canonical_uuid;
use std::path::{Path, PathBuf};

/// Nombre maximal de compagnons.
pub const MAX_COMPANIONS: usize = 10;
/// Nombre maximal de conversations par compagnon.
pub const MAX_CONVERSATIONS: usize = 100;

/// Identifiant neuf (UUID v4, forme canonique).
pub fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

/// Accepte uniquement la forme canonique (minuscules, avec tirets) : une seule chaîne par identifiant.
pub fn parse_id(raw: &str) -> Result<String, StoreError> {
    canonical_uuid(raw).ok_or(StoreError::InvalidId)
}

#[derive(Debug, Clone)]
pub struct Layout {
    root: PathBuf,
}

impl Layout {
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn meta_path(&self) -> PathBuf {
        self.root.join("meta.json")
    }

    pub fn profile_path(&self, id: &str) -> Result<PathBuf, StoreError> {
        Ok(self.root.join(format!("{}.json", parse_id(id)?)))
    }

    pub fn conversations_root(&self) -> PathBuf {
        self.root.join("conversations")
    }

    pub fn conversation_dir(&self, companion_id: &str) -> Result<PathBuf, StoreError> {
        Ok(self.conversations_root().join(parse_id(companion_id)?))
    }

    pub fn conversation_path(
        &self,
        companion_id: &str,
        conversation_id: &str,
    ) -> Result<PathBuf, StoreError> {
        Ok(self
            .conversation_dir(companion_id)?
            .join(format!("{}.json", parse_id(conversation_id)?)))
    }

    pub fn trash_root(&self) -> PathBuf {
        self.root.join("trash")
    }

    pub fn trash_dir(&self, companion_id: &str, nonce: &str) -> Result<PathBuf, StoreError> {
        if nonce.is_empty() || !nonce.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(StoreError::Invalid("nonce".into()));
        }
        Ok(self
            .trash_root()
            .join(format!("{}-{nonce}", parse_id(companion_id)?)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_canonical_uuids_reach_a_path() {
        let layout = Layout::new(PathBuf::from("/data/companions"));
        for bad in [
            "../../state.json",
            "",
            "A0000000-0000-4000-8000-000000000001",
            "{00000000-0000-4000-8000-000000000001}",
            "0000000000004000800000000000000a",
            "a/b",
        ] {
            assert_eq!(
                layout.profile_path(bad),
                Err(StoreError::InvalidId),
                "{bad}"
            );
            assert!(layout.conversation_dir(bad).is_err(), "{bad}");
        }
        let id = new_id();
        assert!(layout
            .profile_path(&id)
            .unwrap()
            .ends_with(format!("{id}.json")));
        assert!(layout.trash_dir(&id, "zz").is_err());
        assert!(layout.trash_dir(&id, "ab12").is_ok());
    }
}
