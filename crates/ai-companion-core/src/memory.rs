//! Mémoire personnalisée (cahier des charges, §5) : l'assistante ne retient que ce que l'utilisateur
//! autorise, et l'utilisateur peut tout consulter, modifier, supprimer, ou couper la mémoire.
//!
//! * La mémoire est **désactivée par défaut** (l'utilisateur l'active).
//! * Désactiver la mémoire n'efface rien : plus aucun souvenir n'est retenu ni transmis au modèle
//!   ([`MemoryStore::usable`] est vide), mais l'utilisateur peut encore tout consulter, modifier et supprimer.
//! * Le noyau n'a pas d'horloge ni de générateur d'identifiants : la plateforme fournit l'identifiant et
//!   l'horodatage (secondes Unix).

use crate::text::{char_count, clean_text};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

wire_enum! {
    /// Catégories d'informations que l'utilisateur peut autoriser (dans l'ordre du cahier des charges).
    pub enum MemoryKind {
        Name => "name",
        Preference => "preference",
        Interest => "interest",
        Habit => "habit",
        Topic => "topic",
        Goal => "goal",
        RelationalPreference => "relational_preference",
    }
}

wire_enum! {
    /// Pourquoi une opération sur la mémoire est refusée.
    pub enum MemoryError {
        Disabled => "disabled",
        KindNotAllowed => "kind_not_allowed",
        InvalidId => "invalid_id",
        DuplicateId => "duplicate_id",
        Full => "full",
        InvalidText => "invalid_text",
        NotFound => "not_found",
    }
}

/// Un souvenir.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MemoryItem {
    pub id: String,
    pub kind: MemoryKind,
    pub text: String,
    /// Dernière modification, en secondes Unix.
    pub updated_at: u64,
}

/// Réglages de la mémoire.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MemorySettings {
    pub enabled: bool,
    pub allowed_kinds: BTreeSet<MemoryKind>,
}

impl Default for MemorySettings {
    /// Mémoire coupée ; une fois activée, toutes les catégories sont permises tant que l'utilisateur n'en
    /// retire pas.
    fn default() -> Self {
        MemorySettings {
            enabled: false,
            allowed_kinds: MemoryKind::ALL.iter().copied().collect(),
        }
    }
}

/// État sérialisable de la mémoire (ce que la plateforme écrit sur disque).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MemoryState {
    pub settings: MemorySettings,
    pub items: Vec<MemoryItem>,
}

fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn clean_memory_text(raw: &str) -> Result<String, MemoryError> {
    let text = clean_text(raw);
    if (1..=MemoryStore::MAX_TEXT_CHARS).contains(&char_count(&text)) {
        Ok(text)
    } else {
        Err(MemoryError::InvalidText)
    }
}

/// Mémoire en cours d'utilisation. Toutes les opérations vérifient les réglages et nettoient les textes.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MemoryStore {
    state: MemoryState,
}

impl MemoryStore {
    pub const MAX_ITEMS: usize = 200;
    pub const MAX_TEXT_CHARS: usize = 300;

    /// Reconstruit la mémoire depuis un état lu sur disque, en le validant (identifiants uniques, textes
    /// nettoyés, nombre de souvenirs borné).
    pub fn from_state(mut state: MemoryState) -> Result<MemoryStore, MemoryError> {
        if state.items.len() > Self::MAX_ITEMS {
            return Err(MemoryError::Full);
        }
        let mut seen = BTreeSet::new();
        for item in &mut state.items {
            if !valid_id(&item.id) {
                return Err(MemoryError::InvalidId);
            }
            if !seen.insert(item.id.clone()) {
                return Err(MemoryError::DuplicateId);
            }
            item.text = clean_memory_text(&item.text)?;
        }
        Ok(MemoryStore { state })
    }

    pub fn to_state(&self) -> MemoryState {
        self.state.clone()
    }

    pub fn settings(&self) -> &MemorySettings {
        &self.state.settings
    }

    /// Consultation : toujours possible, même mémoire coupée.
    pub fn items(&self) -> &[MemoryItem] {
        &self.state.items
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.state.settings.enabled = enabled;
    }

