use ai_companion_core::{
    memory::{MemoryItem, MemoryKind, MemoryState, MemoryStore},
    profile::{AgeStatus, CompanionProfile},
    prompt::{build_system_prompt, build_voice_system_prompt},
    speakable::{speakable, Speakable},
    text::clean_text,
    voice::{
        choose_voice, may_read_aloud, readiness, InputMode, SpeechOrigin, VoiceBlock,
        VoiceCapabilities, VoiceChoice, VoiceSettings,
    },
    voice_session::{step as voice_step, Transition, VoiceEvent, VoiceState},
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

/// Erreur renvoyée par `companion_reply` tant qu'aucun accès à une IA n'est configuré. L'interface la reconnaît
/// et l'explique ; ne pas la reformuler sans mettre à jour `src/companion/reply.ts`.
pub const AI_NOT_CONFIGURED: &str = "AI access is not configured yet.";
pub const NO_PROFILE: &str = "No companion profile yet.";
pub const EMPTY_MESSAGE: &str = "Empty message.";

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CompanionData {
    pub profile: Option<CompanionProfile>,
    #[serde(default)]
    pub memory: MemoryState,
    /// Réglages de voix. Absents des fichiers écrits avant la phase 4 : valeurs par défaut.
    #[serde(default)]
    pub voice: VoiceSettings,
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
                data.voice
                    .clone()
                    .normalize()
                    .map_err(|e| format!("Invalid companion voice settings: {e:?}"))?;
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
    /// Vérifie puis enregistre les réglages de voix, sans toucher au profil ni à la mémoire, et renvoie l'état
    /// complet tel qu'il vient d'être écrit.
    fn save_voice(&self, id: &str, voice: VoiceSettings) -> Result<CompanionData, String> {
        let normalized = voice
            .normalize()
            .map_err(|e| format!("Voice settings rejected: {e:?}"))?;
        self.update(id, |data| {
            data.voice = normalized;
            Ok(data.clone())
        })
    }
    /// Consigne système d'une réponse : celle de la conversation vocale (`voice`) ou celle de l'écrit, bâtie sur le
    /// profil enregistré et sur les seuls souvenirs que l'utilisateur autorise.
    fn system_prompt(&self, id: &str, voice: bool) -> Result<String, String> {
        let data = {
            let _guard = lock(&self.lock);
            self.read(id)?
        };
        let profile = data.profile.ok_or_else(|| NO_PROFILE.to_owned())?;
        let memory = MemoryStore::from_state(data.memory)
            .map_err(|e| format!("Invalid companion memory: {e:?}"))?;
        let usable = memory.usable();
        let prompt = if voice {
            build_voice_system_prompt(&profile, AgeStatus::Unknown, &usable)
        } else {
            build_system_prompt(&profile, AgeStatus::Unknown, &usable)
        };
        prompt.map_err(|e| format!("Profile rejected: {e:?}"))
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

#[tauri::command]
pub fn save_companion_voice(
    store: CompanionState<'_>,
    companion_id: String,
    voice: VoiceSettings,
) -> Result<CompanionData, String> {
    store.save_voice(&companion_id, voice)
}
/// La conversation vocale peut-elle démarrer ? `None` : oui ; sinon la première raison qui l'en empêche.
#[tauri::command]
pub fn companion_voice_readiness(
    settings: VoiceSettings,
    capabilities: VoiceCapabilities,
    language: String,
    call_active: bool,
) -> Option<VoiceBlock> {
    readiness(&settings, &capabilities, &language, call_active).err()
}
/// La voix à utiliser pour la langue de la conversation, et pourquoi.
#[tauri::command]
pub fn companion_choose_voice(
    settings: VoiceSettings,
    capabilities: VoiceCapabilities,
    language: String,
) -> Option<VoiceChoice> {
    choose_voice(&settings, &capabilities, &language)
}
/// Ce texte peut-il être lu à voix haute dans la conversation écrite ? Jamais un rappel ni un message spontané.
#[tauri::command]
pub fn companion_may_read_aloud(
    settings: VoiceSettings,
    capabilities: VoiceCapabilities,
    language: String,
    origin: SpeechOrigin,
) -> bool {
    may_read_aloud(&settings, &capabilities, &language, origin)
}
/// Applique un événement à la conversation vocale. `None` : l'événement est ignoré. L'état n'est pas conservé ici :
/// c'est l'interface qui le garde et le renvoie, le noyau ne décide que de la suite.
#[tauri::command]
pub fn companion_voice_step(
    state: VoiceState,
    event: String,
    mode: InputMode,
    may_start: bool,
) -> Result<Option<Transition>, String> {
    let event =
        VoiceEvent::from_wire(&event).ok_or_else(|| format!("Unknown voice event: {event}"))?;
    Ok(voice_step(state, event, mode, may_start))
}
/// Répond à un message de l'utilisateur. **Point d'accroche de l'adaptateur fournisseur** : la consigne système est
/// déjà bâtie (vocale ou écrite) ; l'envoi à une IA n'existe pas encore, donc la réponse est l'erreur
/// [`AI_NOT_CONFIGURED`]. Quand l'adaptateur sera là, seule la dernière ligne change.
#[tauri::command]
pub fn companion_reply(
    store: CompanionState<'_>,
    companion_id: String,
    transcript: String,
    voice: bool,
) -> Result<String, String> {
    if clean_text(&transcript).is_empty() {
        return Err(EMPTY_MESSAGE.to_owned());
    }
    let _system_prompt = store.system_prompt(&companion_id, voice)?;
    Err(AI_NOT_CONFIGURED.to_owned())
}
/// Ce qu'il faut lire à voix haute pour cette réponse (sans mise en forme, liens ni emojis).
#[tauri::command]
pub fn companion_speakable(text: String) -> Speakable {
    speakable(&text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ai_companion_core::voice::NOTICE_VERSION;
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

    fn acknowledged() -> VoiceSettings {
        VoiceSettings {
            acknowledged_notice: NOTICE_VERSION,
            ..VoiceSettings::default()
        }
    }
    fn write_raw(store: &CompanionStore, id: &str, json: &str) {
        let path = store.path(id).unwrap();
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, json).unwrap();
    }
    #[test]
    fn a_file_written_before_the_voice_existed_still_loads_with_default_settings() {
        let dir = temp();
        let store = CompanionStore::new(dir.clone());
        let id = Uuid::new_v4().to_string();
        write_raw(&store, &id, r#"{"profile":null}"#);
        let data = store.read(&id).unwrap();
        assert_eq!(data.voice, VoiceSettings::default());
        assert!(!data.voice.notice_current());
        // Un compagnon qui n'a jamais rien enregistré a aussi les réglages les plus prudents.
        let fresh = store.read(&Uuid::new_v4().to_string()).unwrap();
        assert!(!fresh.voice.allow_cloud && !fresh.voice.read_replies_aloud);
        let _ = fs::remove_dir_all(dir);
    }
    #[test]
    fn voice_settings_are_checked_saved_and_survive_a_restart() {
        let dir = temp();
        let id = Uuid::new_v4().to_string();
        let store = CompanionStore::new(dir.clone());
        let settings = VoiceSettings {
            voice_id: Some("Microsoft Denise Online".into()),
            rate_percent: 130,
            input_mode: InputMode::HandsFree,
            read_replies_aloud: true,
            ..acknowledged()
        };
        let saved = store.save_voice(&id, settings.clone()).unwrap();
        assert_eq!(saved.voice, settings);
        assert_eq!(
            CompanionStore::new(dir.clone()).read(&id).unwrap().voice,
            settings
        );

        // Des réglages invalides sont refusés et n'effacent pas les précédents.
        let bad = VoiceSettings {
            rate_percent: 500,
            ..acknowledged()
        };
        let error = store.save_voice(&id, bad).unwrap_err();
        assert!(error.contains("Voice settings rejected"), "{error}");
        assert_eq!(store.read(&id).unwrap().voice, settings);
        let _ = fs::remove_dir_all(dir);
    }
    #[test]
    fn saving_the_voice_leaves_the_profile_and_the_memory_alone() {
        let dir = temp();
        let id = Uuid::new_v4().to_string();
        let store = CompanionStore::new(dir.clone());
        store
            .update(&id, |d| {
                let mut m = MemoryStore::default();
                m.set_enabled(true);
                m.remember("item-1", MemoryKind::Interest, "Randonnée", 1)
                    .unwrap();
                d.memory = m.to_state();
                Ok(())
            })
            .unwrap();
        let before = store.read(&id).unwrap();
        let after = store.save_voice(&id, acknowledged()).unwrap();
        assert_eq!(after.memory, before.memory);
        assert_eq!(after.profile.is_some(), before.profile.is_some());
        assert_ne!(after.voice, before.voice);
        let _ = fs::remove_dir_all(dir);
    }
    #[test]
    fn invalid_voice_data_on_disk_is_refused_rather_than_trusted() {
        let dir = temp();
        let store = CompanionStore::new(dir.clone());
        let id = Uuid::new_v4().to_string();
        let voice = |rate: u16| {
            format!(
                r#"{{"profile":null,"voice":{{"voice_id":null,"rate_percent":{rate},"pitch_percent":100,
                "volume_percent":100,"input_mode":"push_to_talk","read_replies_aloud":false,
                "allow_cloud":false,"acknowledged_notice":0}}}}"#
            )
        };
        write_raw(&store, &id, &voice(100));
        assert!(store.read(&id).is_ok());
        write_raw(&store, &id, &voice(0));
        let error = store.read(&id).unwrap_err();
        assert!(
            error.contains("Invalid companion voice settings"),
            "{error}"
        );
        // Un champ inconnu (par exemple « store_audio ») n'est jamais ignoré en silence.
        write_raw(
            &store,
            &id,
            r#"{"profile":null,"voice":{"voice_id":null,"rate_percent":100,"pitch_percent":100,
            "volume_percent":100,"input_mode":"push_to_talk","read_replies_aloud":false,
            "allow_cloud":false,"acknowledged_notice":0,"store_audio":true}}"#,
        );
        assert!(store
            .read(&id)
            .unwrap_err()
            .contains("Invalid companion data"));
        let _ = fs::remove_dir_all(dir);
    }
    fn french_caps() -> VoiceCapabilities {
        serde_json::from_str(
            r#"{"speech_output":true,"speech_input":"on_device","voices":[
            {"id":"fr","name":"Denise","language":"fr-FR","processing":"on_device","quality":"standard"}]}"#,
        )
        .unwrap()
    }
    #[test]
    fn the_stateless_commands_follow_the_core() {
        let caps = french_caps();
        assert_eq!(
            companion_voice_readiness(
                VoiceSettings::default(),
                caps.clone(),
                "fr-FR".into(),
                false
            ),
            Some(VoiceBlock::NoticeNotAcknowledged)
        );
        assert_eq!(
            companion_voice_readiness(acknowledged(), caps.clone(), "fr-FR".into(), false),
            None
        );
        assert_eq!(
            companion_voice_readiness(acknowledged(), caps.clone(), "fr-FR".into(), true),
            Some(VoiceBlock::CallInProgress)
        );
        let choice = companion_choose_voice(acknowledged(), caps.clone(), "fr-FR".into()).unwrap();
        assert_eq!(choice.voice_id, "fr");
        let reading = VoiceSettings {
            read_replies_aloud: true,
            ..acknowledged()
        };
        assert!(companion_may_read_aloud(
            reading.clone(),
            caps.clone(),
            "fr-FR".into(),
            SpeechOrigin::ReplyToUser
        ));
        assert!(!companion_may_read_aloud(
            reading,
            caps,
            "fr-FR".into(),
            SpeechOrigin::Notification
        ));
        assert_eq!(
            companion_speakable("Un **bon** départ 😀".into()).chunks,
            ["Un bon départ"]
        );
    }
    #[test]
    fn the_voice_step_command_parses_events_and_ignores_what_the_core_ignores() {
        let step = |state, event: &str, may_start| {
            companion_voice_step(state, event.into(), InputMode::PushToTalk, may_start)
        };
        let opened = step(VoiceState::Off, "user.start_voice", true)
            .unwrap()
            .unwrap();
        assert_eq!(opened.next, VoiceState::Ready);
        assert_eq!(step(VoiceState::Off, "user.start_voice", false), Ok(None));
        // Une réponse que personne n'attend n'est pas lue.
        assert_eq!(
            step(VoiceState::Ready, "assistant.reply_ready", true),
            Ok(None)
        );
        let spoken = step(VoiceState::Thinking, "assistant.reply_ready", true)
            .unwrap()
            .unwrap();
        assert_eq!(spoken.next, VoiceState::Speaking);
        assert!(step(VoiceState::Off, "user.dance", true)
            .unwrap_err()
            .contains("Unknown voice event"));
        assert!(step(VoiceState::Off, "start_voice", true).is_err());
    }
    fn friend_profile() -> CompanionProfile {
        serde_json::from_str(
            r#"{"name":"Léa","backstory":null,"relationship":"friend","traits":["calm"],
            "affection":"medium","style":"warm","nicknames":[],"interests":[],
            "conversation":{"reply_length":"long","use_emoji":true}}"#,
        )
        .unwrap()
    }
    #[test]
    fn the_system_prompt_follows_the_channel_and_only_uses_what_the_user_allows() {
        let dir = temp();
        let store = CompanionStore::new(dir.clone());
        let id = Uuid::new_v4().to_string();
        // Pas de profil : on le dit, on n'invente rien.
        assert_eq!(store.system_prompt(&id, false), Err(NO_PROFILE.to_owned()));
        store
            .update(&id, |d| {
                d.profile = Some(friend_profile());
                let mut m = MemoryStore::default();
                m.set_enabled(true);
                m.remember("item-1", MemoryKind::Interest, "Randonnée", 1)
                    .unwrap();
                d.memory = m.to_state();
                Ok(())
            })
            .unwrap();

        let written = store.system_prompt(&id, false).unwrap();
        let spoken = store.system_prompt(&id, true).unwrap();
        assert!(written.contains("emojis : oui") && !written.contains("conversation vocale"));
        assert!(spoken.contains("emojis : non (conversation vocale)"));
        assert!(spoken.contains("voix de synthèse"));
        assert!(written.contains("Randonnée") && spoken.contains("Randonnée"));

        // Mémoire désactivée par l'utilisateur : plus aucun souvenir dans la consigne.
        store
            .update(&id, |d| {
                let mut m = MemoryStore::from_state(d.memory.clone()).unwrap();
                m.set_enabled(false);
                d.memory = m.to_state();
                Ok(())
            })
            .unwrap();
        assert!(!store
            .system_prompt(&id, true)
            .unwrap()
            .contains("Randonnée"));
        let _ = fs::remove_dir_all(dir);
    }
}
