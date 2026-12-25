mod common;

use ai_companion_core::{memory::MemoryStore, profile::Relationship};
use ai_companion_store::{testing::TempDir, StoreError, MAX_COMPANIONS};
use common::*;
use std::fs;

#[test]
fn create_update_and_persist_across_reopen() {
    let tmp = TempDir::new("persist");
    let id = {
        let repo = repo(&tmp);
        let id = repo.create_companion(Some(profile("Luna"))).unwrap();
        repo.update_companion(&id, |d| {
            d.profile.as_mut().unwrap().name = "Luna Bis".into();
            Ok(())
        })
        .unwrap();
        id
    };
    let reopened = repo(&tmp); // « redémarrage »
    let data = reopened.read_companion(&id).unwrap();
    assert_eq!(data.profile.unwrap().name, "Luna Bis");
    let list = reopened.list_companions().unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].id, id);
    assert_eq!(list[0].name.as_deref(), Some("Luna Bis"));
    assert_eq!(list[0].relationship, Some(Relationship::Friend));
    assert!(list[0].active && list[0].needs_repair.is_none());
}

#[test]
fn companions_are_isolated_and_listed_in_creation_order() {
    let tmp = TempDir::new("isolated");
    let repo = repo(&tmp);
    let a = repo.create_companion(Some(profile("A"))).unwrap();
    let b = repo.create_companion(Some(profile("B"))).unwrap();
    remember(&repo, &a, "aime le thé");
    assert_eq!(repo.read_companion(&a).unwrap().memory.items.len(), 1);
    assert!(
        repo.read_companion(&b).unwrap().memory.items.is_empty(),
        "aucun souvenir ne traverse les compagnons"
    );
    let names: Vec<_> = repo
        .list_companions()
        .unwrap()
        .into_iter()
        .map(|c| c.name.unwrap())
        .collect();
    assert_eq!(names, ["A", "B"]);
}

#[test]
fn memory_is_off_by_default_survives_reopen_and_disabled_memory_is_not_usable() {
    let tmp = TempDir::new("memory");
    let id = {
        let repo = repo(&tmp);
        let id = repo.create_companion(None).unwrap();
        let data = repo.read_companion(&id).unwrap();
        assert!(
            !data.memory.settings.enabled,
            "mémoire désactivée par défaut"
        );
        remember(&repo, &id, "préfère les matins");
        id
    };
    let repo = repo(&tmp);
    repo.update_companion(&id, |d| {
        let mut store = MemoryStore::from_state(d.memory.clone()).unwrap();
        assert_eq!(store.usable().len(), 1);
        store.set_enabled(false);
        assert!(store.usable().is_empty(), "désactivée : jamais injectée");
        d.memory = store.to_state();
        Ok(())
    })
    .unwrap();
    let data = repo.read_companion(&id).unwrap();
    assert_eq!(data.memory.items.len(), 1, "désactiver ne supprime pas");
}

#[test]
fn legacy_fixed_id_file_is_listed_and_readable() {
    let tmp = TempDir::new("legacy");
    let legacy = "00000000-0000-4000-8000-000000000001";
    fs::create_dir_all(tmp.root()).unwrap();
    fs::write(
        tmp.root().join(format!("{legacy}.json")),
        r#"{"profile":null,"memory":{"settings":{"enabled":true,"allowed_kinds":["preference"]},"items":[{"id":"00000000-0000-4000-8000-0000000000aa","kind":"preference","text":"ancien souvenir","updated_at":5}]}}"#,
    )
    .unwrap();
    let repo = repo(&tmp);
    let list = repo.list_companions().unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].id, legacy);
    assert!(list[0].needs_repair.is_none(), "{:?}", list[0].needs_repair);
    assert_eq!(
        repo.read_companion(legacy).unwrap().memory.items[0].text,
        "ancien souvenir"
    );
}

#[test]
fn unreadable_file_is_flagged_and_never_overwritten() {
    let tmp = TempDir::new("corrupt");
    let repo = repo(&tmp);
    let id = repo.create_companion(Some(profile("Ok"))).unwrap();
    let path = tmp.root().join(format!("{id}.json"));
    fs::write(&path, "{ pas du json").unwrap();
    let list = repo.list_companions().unwrap();
    assert_eq!(
        list[0].needs_repair.as_deref(),
        Some("invalid: companion_data")
    );
    assert!(matches!(
        repo.update_companion(&id, |_| Ok(())),
        Err(StoreError::Invalid(_))
    ));
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        "{ pas du json",
        "le fichier abîmé n'est jamais écrasé"
    );
}

