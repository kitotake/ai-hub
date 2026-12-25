//! Aides de test partagées avec les autres crates AI Companion (dossier temporaire nettoyé à la fin).

use std::path::{Path, PathBuf};

pub struct TempDir(PathBuf);

impl TempDir {
    pub fn new(tag: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "companion-{tag}-{}-{}",
            std::process::id(),
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&path).expect("dossier temporaire");
        TempDir(path)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    /// Racine du stockage Companion à l'intérieur du dossier temporaire.
    pub fn root(&self) -> PathBuf {
        self.0.join("companions")
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
