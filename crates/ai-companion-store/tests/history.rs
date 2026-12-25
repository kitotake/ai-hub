mod common;

use ai_companion_core::conversation::{FailureKind, MessageStatus, Role, MAX_MESSAGE_CHARS};
use ai_companion_store::{new_id, testing::TempDir, StoreError, MAX_CONVERSATIONS};
use common::*;
use std::fs;

#[test]
fn create_list_modify_delete_and_persist() {
    let tmp = TempDir::new("history");
    let (companion, conv) = {
        let repo = repo(&tmp);
        let companion = repo.create_companion(Some(profile("Luna"))).unwrap();
        let conv = repo.create_conversation(&companion, 100).unwrap();
        repo.modify_conversation(&companion, &conv.id, |c| {
            c.push_user(&new_id(), "Bonjour\nça va ?", 101)?;
            Ok(())
        })
        .unwrap();
        (companion, conv.id)
    };
    let repo = repo(&tmp); // redémarrage
    let list = repo.list_conversations(&companion).unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(
        (
            list[0].id.as_str(),
            list[0].title.as_deref(),
            list[0].message_count
        ),
        (conv.as_str(), Some("Bonjour"), 1)
    );
    let loaded = repo.get_conversation(&companion, &conv).unwrap();
    assert_eq!(loaded.messages[0].role, Role::User);
    assert_eq!(loaded.messages[0].status, MessageStatus::Pending);
    repo.modify_conversation(&companion, &conv, |c| {
        let id = c.messages[0].id.clone();
        c.set_status(&id, MessageStatus::Failed, Some(FailureKind::Timeout), 102)?;
        Ok(())
    })
    .unwrap();
    assert_eq!(
        repo.get_conversation(&companion, &conv).unwrap().messages[0].failure,
        Some(FailureKind::Timeout)
    );
    repo.delete_conversation(&companion, &conv).unwrap();
    assert_eq!(
        repo.get_conversation(&companion, &conv).unwrap_err(),
        StoreError::NotFound
    );
    assert_eq!(
        repo.delete_conversation(&companion, &conv).unwrap_err(),
        StoreError::NotFound
    );
}

#[test]
fn the_most_recent_conversation_comes_first() {
    let tmp = TempDir::new("order");
    let repo = repo(&tmp);
    let companion = repo.create_companion(None).unwrap();
    let old = repo.create_conversation(&companion, 10).unwrap();
    let new = repo.create_conversation(&companion, 20).unwrap();
    repo.modify_conversation(&companion, &old.id, |c| {
        c.push_user(&new_id(), "plus récent", 30)?;
        Ok(())
    })
    .unwrap();
    let ids: Vec<_> = repo
        .list_conversations(&companion)
        .unwrap()
        .into_iter()
        .map(|c| c.id)
        .collect();
    assert_eq!(ids, [old.id, new.id]);
}

#[test]
fn history_is_stored_apart_from_the_profile_and_memory() {
    let tmp = TempDir::new("apart");
    let repo = repo(&tmp);
    let companion = repo.create_companion(Some(profile("Luna"))).unwrap();
    let conv = repo.create_conversation(&companion, 1).unwrap();
    repo.modify_conversation(&companion, &conv.id, |c| {
        c.push_user(&new_id(), "un message très secret", 2)?;
        Ok(())
    })
    .unwrap();
    let profile_file = fs::read_to_string(tmp.root().join(format!("{companion}.json"))).unwrap();
    assert!(!profile_file.contains("très secret"));
    let meta = fs::read_to_string(tmp.root().join("meta.json")).unwrap();
    assert!(!meta.contains("très secret"));
    let conv_file = fs::read_to_string(
        tmp.root()
            .join("conversations")
            .join(&companion)
            .join(format!("{}.json", conv.id)),
    )
    .unwrap();
    assert!(conv_file.contains("très secret"));
}