    pub fn set_kind_allowed(&mut self, kind: MemoryKind, allowed: bool) {
        if allowed {
            self.state.settings.allowed_kinds.insert(kind);
        } else {
            self.state.settings.allowed_kinds.remove(&kind);
        }
    }

    /// Retient un souvenir, si la mémoire est active et la catégorie autorisée.
    pub fn remember(
        &mut self,
        id: &str,
        kind: MemoryKind,
        text: &str,
        now: u64,
    ) -> Result<(), MemoryError> {
        if !self.state.settings.enabled {
            return Err(MemoryError::Disabled);
        }
        if !self.state.settings.allowed_kinds.contains(&kind) {
            return Err(MemoryError::KindNotAllowed);
        }
        if !valid_id(id) {
            return Err(MemoryError::InvalidId);
        }
        if self.state.items.iter().any(|item| item.id == id) {
            return Err(MemoryError::DuplicateId);
        }
        if self.state.items.len() >= Self::MAX_ITEMS {
            return Err(MemoryError::Full);
        }
        let text = clean_memory_text(text)?;
        self.state.items.push(MemoryItem {
            id: id.to_owned(),
            kind,
            text,
            updated_at: now,
        });
        Ok(())
    }

    /// Modifie le texte d'un souvenir. Permis même mémoire coupée : l'utilisateur garde la main.
    pub fn update_text(&mut self, id: &str, text: &str, now: u64) -> Result<(), MemoryError> {
        let text = clean_memory_text(text)?;
        let item = self
            .state
            .items
            .iter_mut()
            .find(|item| item.id == id)
            .ok_or(MemoryError::NotFound)?;
        item.text = text;
        item.updated_at = now;
        Ok(())
    }

    pub fn delete(&mut self, id: &str) -> Result<(), MemoryError> {
        let position = self
            .state
            .items
            .iter()
            .position(|item| item.id == id)
            .ok_or(MemoryError::NotFound)?;
        self.state.items.remove(position);
        Ok(())
    }

    /// Efface tous les souvenirs et renvoie combien il y en avait. Les réglages sont conservés.
    pub fn delete_all(&mut self) -> usize {
        let count = self.state.items.len();
        self.state.items.clear();
        count
    }

