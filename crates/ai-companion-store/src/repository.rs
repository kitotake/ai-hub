//! Compagnons : création, liste, lecture, mise à jour, compagnon actif. Les profils fournisseur, l'historique et
//! la suppression sont dans `providers.rs`, `history.rs` et `deletion.rs` (même [`Repository`]).

use crate::{
    deletion::FailPoint,
    error::StoreError,
    layout::{new_id, parse_id, Layout, MAX_COMPANIONS},
    meta::Meta,
};
use ai_companion_core::{
    memory::{MemoryState, MemoryStore},
    profile::{AgeStatus, CompanionProfile, Relationship},
    voice::VoiceSettings,
};
use ai_hub_logic::{canonical_uuid, StateWriter};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeSet,
    fs, io,
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard},
};

/// Contenu de `<id>.json` : le format historique, inchangé (les fichiers déjà écrits restent lisibles).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CompanionData {
    pub profile: Option<CompanionProfile>,
    #[serde(default)]
    pub memory: MemoryState,
    /// Settings introduced after the first persisted format. Older companion files use safe defaults.
    #[serde(default)]
    pub voice: VoiceSettings,
}

/// Ligne de la liste des compagnons.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct CompanionSummary {
    pub id: String,
    pub name: Option<String>,
    pub relationship: Option<Relationship>,
    pub provider_id: Option<String>,
    pub active: bool,
    /// Code de la raison pour laquelle le fichier est illisible ; il n'est jamais écrasé.
    pub needs_repair: Option<String>,
}

/// Point d'accès unique au disque. Toutes les opérations sont sérialisées par un verrou interne : ne jamais en
/// appeler une depuis un `FnOnce` passé à une autre (verrou non réentrant).
pub struct Repository {
    pub(crate) layout: Layout,
    pub(crate) writer: StateWriter,
    lock: Mutex<()>,
    pub(crate) fail: Mutex<Option<FailPoint>>,
}

/// Lit et valide un fichier de compagnon (mêmes contrôles qu'avant : mémoire cohérente, profil valide pour un âge inconnu).
pub(crate) fn read_data_at(path: &Path) -> Result<CompanionData, StoreError> {
    let bytes = fs::read(path).map_err(|e| {
        if e.kind() == io::ErrorKind::NotFound {
            StoreError::NotFound
        } else {
            e.into()
        }
    })?;
    let data: CompanionData =
        serde_json::from_slice(&bytes).map_err(|_| StoreError::Invalid("companion_data".into()))?;
    MemoryStore::from_state(data.memory.clone())
        .map_err(|_| StoreError::Invalid("memory".into()))?;
    data.voice
        .clone()
        .normalize()
        .map_err(|_| StoreError::Invalid("voice".into()))?;
    if let Some(profile) = &data.profile {
        profile
            .clone()
            .normalize(AgeStatus::Unknown)
            .map_err(|_| StoreError::Invalid("profile".into()))?;
    }
    Ok(data)
}

impl Repository {
    pub fn new(root: PathBuf) -> Self {
        Self {
            layout: Layout::new(root),
            writer: StateWriter::new(),
            lock: Mutex::new(()),
            fail: Mutex::new(None),
        }
    }

    pub fn root(&self) -> &Path {
        self.layout.root()
    }

    pub(crate) fn guard(&self) -> MutexGuard<'_, ()> {
        self.lock.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub(crate) fn read_meta(&self) -> Result<Meta, StoreError> {
        match fs::read(self.layout.meta_path()) {
            Ok(bytes) => {
                serde_json::from_slice(&bytes).map_err(|_| StoreError::Invalid("meta".into()))
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Meta::default()),
            Err(e) => Err(e.into()),
        }
    }

    pub(crate) fn write_json<T: Serialize>(
        &self,
        path: &Path,
        value: &T,
    ) -> Result<(), StoreError> {
        let bytes = serde_json::to_vec_pretty(value)
            .map_err(|_| StoreError::Invalid("serialize".into()))?;
        self.writer.write_with(path, || Ok(bytes))?;
        Ok(())
    }

    pub(crate) fn write_meta(&self, meta: &Meta) -> Result<(), StoreError> {
        fs::create_dir_all(self.layout.root())?;
        self.write_json(&self.layout.meta_path(), meta)
    }

    /// Compagnons dont le fichier existe et qui ne sont pas en cours de suppression.
    pub(crate) fn existing_ids(&self, meta: &Meta) -> Result<BTreeSet<String>, StoreError> {
        let mut ids = BTreeSet::new();
        let entries = match fs::read_dir(self.layout.root()) {
            Ok(entries) => entries,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(ids),
            Err(e) => return Err(e.into()),
        };
        for entry in entries.flatten() {
            let name = entry.file_name();
            let Some(stem) = name.to_str().and_then(|n| n.strip_suffix(".json")) else {
                continue;
            };
            if let Some(id) = canonical_uuid(stem) {
                if !meta.pending_deletions.iter().any(|p| p.id == id) {
                    ids.insert(id);
                }
            }
        }
        Ok(ids)
    }

