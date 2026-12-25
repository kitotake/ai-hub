//! Suppression complète d'un compagnon (ou de toutes les données Companion), idempotente et reprenable.
//!
//! Protocole, sous le verrou du [`Repository`] :
//!
//! 1. **Engagement** : une seule écriture atomique de `meta.json` retire le compagnon de la liste, de l'ordre, de
//!    l'actif et des liaisons, note les secrets devenus inutiles et enregistre l'intention de suppression. À partir
//!    de là, le compagnon est logiquement supprimé : toute lecture ou écriture le refuse.
//! 2. **Corbeille** : profil, conversations et résidus d'écriture sont déplacés (renommage atomique) vers
//!    `trash/<id>-<nonce>/`.
//! 3. **Secrets** : ceux qui ne sont plus référencés sont effacés du coffre. Un échec est conservé et retenté, jamais
//!    avalé.
//! 4. **Purge** de la corbeille (3 tentatives : antivirus Windows), puis **finalisation** (l'intention disparaît de
//!    `meta.json`) et **contrôle** (aucun chemin ni contenu de `meta.json` ne mentionne plus l'identifiant).
//!
//! Une interruption à n'importe quelle étape est rattrapée par [`Repository::recover_pending`] au démarrage suivant.
//! Limites assumées : l'effacement physique sur SSD n'est pas garanti, et les sauvegardes du système ou des
//! antivirus échappent à l'application.

use crate::{
    error::StoreError,
    history::{conversation_ids_in, read_conversation_at},
    layout::parse_id,
    meta::{Meta, PendingDeletion},
    repository::{read_data_at, Repository},
    secrets::{secret_name, SecretStore},
};
use ai_hub_logic::canonical_uuid;
use serde::Serialize;
use std::{collections::BTreeSet, fs, io, path::Path, thread::sleep, time::Duration};

/// Interruption simulée à une étape de la suppression (tests de reprise).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FailPoint {
    AfterIntent,
    AfterTrash,
    AfterSecrets,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct DeletionReport {
    /// Rien à supprimer : le compagnon n'existait déjà plus.
    pub already_deleted: bool,
    pub conversations_removed: usize,
    pub messages_removed: usize,
    pub memories_removed: usize,
    pub secrets_removed: usize,
    /// Étiquette du profil fournisseur supprimé (plus aucun compagnon ne l'utilisait).
    pub provider_removed: Option<String>,
    /// Étiquette du profil fournisseur conservé (d'autres compagnons l'utilisent).
    pub provider_kept: Option<String>,
    /// Codes : `secret_delete_failed`, `trash_move_failed`, `purge_failed`, `meta_unreadable`.
    pub warnings: Vec<String>,
    /// Chemins qui mentionnent encore l'identifiant après la suppression (doit rester vide).
    pub residual: Vec<String>,
}

impl DeletionReport {
    fn warn(&mut self, code: &str) {
        if !self.warnings.iter().any(|w| w == code) {
            self.warnings.push(code.to_owned());
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ProviderImpact {
    pub id: String,
    pub label: String,
    /// Aucun autre compagnon ne l'utilise : la clé sera effacée avec le compagnon.
    pub secret_deleted: bool,
    pub shared_with: usize,
}

/// Ce que la suppression emportera, montré avant confirmation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DeletionPreview {
    pub id: String,
    pub name: Option<String>,
    pub conversations: usize,
    pub messages: usize,
    pub memories: usize,
    pub provider: Option<ProviderImpact>,
}

fn retry<T>(attempts: u32, mut f: impl FnMut() -> io::Result<T>) -> io::Result<T> {
    let mut last = None;
    for i in 0..attempts.max(1) {
        match f() {
            Ok(value) => return Ok(value),
            Err(error) => {
                last = Some(error);
                if i + 1 < attempts {
                    sleep(Duration::from_millis(50));
                }
            }
        }
    }
    Err(last.unwrap_or_else(|| io::Error::other("retry")))
}

fn purge_dir(path: &Path) -> io::Result<()> {
    if !path.exists() {
        return Ok(());
    }
    retry(3, || fs::remove_dir_all(path))
}

/// Chemins (relatifs à `root`) dont un élément mentionne `id`, et `meta.json` si son contenu le mentionne.
/// Sert au contrôle final de la suppression et aux tests.
pub fn scan_for_id(root: &Path, id: &str) -> Vec<String> {
    fn walk(dir: &Path, base: &Path, id: &str, found: &mut Vec<String>) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let relative = path
                .strip_prefix(base)
                .unwrap_or(&path)
                .to_string_lossy()
                .replace('\\', "/");
            if relative.contains(id) {
                found.push(relative);
            }
            if path.is_dir() {
                walk(&path, base, id, found);
            }
        }
    }
    let mut found = Vec::new();
    walk(root, root, id, &mut found);
    if fs::read_to_string(root.join("meta.json")).is_ok_and(|text| text.contains(id)) {
        found.push("meta.json (contenu)".to_owned());
    }
    found
}

