use ai_companion_core::{
    memory::{MemoryItem, MemoryKind, MemoryState, MemoryStore},
    profile::{AgeStatus, CompanionProfile},
};
use ai_hub_logic::StateWriter;
use serde::{Deserialize, Serialize};
use std::{
    fs, io,
    path::PathBuf,
    sync::{Mutex, MutexGuard},
    time::{SystemTime, UNIX_EPOCH},
};
use tauri::State;
use uuid::Uuid;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CompanionData {
    pub profile: Option<CompanionProfile>,
    #[serde(default)]
    pub memory: MemoryState,
}

pub struct CompanionStore {
    dir: PathBuf,
    writer: StateWriter,
    lock: Mutex<()>,
}
pub type CompanionState<'a> = State<'a, CompanionStore>;
impl CompanionStore {
    pub fn new(dir: PathBuf) -> Self {
        Self {
            dir,
            writer: StateWriter::new(),
            lock: Mutex::new(()),
        }
    }
    fn path(&self, id: &str) -> Result<PathBuf, String> {
        let parsed = Uuid::parse_str(id).map_err(|_| "Invalid companion id".to_string())?;
        if parsed.to_string() != id.to_ascii_lowercase() {
            return Err("Invalid companion id".into());
        }
        Ok(self.dir.join("companions").join(format!("{parsed}.json")))
    }
    fn read(&self, id: &str) -> Result<CompanionData, String> {
        let path = self.path(id)?;
        match fs::read(path) {
            Ok(bytes) => {
                let data: CompanionData = serde_json::from_slice(&bytes)
                    .map_err(|e| format!("Invalid companion data: {e}"))?;
                MemoryStore::from_state(data.memory.clone())
                    .map_err(|e| format!("Invalid companion memory: {e:?}"))?;
                if let Some(profile) = &data.profile {
                    profile
                        .clone()
                        .normalize(AgeStatus::Unknown)
                        .map_err(|e| format!("Invalid companion profile: {e:?}"))?;
                }
                Ok(data)
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(CompanionData::default()),
            Err(e) => Err(format!("Could not read companion data: {e}")),
        }
    }
    fn write(&self, id: &str, data: &CompanionData) -> Result<(), String> {
        let path = self.path(id)?;
        let parent = path.parent().ok_or("Invalid companion path")?;
        fs::create_dir_all(parent)
            .map_err(|e| format!("Could not create companion storage: {e}"))?;
        let bytes = serde_json::to_vec_pretty(data).map_err(|e| e.to_string())?;
        self.writer
            .write_with(&path, || Ok(bytes))
            .map_err(|e| format!("Could not save companion data: {e}"))
    }
    fn update<T>(
        &self,
        id: &str,
        f: impl FnOnce(&mut CompanionData) -> Result<T, String>,
    ) -> Result<T, String> {
        let _guard = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        let mut data = self.read(id)?;
        let result = f(&mut data)?;
        self.write(id, &data)?;
        Ok(result)
    }
}
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}
fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