#[test]
fn a_conversation_claimed_by_another_companion_is_refused() {
    let tmp = TempDir::new("identity");
    let repo = repo(&tmp);
    let a = repo.create_companion(None).unwrap();
    let b = repo.create_companion(None).unwrap();
    let conv = repo.create_conversation(&a, 1).unwrap();
    // On glisse le fichier de A dans le dossier de B : il ne doit jamais être servi à B.
    let dir_b = tmp.root().join("conversations").join(&b);
    fs::create_dir_all(&dir_b).unwrap();
    fs::copy(
        tmp.root()
            .join("conversations")
            .join(&a)
            .join(format!("{}.json", conv.id)),
        dir_b.join(format!("{}.json", conv.id)),
    )
    .unwrap();
    assert!(matches!(
        repo.get_conversation(&b, &conv.id),
        Err(StoreError::Invalid(_))
    ));
    assert!(
        repo.list_conversations(&b).unwrap().is_empty(),
        "illisible : ignoré, jamais servi"
    );
}

#[test]
fn an_unreadable_conversation_is_ignored_in_the_list_and_kept_on_disk() {
    let tmp = TempDir::new("badconv");
    let repo = repo(&tmp);
    let companion = repo.create_companion(None).unwrap();
    let good = repo.create_conversation(&companion, 1).unwrap();
    let bad = new_id();
    let bad_path = tmp
        .root()
        .join("conversations")
        .join(&companion)
        .join(format!("{bad}.json"));
    fs::write(&bad_path, "nope").unwrap();
    let ids: Vec<_> = repo
        .list_conversations(&companion)
        .unwrap()
        .into_iter()
        .map(|c| c.id)
        .collect();
    assert_eq!(ids, [good.id]);
    assert_eq!(fs::read_to_string(bad_path).unwrap(), "nope");
}

#[test]
fn clearing_the_history_keeps_the_profile_and_the_memory() {
    let tmp = TempDir::new("clear");
    let repo = repo(&tmp);
    let companion = repo.create_companion(Some(profile("Luna"))).unwrap();
    remember(&repo, &companion, "aime la mer");
    repo.create_conversation(&companion, 1).unwrap();
    repo.create_conversation(&companion, 2).unwrap();
    assert_eq!(repo.clear_history(&companion).unwrap(), 2);
    assert!(repo.list_conversations(&companion).unwrap().is_empty());
    let data = repo.read_companion(&companion).unwrap();
    assert_eq!(data.profile.unwrap().name, "Luna");
    assert_eq!(data.memory.items.len(), 1);
}

#[test]
fn the_number_of_conversations_is_bounded_and_messages_are_validated() {
    let tmp = TempDir::new("convlimit");
    let repo = repo(&tmp);
    let companion = repo.create_companion(None).unwrap();
    let first = repo.create_conversation(&companion, 1).unwrap();
    for i in 1..MAX_CONVERSATIONS {
        repo.create_conversation(&companion, 1 + i as u64).unwrap();
    }
    assert_eq!(
        repo.create_conversation(&companion, 999).unwrap_err(),
        StoreError::Limit("conversations")
    );
    let too_long = "x".repeat(MAX_MESSAGE_CHARS + 1);
    let error = repo
        .modify_conversation(&companion, &first.id, |c| {
            Ok(c.push_user(&new_id(), &too_long, 5)?)
        })
        .unwrap_err();
    assert_eq!(error, StoreError::Invalid("message_too_long".into()));
    assert!(
        repo.get_conversation(&companion, &first.id)
            .unwrap()
            .messages
            .is_empty(),
        "rien n'est écrit si la validation échoue"
    );
}

#[test]
fn a_snapshot_reads_profile_memory_conversation_and_provider_together() {
    let tmp = TempDir::new("snapshot");
    let repo = repo(&tmp);
    let companion = repo.create_companion(Some(profile("Luna"))).unwrap();
    remember(&repo, &companion, "aime la mer");
    let provider = repo
        .save_provider(provider_input("Ollama", "http://localhost:11434/v1"))
        .unwrap();
    let conv = repo.create_conversation(&companion, 1).unwrap();
    let snap = repo.snapshot(&companion, &conv.id).unwrap();
    assert_eq!(snap.data.profile.unwrap().name, "Luna");
    assert_eq!(snap.data.memory.items.len(), 1);
    assert_eq!(snap.conversation.id, conv.id);
    assert_eq!(
        snap.provider.unwrap().id,
        provider.id,
        "le premier profil est appliqué au compagnon existant"
    );
}
