//! Historique des conversations, séparé du profil et des souvenirs : `conversations/<compagnon>/<conversation>.json`.
//! Chaque écriture exige que le compagnon existe et que la conversation existe déjà : une écriture tardive (réponse
//! arrivée après une suppression) échoue au lieu de recréer quoi que ce soit.

use crate::{
    error::StoreError,
    layout::{new_id, parse_id, MAX_CONVERSATIONS},
    meta::ProviderProfile,
    repository::{read_data_at, CompanionData, Repository},
};
use ai_companion_core::conversation::Conversation;
use ai_hub_logic::canonical_uuid;
use serde::Serialize;
use std::{fs, io, path::Path};

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ConversationSummary {
    pub id: String,
    pub title: Option<String>,
    pub updated_at: u64,
    pub message_count: usize,
}

/// Tout ce qu'il faut pour préparer un envoi, lu d'un seul tenant (profil, souvenirs, conversation, fournisseur).
#[derive(Clone, Debug)]
pub struct ReplySnapshot {
    pub data: CompanionData,
    pub conversation: Conversation,
    pub provider: Option<ProviderProfile>,
}

/// Lit une conversation et vérifie qu'elle appartient bien au compagnon et porte bien l'identifiant de son fichier.
pub(crate) fn read_conversation_at(
    path: &Path,
    companion_id: &str,
    conversation_id: &str,
) -> Result<Conversation, StoreError> {
    let bytes = fs::read(path).map_err(|e| {
        if e.kind() == io::ErrorKind::NotFound {
            StoreError::NotFound
        } else {
            e.into()
        }
    })?;
    let conversation: Conversation =
        serde_json::from_slice(&bytes).map_err(|_| StoreError::Invalid("conversation".into()))?;
    if conversation.id != conversation_id || conversation.companion_id != companion_id {
        return Err(StoreError::Invalid("conversation_identity".into()));
    }
    Ok(conversation)
}

pub(crate) fn conversation_ids_in(dir: &Path) -> Result<Vec<String>, StoreError> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e.into()),
    };
    let mut ids: Vec<String> = entries
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name();
            name.to_str()
                .and_then(|n| n.strip_suffix(".json"))
                .and_then(canonical_uuid)
        })
        .collect();
    ids.sort();
    Ok(ids)
}

impl Repository {
    pub fn create_conversation(
        &self,
        companion_id: &str,
        now: u64,
    ) -> Result<Conversation, StoreError> {
        let companion_id = parse_id(companion_id)?;
        let _guard = self.guard();
        let meta = self.read_meta()?;
        self.require_companion(&meta, &companion_id)?;
        let dir = self.layout.conversation_dir(&companion_id)?;
        if conversation_ids_in(&dir)?.len() >= MAX_CONVERSATIONS {
            return Err(StoreError::Limit("conversations"));
        }
        fs::create_dir_all(&dir)?;
        let conversation = Conversation::new(&new_id(), &companion_id, now);
        self.write_json(
            &self
                .layout
                .conversation_path(&companion_id, &conversation.id)?,
            &conversation,
        )?;
        Ok(conversation)
    }

    /// Conversations du compagnon, la plus récente d'abord. Un fichier illisible est ignoré (jamais écrasé).
    pub fn list_conversations(
        &self,
        companion_id: &str,
    ) -> Result<Vec<ConversationSummary>, StoreError> {
        let companion_id = parse_id(companion_id)?;
        let _guard = self.guard();
        let meta = self.read_meta()?;
        self.require_companion(&meta, &companion_id)?;
        let dir = self.layout.conversation_dir(&companion_id)?;
        let mut out = Vec::new();
        for id in conversation_ids_in(&dir)? {
            if let Ok(c) = read_conversation_at(
                &self.layout.conversation_path(&companion_id, &id)?,
                &companion_id,
                &id,
            ) {
                out.push(ConversationSummary {
                    id,
                    title: c.title,
                    updated_at: c.updated_at,
                    message_count: c.messages.len(),
                });
            }
        }
        out.sort_by(|a, b| {
            b.updated_at
                .cmp(&a.updated_at)
                .then_with(|| a.id.cmp(&b.id))
        });
        Ok(out)
    }