    pub(crate) fn companion_exists(&self, meta: &Meta, id: &str) -> bool {
        !meta.pending_deletions.iter().any(|p| p.id == id)
            && self
                .layout
                .profile_path(id)
                .map(|p| p.is_file())
                .unwrap_or(false)
    }

    pub(crate) fn require_companion(&self, meta: &Meta, id: &str) -> Result<(), StoreError> {
        if self.companion_exists(meta, id) {
            Ok(())
        } else {
            Err(StoreError::NotFound)
        }
    }

    /// Identifiants existants, dans l'ordre de l'index puis les autres par identifiant.
    fn ordered_ids(&self, meta: &Meta) -> Result<Vec<String>, StoreError> {
        let existing = self.existing_ids(meta)?;
        let mut out: Vec<String> = Vec::new();
        for id in &meta.order {
            if existing.contains(id) && !out.contains(id) {
                out.push(id.clone());
            }
        }
        for id in existing {
            if !out.contains(&id) {
                out.push(id);
            }
        }
        Ok(out)
    }

    fn effective_active(meta: &Meta, ids: &[String]) -> Option<String> {
        meta.active
            .clone()
            .filter(|a| ids.contains(a))
            .or_else(|| ids.first().cloned())
    }

    pub fn list_companions(&self) -> Result<Vec<CompanionSummary>, StoreError> {
        let _guard = self.guard();
        let meta = self.read_meta()?;
        let ids = self.ordered_ids(&meta)?;
        let active = Self::effective_active(&meta, &ids);
        let mut out = Vec::with_capacity(ids.len());
        for id in ids {
            let path = self.layout.profile_path(&id)?;
            let (name, relationship, needs_repair) = match read_data_at(&path) {
                Ok(data) => (
                    data.profile.as_ref().map(|p| p.name.clone()),
                    data.profile.as_ref().map(|p| p.relationship),
                    None,
                ),
                Err(error) => (None, None, Some(error.to_string())),
            };
            out.push(CompanionSummary {
                provider_id: meta.bindings.get(&id).cloned(),
                active: active.as_deref() == Some(id.as_str()),
                id,
                name,
                relationship,
                needs_repair,
            });
        }
        Ok(out)
    }

    /// Crée un compagnon (l'identifiant est toujours fabriqué ici, jamais par l'interface). Le profil, s'il est donné,
    /// doit déjà avoir été validé pour l'âge connu ; il est de toute façon revalidé à chaque lecture.
    pub fn create_companion(
        &self,
        profile: Option<CompanionProfile>,
    ) -> Result<String, StoreError> {
        let _guard = self.guard();
        let mut meta = self.read_meta()?;
        if self.ordered_ids(&meta)?.len() >= MAX_COMPANIONS {
            return Err(StoreError::Limit("companions"));
        }
        let id = new_id();
        fs::create_dir_all(self.layout.root())?;
        let data = CompanionData {
            profile,
            memory: MemoryState::default(),
            voice: VoiceSettings::default(),
        };
        self.write_json(&self.layout.profile_path(&id)?, &data)?;
        meta.order.push(id.clone());
        if meta.active.is_none() {
            meta.active = Some(id.clone());
        }
        if let [only] = meta.providers.as_slice() {
            let provider_id = only.id.clone();
            meta.bindings.insert(id.clone(), provider_id);
        }
        self.write_meta(&meta)?;
        Ok(id)
    }

    pub fn read_companion(&self, id: &str) -> Result<CompanionData, StoreError> {
        let id = parse_id(id)?;
        let _guard = self.guard();
        let meta = self.read_meta()?;
        self.require_companion(&meta, &id)?;
        read_data_at(&self.layout.profile_path(&id)?)
    }

    /// Lecture-modification-écriture sous verrou. Refuse un compagnon absent ou en cours de suppression : une écriture
    /// tardive ne recrée jamais un fichier.
    pub fn update_companion<T>(
        &self,
        id: &str,
        f: impl FnOnce(&mut CompanionData) -> Result<T, StoreError>,
    ) -> Result<T, StoreError> {
        let id = parse_id(id)?;
        let _guard = self.guard();
        let meta = self.read_meta()?;
        self.require_companion(&meta, &id)?;
        let path = self.layout.profile_path(&id)?;
        let mut data = read_data_at(&path)?;
        let result = f(&mut data)?;
        self.write_json(&path, &data)?;
        Ok(result)
    }

    pub fn active_companion(&self) -> Result<Option<String>, StoreError> {
        let _guard = self.guard();
        let meta = self.read_meta()?;
        let ids = self.ordered_ids(&meta)?;
        Ok(Self::effective_active(&meta, &ids))
    }

    pub fn set_active(&self, id: &str) -> Result<(), StoreError> {
        let id = parse_id(id)?;
        let _guard = self.guard();
        let mut meta = self.read_meta()?;
        self.require_companion(&meta, &id)?;
        meta.active = Some(id);
        self.write_meta(&meta)
    }
}