#[tauri::command]
pub fn get_companion_state(
    store: CompanionState<'_>,
    companion_id: String,
) -> Result<CompanionData, String> {
    let _guard = lock(&store.lock);
    let data = store.read(&companion_id)?;
    Ok(data)
}
#[tauri::command]
pub fn save_companion_profile(
    store: CompanionState<'_>,
    companion_id: String,
    profile: CompanionProfile,
) -> Result<CompanionData, String> {
    let normalized = profile
        .normalize(AgeStatus::Unknown)
        .map_err(|e| format!("Profile rejected: {e:?}"))?;
    store.update(&companion_id, |data| {
        data.profile = Some(normalized);
        Ok(())
    })?;
    store.read(&companion_id)
}
#[tauri::command]
pub fn set_companion_memory_enabled(
    store: CompanionState<'_>,
    companion_id: String,
    enabled: bool,
) -> Result<MemoryState, String> {
    store.update(&companion_id, |data| {
        let mut memory = MemoryStore::from_state(data.memory.clone())
            .map_err(|e| format!("Invalid memory: {e:?}"))?;
        memory.set_enabled(enabled);
        data.memory = memory.to_state();
        Ok(())
    })?;
    Ok(store.read(&companion_id)?.memory)
}
#[tauri::command]
pub fn add_companion_memory(
    store: CompanionState<'_>,
    companion_id: String,
    kind: MemoryKind,
    text: String,
) -> Result<Vec<MemoryItem>, String> {
    store.update(&companion_id, |data| {
        let mut memory = MemoryStore::from_state(data.memory.clone())
            .map_err(|e| format!("Invalid memory: {e:?}"))?;
        memory
            .remember(&Uuid::new_v4().to_string(), kind, &text, unix_now())
            .map_err(|e| format!("Memory rejected: {e:?}"))?;
        data.memory = memory.to_state();
        Ok(())
    })?;
    Ok(store.read(&companion_id)?.memory.items)
}
#[tauri::command]
pub fn update_companion_memory(
    store: CompanionState<'_>,
    companion_id: String,
    memory_id: String,
    text: String,
) -> Result<Vec<MemoryItem>, String> {
    store.update(&companion_id, |data| {
        let mut memory = MemoryStore::from_state(data.memory.clone())
            .map_err(|e| format!("Invalid memory: {e:?}"))?;
        memory
            .update_text(&memory_id, &text, unix_now())
            .map_err(|e| format!("Memory update rejected: {e:?}"))?;
        data.memory = memory.to_state();
        Ok(())
    })?;
    Ok(store.read(&companion_id)?.memory.items)
}
#[tauri::command]
pub fn delete_companion_memory(
    store: CompanionState<'_>,
    companion_id: String,
    memory_id: String,
) -> Result<Vec<MemoryItem>, String> {
    store.update(&companion_id, |data| {
        let mut memory = MemoryStore::from_state(data.memory.clone())
            .map_err(|e| format!("Invalid memory: {e:?}"))?;
        memory
            .delete(&memory_id)
            .map_err(|e| format!("Memory delete rejected: {e:?}"))?;
        data.memory = memory.to_state();
        Ok(())
    })?;
    Ok(store.read(&companion_id)?.memory.items)
}
#[tauri::command]
pub fn clear_companion_memory(
    store: CompanionState<'_>,
    companion_id: String,
) -> Result<Vec<MemoryItem>, String> {
    store.update(&companion_id, |data| {
        let mut memory = MemoryStore::from_state(data.memory.clone())
            .map_err(|e| format!("Invalid memory: {e:?}"))?;
        memory.delete_all();
        data.memory = memory.to_state();
        Ok(())
    })?;
    Ok(store.read(&companion_id)?.memory.items)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn temp() -> PathBuf {
        std::env::temp_dir().join(format!(
            "companion-store-{}-{}",
            std::process::id(),
            Uuid::new_v4()
        ))
    }
    #[test]
    fn data_is_persisted_and_isolated_by_companion_id() {
        let dir = temp();
        let store = CompanionStore::new(dir.clone());
        let a = Uuid::new_v4().to_string();
        let b = Uuid::new_v4().to_string();
        store
            .update(&a, |d| {
                let mut m = MemoryStore::default();
                m.set_enabled(true);
                m.remember("item-1", MemoryKind::Interest, "Randonnée", 1)
                    .unwrap();
                d.memory = m.to_state();
                Ok(())
            })
            .unwrap();
        assert_eq!(store.read(&a).unwrap().memory.items.len(), 1);
        assert!(store.read(&b).unwrap().memory.items.is_empty());
        let _ = fs::remove_dir_all(dir);
    }
    #[test]
    fn memory_crud_survives_store_reopen_and_disabled_memory_is_not_usable() {
        let dir = temp();
        let id = Uuid::new_v4().to_string();
        let first = CompanionStore::new(dir.clone());
        first
            .update(&id, |d| {
                let mut m = MemoryStore::default();
                m.set_enabled(true);
                m.remember("item-1", MemoryKind::Interest, "Randonnée", 10)
                    .unwrap();
                d.memory = m.to_state();
                Ok(())
            })
            .unwrap();
        let reopened = CompanionStore::new(dir.clone());
        reopened
            .update(&id, |d| {
                let mut m = MemoryStore::from_state(d.memory.clone()).unwrap();
                m.update_text("item-1", "Vélo", 20).unwrap();
                d.memory = m.to_state();
                Ok(())
            })
            .unwrap();
        let reopened_again = CompanionStore::new(dir.clone());
        let item = &reopened_again.read(&id).unwrap().memory.items[0];
        assert_eq!(item.text, "Vélo");
        assert_eq!(item.updated_at, 20);
        reopened_again
            .update(&id, |d| {
                let mut m = MemoryStore::from_state(d.memory.clone()).unwrap();
                m.delete("item-1").unwrap();
                d.memory = m.to_state();
                Ok(())
            })
            .unwrap();
        let reopened_third = CompanionStore::new(dir.clone());
        assert!(reopened_third.read(&id).unwrap().memory.items.is_empty());
        reopened_third
            .update(&id, |d| {
                let mut m = MemoryStore::default();
                m.set_enabled(true);
                m.remember("item-2", MemoryKind::Interest, "Lecture", 30)
                    .unwrap();
                m.set_enabled(false);
                assert!(m.usable().is_empty());
                d.memory = m.to_state();
                Ok(())
            })
            .unwrap();
        let persisted = reopened_third.read(&id).unwrap();
        let m = MemoryStore::from_state(persisted.memory).unwrap();
        assert!(!m.settings().enabled);
        assert!(m.usable().is_empty());
        assert_eq!(m.items().len(), 1);
        let _ = fs::remove_dir_all(dir);
    }
    #[test]
    fn companion_id_is_validated_before_path_use() {
        let store = CompanionStore::new(temp());
        assert!(store.path("../../state.json").is_err());
    }
}