impl Repository {
    /// Simule une interruption (tests de reprise) : la prochaine suppression échoue à cette étape, une seule fois.
    #[doc(hidden)]
    pub fn inject_failure(&self, point: FailPoint) {
        *self.fail.lock().unwrap_or_else(|e| e.into_inner()) = Some(point);
    }

    fn fail_point(&self, at: FailPoint) -> Result<(), StoreError> {
        let mut armed = self.fail.lock().unwrap_or_else(|e| e.into_inner());
        if *armed == Some(at) {
            *armed = None;
            return Err(StoreError::Injected);
        }
        Ok(())
    }

    fn count_conversations(&self, id: &str) -> (usize, usize) {
        let Ok(dir) = self.layout.conversation_dir(id) else {
            return (0, 0);
        };
        let ids = conversation_ids_in(&dir).unwrap_or_default();
        let mut messages = 0;
        for conversation_id in &ids {
            if let Ok(path) = self.layout.conversation_path(id, conversation_id) {
                if let Ok(conversation) = read_conversation_at(&path, id, conversation_id) {
                    messages += conversation.messages.len();
                }
            }
        }
        (ids.len(), messages)
    }

    pub fn preview_deletion(&self, id: &str) -> Result<DeletionPreview, StoreError> {
        let id = parse_id(id)?;
        let _guard = self.guard();
        let meta = self.read_meta()?;
        self.require_companion(&meta, &id)?;
        let data = read_data_at(&self.layout.profile_path(&id)?).ok();
        let (conversations, messages) = self.count_conversations(&id);
        let provider = meta.bindings.get(&id).and_then(|provider_id| {
            meta.provider(provider_id).map(|p| {
                let references = meta.references(provider_id);
                ProviderImpact {
                    id: p.id.clone(),
                    label: p.label.clone(),
                    secret_deleted: references <= 1,
                    shared_with: references.saturating_sub(1),
                }
            })
        });
        Ok(DeletionPreview {
            id,
            name: data
                .as_ref()
                .and_then(|d| d.profile.as_ref().map(|p| p.name.clone())),
            conversations,
            messages,
            memories: data.as_ref().map_or(0, |d| d.memory.items.len()),
            provider,
        })
    }

    /// Efface les secrets notés dans `meta.pending_secret_deletions`. Un échec les garde pour la prochaine reprise.
    pub(crate) fn process_secrets(
        &self,
        meta: &mut Meta,
        secrets: &dyn SecretStore,
        report: &mut DeletionReport,
    ) -> Result<(), StoreError> {
        if meta.pending_secret_deletions.is_empty() {
            return Ok(());
        }
        let names = std::mem::take(&mut meta.pending_secret_deletions);
        let mut remaining = Vec::new();
        for name in names {
            match secrets.delete(&name) {
                Ok(()) => report.secrets_removed += 1,
                Err(_) => {
                    remaining.push(name);
                    report.warn("secret_delete_failed");
                }
            }
        }
        meta.pending_secret_deletions = remaining;
        self.write_meta(meta)
    }

    fn move_to_trash(&self, id: &str, trash: &Path) -> io::Result<()> {
        fs::create_dir_all(trash)?;
        let invalid = |_| io::Error::other("invalid id");
        let profile = self.layout.profile_path(id).map_err(invalid)?;
        if profile.exists() {
            retry(3, || fs::rename(&profile, trash.join("profile.json")))?;
        }
        let conversations = self.layout.conversation_dir(id).map_err(invalid)?;
        if conversations.exists() {
            retry(3, || {
                fs::rename(&conversations, trash.join("conversations"))
            })?;
        }
        let prefix = format!("{id}.json.");
        for entry in fs::read_dir(self.layout.root())?.flatten() {
            let name = entry.file_name();
            if let Some(name) = name.to_str().filter(|n| n.starts_with(&prefix)) {
                retry(3, || fs::rename(entry.path(), trash.join(name)))?;
            }
        }
        Ok(())
    }

    /// Étapes 2 à 4 du protocole, idempotentes : reprises telles quelles après une interruption.
    fn finish(
        &self,
        meta: &mut Meta,
        pending: &PendingDeletion,
        secrets: &dyn SecretStore,
        report: &mut DeletionReport,
    ) -> Result<(), StoreError> {
        let trash = self.layout.trash_dir(&pending.id, &pending.nonce)?;
        if self.move_to_trash(&pending.id, &trash).is_err() {
            report.warn("trash_move_failed");
            return Ok(());
        }
        self.fail_point(FailPoint::AfterTrash)?;
        self.process_secrets(meta, secrets, report)?;
        self.fail_point(FailPoint::AfterSecrets)?;
        if purge_dir(&trash).is_err() {
            report.warn("purge_failed");
            return Ok(());
        }
        let _ = fs::remove_dir(self.layout.trash_root()); // seulement si vide
        meta.pending_deletions.retain(|p| p.id != pending.id);
        self.write_meta(meta)?;
        report
            .residual
            .extend(scan_for_id(self.layout.root(), &pending.id));
        Ok(())
    }