    pub fn get_conversation(
        &self,
        companion_id: &str,
        conversation_id: &str,
    ) -> Result<Conversation, StoreError> {
        let companion_id = parse_id(companion_id)?;
        let conversation_id = parse_id(conversation_id)?;
        let _guard = self.guard();
        let meta = self.read_meta()?;
        self.require_companion(&meta, &companion_id)?;
        read_conversation_at(
            &self
                .layout
                .conversation_path(&companion_id, &conversation_id)?,
            &companion_id,
            &conversation_id,
        )
    }

    /// Lecture-modification-écriture d'une conversation existante, sous verrou.
    pub fn modify_conversation<T>(
        &self,
        companion_id: &str,
        conversation_id: &str,
        f: impl FnOnce(&mut Conversation) -> Result<T, StoreError>,
    ) -> Result<T, StoreError> {
        let companion_id = parse_id(companion_id)?;
        let conversation_id = parse_id(conversation_id)?;
        let _guard = self.guard();
        let meta = self.read_meta()?;
        self.require_companion(&meta, &companion_id)?;
        let path = self
            .layout
            .conversation_path(&companion_id, &conversation_id)?;
        let mut conversation = read_conversation_at(&path, &companion_id, &conversation_id)?;
        let result = f(&mut conversation)?;
        self.write_json(&path, &conversation)?;
        Ok(result)
    }

    pub fn delete_conversation(
        &self,
        companion_id: &str,
        conversation_id: &str,
    ) -> Result<(), StoreError> {
        let companion_id = parse_id(companion_id)?;
        let conversation_id = parse_id(conversation_id)?;
        let _guard = self.guard();
        let meta = self.read_meta()?;
        self.require_companion(&meta, &companion_id)?;
        match fs::remove_file(
            self.layout
                .conversation_path(&companion_id, &conversation_id)?,
        ) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Err(StoreError::NotFound),
            Err(e) => Err(e.into()),
        }
    }

    /// Efface tout l'historique du compagnon (profil et souvenirs intacts). Renvoie le nombre de conversations effacées.
    pub fn clear_history(&self, companion_id: &str) -> Result<usize, StoreError> {
        let companion_id = parse_id(companion_id)?;
        let _guard = self.guard();
        let meta = self.read_meta()?;
        self.require_companion(&meta, &companion_id)?;
        let dir = self.layout.conversation_dir(&companion_id)?;
        let mut removed = 0;
        for id in conversation_ids_in(&dir)? {
            fs::remove_file(self.layout.conversation_path(&companion_id, &id)?)?;
            removed += 1;
        }
        Ok(removed)
    }

    /// Profil, souvenirs, conversation et fournisseur lus ensemble : l'envoi construit sa requête sur un état cohérent.
    pub fn snapshot(
        &self,
        companion_id: &str,
        conversation_id: &str,
    ) -> Result<ReplySnapshot, StoreError> {
        let companion_id = parse_id(companion_id)?;
        let conversation_id = parse_id(conversation_id)?;
        let _guard = self.guard();
        let meta = self.read_meta()?;
        self.require_companion(&meta, &companion_id)?;
        let data = read_data_at(&self.layout.profile_path(&companion_id)?)?;
        let conversation = read_conversation_at(
            &self
                .layout
                .conversation_path(&companion_id, &conversation_id)?,
            &companion_id,
            &conversation_id,
        )?;
        let provider = meta
            .bindings
            .get(&companion_id)
            .and_then(|id| meta.provider(id))
            .cloned();
        Ok(ReplySnapshot {
            data,
            conversation,
            provider,
        })
    }
}
