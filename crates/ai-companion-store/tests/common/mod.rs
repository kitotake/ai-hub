#![allow(dead_code)]

use ai_companion_core::{
    memory::{MemoryKind, MemoryStore},
    profile::{
        AffectionLevel, CompanionProfile, ConversationPrefs, Relationship, ReplyLength,
        SpeakingStyle, Trait,
    },
};
use ai_companion_store::{new_id, testing::TempDir, ProviderInput, Repository};
use std::fs;
use std::path::Path;

pub fn repo(tmp: &TempDir) -> Repository {
    Repository::new(tmp.root())
}

pub fn profile(name: &str) -> CompanionProfile {
    CompanionProfile {
        name: name.into(),
        backstory: None,
        relationship: Relationship::Friend,
        traits: vec![Trait::Calm],
        affection: AffectionLevel::Low,
        style: SpeakingStyle::Warm,
        nicknames: vec![],
        interests: vec![],
        conversation: ConversationPrefs {
            reply_length: ReplyLength::Medium,
            use_emoji: false,
        },
    }
}

pub fn provider_input(label: &str, url: &str) -> ProviderInput {
    ProviderInput {
        id: None,
        label: label.into(),
        base_url: url.into(),
        model: "llama3.2".into(),
    }
}

/// Active la mémoire du compagnon et y ajoute un souvenir.
pub fn remember(repo: &Repository, companion_id: &str, text: &str) {
    repo.update_companion(companion_id, |data| {
        let mut store = MemoryStore::from_state(data.memory.clone()).expect("mémoire valide");
        store.set_enabled(true);
        store
            .remember(&new_id(), MemoryKind::Preference, text, 1)
            .expect("souvenir");
        data.memory = store.to_state();
        Ok(())
    })
    .expect("mise à jour");
}

/// Octets de tous les fichiers sous `dir`, par chemin relatif (pour comparer avant/après).
pub fn snapshot_files(dir: &Path) -> Vec<(String, Vec<u8>)> {
    fn walk(base: &Path, dir: &Path, out: &mut Vec<(String, Vec<u8>)>) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(base, &path, out);
            } else {
                let rel = path
                    .strip_prefix(base)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/");
                out.push((rel, fs::read(&path).unwrap()));
            }
        }
    }
    let mut out = Vec::new();
    walk(dir, dir, &mut out);
    out.sort();
    out
}

pub fn file_names(dir: &Path) -> Vec<String> {
    snapshot_files(dir)
        .into_iter()
        .map(|(name, _)| name)
        .collect()
}