    /// Engage puis termine la suppression d'un compagnon. Renvoie `false` si rien n'existait.
    fn delete_locked(
        &self,
        meta: &mut Meta,
        id: &str,
        secrets: &dyn SecretStore,
        report: &mut DeletionReport,
    ) -> Result<bool, StoreError> {
        if let Some(pending) = meta.pending_deletions.iter().find(|p| p.id == id).cloned() {
            self.finish(meta, &pending, secrets, report)?;
            return Ok(true);
        }
        let profile_path = self.layout.profile_path(id)?;
        let known = profile_path.exists()
            || self.layout.conversation_dir(id)?.exists()
            || meta.order.iter().any(|o| o == id)
            || meta.bindings.contains_key(id);
        if !known {
            return Ok(false);
        }
        let (conversations, messages) = self.count_conversations(id);
        report.conversations_removed += conversations;
        report.messages_removed += messages;
        report.memories_removed += read_data_at(&profile_path).map_or(0, |d| d.memory.items.len());

        meta.order.retain(|o| o != id);
        if meta.active.as_deref() == Some(id) {
            meta.active = meta.order.first().cloned();
        }
        if let Some(provider_id) = meta.bindings.remove(id) {
            let label = meta.provider(&provider_id).map(|p| p.label.clone());
            if meta.references(&provider_id) == 0 {
                meta.providers.retain(|p| p.id != provider_id);
                let name = secret_name(&provider_id);
                if !meta.pending_secret_deletions.contains(&name) {
                    meta.pending_secret_deletions.push(name);
                }
                report.provider_removed = label;
            } else {
                report.provider_kept = label;
            }
        }
        let pending = PendingDeletion {
            id: id.to_owned(),
            nonce: uuid::Uuid::new_v4().simple().to_string(),
        };
        meta.pending_deletions.push(pending.clone());
        self.write_meta(meta)?; // point d'engagement
        self.fail_point(FailPoint::AfterIntent)?;
        self.finish(meta, &pending, secrets, report)?;
        Ok(true)
    }

    /// Supprime un compagnon avec ses conversations, ses souvenirs et, s'ils ne servent plus à personne, son profil
    /// fournisseur et sa clé. Idempotent. L'appelant annule d'abord les requêtes en cours de ce compagnon.
    pub fn delete_companion(
        &self,
        id: &str,
        secrets: &dyn SecretStore,
    ) -> Result<DeletionReport, StoreError> {
        let id = parse_id(id)?;
        let _guard = self.guard();
        let mut meta = self.read_meta()?;
        let mut report = DeletionReport::default();
        let known = self.delete_locked(&mut meta, &id, secrets, &mut report)?;
        report.already_deleted = !known;
        Ok(report)
    }

    /// Reprend les suppressions interrompues et les effacements de secrets restés en échec. À appeler au démarrage.
    pub fn recover_pending(&self, secrets: &dyn SecretStore) -> Result<DeletionReport, StoreError> {
        let _guard = self.guard();
        let mut meta = self.read_meta()?;
        let mut report = DeletionReport::default();
        for pending in meta.pending_deletions.clone() {
            self.finish(&mut meta, &pending, secrets, &mut report)?;
        }
        self.process_secrets(&mut meta, secrets, &mut report)?;
        Ok(report)
    }

    /// Efface **toutes** les données Companion : compagnons, conversations, profils fournisseur, clés, index.
    pub fn delete_all(&self, secrets: &dyn SecretStore) -> Result<DeletionReport, StoreError> {
        let _guard = self.guard();
        let mut report = DeletionReport::default();
        let mut meta = match self.read_meta() {
            Ok(meta) => meta,
            Err(_) => {
                report.warn("meta_unreadable");
                Meta::default()
            }
        };
        let mut ids: BTreeSet<String> = self.existing_ids(&meta)?;
        ids.extend(meta.pending_deletions.iter().map(|p| p.id.clone()));
        if let Ok(entries) = fs::read_dir(self.layout.conversations_root()) {
            ids.extend(
                entries
                    .flatten()
                    .filter_map(|e| e.file_name().to_str().and_then(canonical_uuid)),
            );
        }
        for id in ids {
            self.delete_locked(&mut meta, &id, secrets, &mut report)?;
        }
        for provider in std::mem::take(&mut meta.providers) {
            let name = secret_name(&provider.id);
            if !meta.pending_secret_deletions.contains(&name) {
                meta.pending_secret_deletions.push(name);
            }
            report.provider_removed.get_or_insert(provider.label);
        }
        meta.bindings.clear();
        meta.order.clear();
        meta.active = None;
        self.process_secrets(&mut meta, secrets, &mut report)?;
        if meta.pending_secret_deletions.is_empty() && meta.pending_deletions.is_empty() {
            for path in [self.layout.meta_path()] {
                if let Err(e) = fs::remove_file(&path) {
                    if e.kind() != io::ErrorKind::NotFound {
                        return Err(e.into());
                    }
                }
            }
            for dir in [self.layout.conversations_root(), self.layout.trash_root()] {
                purge_dir(&dir)?;
            }
            let _ = fs::remove_dir(self.layout.root()); // seulement si vide
        } else {
            self.write_meta(&meta)?;
        }
        Ok(report)
    }
}