    /// Souvenirs que l'assistante a le droit d'utiliser : aucun si la mémoire est coupée, sinon ceux des
    /// catégories autorisées.
    pub fn usable(&self) -> Vec<&MemoryItem> {
        if !self.state.settings.enabled {
            return Vec::new();
        }
        self.state
            .items
            .iter()
            .filter(|item| self.state.settings.allowed_kinds.contains(&item.kind))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn enabled_store() -> MemoryStore {
        let mut store = MemoryStore::default();
        store.set_enabled(true);
        store
    }

    #[test]
    fn memory_is_off_by_default_and_remembers_nothing() {
        let mut store = MemoryStore::default();
        assert!(!store.settings().enabled);
        assert_eq!(
            store.remember("m-1", MemoryKind::Name, "Prénom : Sam", 10),
            Err(MemoryError::Disabled)
        );
        assert!(store.items().is_empty());
    }

    #[test]
    fn remembers_only_allowed_kinds() {
        let mut store = enabled_store();
        store.set_kind_allowed(MemoryKind::Goal, false);
        assert_eq!(
            store.remember("m-1", MemoryKind::Goal, "Courir un 10 km", 10),
            Err(MemoryError::KindNotAllowed)
        );
        assert_eq!(
            store.remember("m-2", MemoryKind::Interest, "Aime la randonnée", 11),
            Ok(())
        );
        assert_eq!(store.items().len(), 1);
    }

    #[test]
    fn the_user_can_consult_modify_and_delete() {
        let mut store = enabled_store();
        store
            .remember("m-1", MemoryKind::Habit, "Court le matin", 10)
            .unwrap();
        store
            .remember("m-2", MemoryKind::Topic, "Cinéma", 11)
            .unwrap();

        store.update_text("m-1", "  Court le  soir ", 20).unwrap();
        assert_eq!(store.items()[0].text, "Court le soir");
        assert_eq!(store.items()[0].updated_at, 20);
        assert_eq!(
            store.update_text("nope", "x", 21),
            Err(MemoryError::NotFound)
        );
        assert_eq!(
            store.update_text("m-1", "   ", 21),
            Err(MemoryError::InvalidText)
        );

        store.delete("m-1").unwrap();
        assert_eq!(store.delete("m-1"), Err(MemoryError::NotFound));
        assert_eq!(store.items().len(), 1);
        assert_eq!(store.delete_all(), 1);
        assert!(store.items().is_empty());
    }

    #[test]
    fn switching_memory_off_hides_it_from_the_assistant_without_erasing_it() {
        let mut store = enabled_store();
        store
            .remember("m-1", MemoryKind::Name, "Prénom : Sam", 10)
            .unwrap();
        assert_eq!(store.usable().len(), 1);

        store.set_enabled(false);
        assert!(store.usable().is_empty());
        assert_eq!(
            store.items().len(),
            1,
            "l'utilisateur peut toujours consulter"
        );
        assert!(store.update_text("m-1", "Prénom : Samy", 11).is_ok());
        assert!(store.delete("m-1").is_ok());
    }

    #[test]
    fn disallowing_a_kind_stops_using_its_memories() {
        let mut store = enabled_store();
        store
            .remember("m-1", MemoryKind::Name, "Prénom : Sam", 10)
            .unwrap();
        store
            .remember("m-2", MemoryKind::Goal, "Courir un 10 km", 11)
            .unwrap();
        store.set_kind_allowed(MemoryKind::Goal, false);
        let usable: Vec<&str> = store.usable().iter().map(|i| i.id.as_str()).collect();
        assert_eq!(usable, ["m-1"]);
    }

    #[test]
    fn validates_ids_texts_and_capacity() {
        let mut store = enabled_store();
        assert_eq!(
            store.remember("", MemoryKind::Name, "x", 1),
            Err(MemoryError::InvalidId)
        );
        assert_eq!(
            store.remember("a b", MemoryKind::Name, "x", 1),
            Err(MemoryError::InvalidId)
        );
        assert_eq!(
            store.remember(&"a".repeat(65), MemoryKind::Name, "x", 1),
            Err(MemoryError::InvalidId)
        );
        assert_eq!(
            store.remember("ok", MemoryKind::Name, "\u{200B}", 1),
            Err(MemoryError::InvalidText)
        );
        let too_long = "x".repeat(MemoryStore::MAX_TEXT_CHARS + 1);
        assert_eq!(
            store.remember("ok", MemoryKind::Name, &too_long, 1),
            Err(MemoryError::InvalidText)
        );
        assert!(store
            .remember(
                "ok",
                MemoryKind::Name,
                &"x".repeat(MemoryStore::MAX_TEXT_CHARS),
                1
            )
            .is_ok());
        assert_eq!(
            store.remember("ok", MemoryKind::Name, "y", 1),
            Err(MemoryError::DuplicateId)
        );

        let mut full = enabled_store();
        for n in 0..MemoryStore::MAX_ITEMS {
            full.remember(&format!("m-{n}"), MemoryKind::Topic, "x", 1)
                .unwrap();
        }
        assert_eq!(
            full.remember("one-more", MemoryKind::Topic, "x", 1),
            Err(MemoryError::Full)
        );
    }

    #[test]
    fn state_round_trip_validates_what_it_reads() {
        let mut store = enabled_store();
        store
            .remember("m-1", MemoryKind::Name, "Prénom : Sam", 10)
            .unwrap();
        let state = store.to_state();
        assert_eq!(
            MemoryStore::from_state(state.clone()).unwrap().to_state(),
            state
        );

        let mut duplicated = state.clone();
        duplicated.items.push(duplicated.items[0].clone());
        assert_eq!(
            MemoryStore::from_state(duplicated),
            Err(MemoryError::DuplicateId)
        );

        let mut bad_id = state.clone();
        bad_id.items[0].id = "a/b".to_owned();
        assert_eq!(MemoryStore::from_state(bad_id), Err(MemoryError::InvalidId));

        let mut dirty = state;
        dirty.items[0].text = "  Prénom \u{200B}: Sam ".to_owned();
        let cleaned = MemoryStore::from_state(dirty).unwrap();
        assert_eq!(cleaned.items()[0].text, "Prénom : Sam");
    }
}