#[test]
fn a_profile_not_allowed_for_an_unknown_age_is_flagged() {
    let tmp = TempDir::new("age");
    let repo = repo(&tmp);
    let mut romantic = profile("R");
    romantic.relationship = Relationship::Romantic;
    let id = repo.create_companion(Some(romantic)).unwrap();
    assert_eq!(
        repo.list_companions().unwrap()[0].needs_repair.as_deref(),
        Some("invalid: profile")
    );
    assert!(repo.read_companion(&id).is_err());
}

#[test]
fn every_entry_point_rejects_bad_ids() {
    let tmp = TempDir::new("ids");
    let repo = repo(&tmp);
    repo.create_companion(None).unwrap();
    for bad in [
        "../meta",
        "..\\..\\x",
        "",
        "{00000000-0000-4000-8000-000000000001}",
        "A0000000-0000-4000-8000-000000000001",
    ] {
        assert_eq!(
            repo.read_companion(bad).unwrap_err(),
            StoreError::InvalidId,
            "{bad}"
        );
        assert_eq!(
            repo.update_companion(bad, |_| Ok(())).unwrap_err(),
            StoreError::InvalidId
        );
        assert_eq!(repo.set_active(bad).unwrap_err(), StoreError::InvalidId);
        assert_eq!(
            repo.create_conversation(bad, 1).unwrap_err(),
            StoreError::InvalidId
        );
        assert_eq!(
            repo.preview_deletion(bad).unwrap_err(),
            StoreError::InvalidId
        );
    }
}

#[test]
fn the_number_of_companions_is_bounded() {
    let tmp = TempDir::new("limit");
    let repo = repo(&tmp);
    for _ in 0..MAX_COMPANIONS {
        repo.create_companion(None).unwrap();
    }
    assert_eq!(
        repo.create_companion(None).unwrap_err(),
        StoreError::Limit("companions")
    );
    assert_eq!(repo.list_companions().unwrap().len(), MAX_COMPANIONS);
}

#[test]
fn active_companion_follows_creation_and_can_be_switched() {
    let tmp = TempDir::new("active");
    let repo = repo(&tmp);
    assert_eq!(repo.active_companion().unwrap(), None);
    let a = repo.create_companion(None).unwrap();
    let b = repo.create_companion(None).unwrap();
    assert_eq!(
        repo.active_companion().unwrap().as_deref(),
        Some(a.as_str())
    );
    repo.set_active(&b).unwrap();
    assert_eq!(
        repo.active_companion().unwrap().as_deref(),
        Some(b.as_str())
    );
    let reopened = common::repo(&tmp);
    assert_eq!(
        reopened.active_companion().unwrap().as_deref(),
        Some(b.as_str()),
        "le choix survit au redémarrage"
    );
    assert_eq!(
        repo.set_active("00000000-0000-4000-8000-0000000000ff")
            .unwrap_err(),
        StoreError::NotFound
    );
}

#[test]
fn update_refuses_a_missing_companion_and_creates_nothing() {
    let tmp = TempDir::new("missing");
    let repo = repo(&tmp);
    let ghost = "00000000-0000-4000-8000-0000000000ee";
    assert_eq!(
        repo.update_companion(ghost, |_| Ok(())).unwrap_err(),
        StoreError::NotFound
    );
    assert_eq!(
        repo.read_companion(ghost).unwrap_err(),
        StoreError::NotFound
    );
    assert!(!tmp.root().join(format!("{ghost}.json")).exists());
}

#[test]
fn a_corrupt_index_is_reported_and_never_replaced() {
    let tmp = TempDir::new("meta");
    let repo = repo(&tmp);
    repo.create_companion(None).unwrap();
    let meta = tmp.root().join("meta.json");
    fs::write(&meta, "{ cassé").unwrap();
    assert!(matches!(
        repo.list_companions(),
        Err(StoreError::Invalid(_))
    ));
    assert!(matches!(
        repo.create_companion(None),
        Err(StoreError::Invalid(_))
    ));
    assert_eq!(fs::read_to_string(&meta).unwrap(), "{ cassé");
}
