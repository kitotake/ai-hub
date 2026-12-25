mod common;

use ai_companion_core::conversation::MessageStatus;
use ai_companion_store::{
    new_id, scan_for_id, secret_name, testing::TempDir, FailPoint, InMemorySecretStore, Repository,
    SecretStore, StoreError,
};
use common::*;
use std::fs;

struct Fixture {
    companion: String,
    provider: String,
}

/// Un compagnon complet : profil, 2 souvenirs, 2 conversations (3 messages en tout), un profil fournisseur et sa clé.
fn populate(repo: &Repository, secrets: &InMemorySecretStore) -> Fixture {
    let companion = repo.create_companion(Some(profile("Luna"))).unwrap();
    remember(repo, &companion, "aime la mer");
    remember(repo, &companion, "déteste le lundi");
    let provider = repo
        .save_provider(provider_input("OpenAI", "https://api.openai.com/v1"))
        .unwrap();
    secrets
        .set(&secret_name(&provider.id), "sk-secret-key")
        .unwrap();
    let one = repo.create_conversation(&companion, 10).unwrap();
    let two = repo.create_conversation(&companion, 20).unwrap();
    repo.modify_conversation(&companion, &one.id, |c| {
        let id = new_id();
        c.push_user(&id, "Bonjour, voici un secret", 11)?;
        c.complete(&id, &new_id(), "Bonjour !", 12)?;
        Ok(())
    })
    .unwrap();
    repo.modify_conversation(&companion, &two.id, |c| {
        c.push_user(&new_id(), "Un autre message", 21)?;
        Ok(())
    })
    .unwrap();
    Fixture {
        companion,
        provider: provider.id,
    }
}

#[test]
fn deleting_a_companion_removes_everything_and_leaves_no_residue() {
    let tmp = TempDir::new("del-all");
    let repo = repo(&tmp);
    let secrets = InMemorySecretStore::new();
    let fx = populate(&repo, &secrets);
    let preview = repo.preview_deletion(&fx.companion).unwrap();
    assert_eq!(
        (preview.conversations, preview.messages, preview.memories),
        (2, 3, 2)
    );
    assert_eq!(preview.name.as_deref(), Some("Luna"));
    let impact = preview.provider.clone().unwrap();
    assert!(
        impact.secret_deleted && impact.shared_with == 0,
        "{impact:?}"
    );

    let report = repo.delete_companion(&fx.companion, &secrets).unwrap();
    assert_eq!(
        (
            report.conversations_removed,
            report.messages_removed,
            report.memories_removed,
            report.secrets_removed
        ),
        (2, 3, 2, 1)
    );
    assert_eq!(report.provider_removed.as_deref(), Some("OpenAI"));
    assert!(
        report.warnings.is_empty() && report.residual.is_empty() && !report.already_deleted,
        "{report:?}"
    );

    assert!(
        scan_for_id(&tmp.root(), &fx.companion).is_empty(),
        "{:?}",
        scan_for_id(&tmp.root(), &fx.companion)
    );
    assert!(!tmp.root().join("trash").exists(), "la corbeille est vidée");
    assert!(!tmp
        .root()
        .join("conversations")
        .join(&fx.companion)
        .exists());
    assert!(secrets.names().is_empty(), "la clé est effacée du coffre");
    assert!(
        !fs::read_to_string(tmp.root().join("meta.json"))
            .unwrap()
            .contains(&fx.provider),
        "plus aucune trace du profil fournisseur"
    );
    assert!(repo.list_companions().unwrap().is_empty());
    assert_eq!(
        repo.read_companion(&fx.companion).unwrap_err(),
        StoreError::NotFound
    );
    let json = serde_json::to_string(&report).unwrap();
    assert!(
        !json.contains("sk-secret-key") && !json.contains(tmp.path().to_str().unwrap()),
        "le rapport ne contient ni clé ni chemin"
    );
}

#[test]
fn other_companions_and_their_files_are_untouched() {
    let tmp = TempDir::new("del-others");
    let repo = repo(&tmp);
    let secrets = InMemorySecretStore::new();
    let fx = populate(&repo, &secrets);
    let other = repo.create_companion(Some(profile("Sol"))).unwrap();
    repo.create_conversation(&other, 5).unwrap();
    let id_files = |dir: &std::path::Path| -> Vec<(String, Vec<u8>)> {
        snapshot_files(dir)
            .into_iter()
            .filter(|(name, _)| name.contains(&other))
            .collect()
    };
    let before = id_files(&tmp.root());
    assert_eq!(before.len(), 2, "profil + une conversation");
    repo.delete_companion(&fx.companion, &secrets).unwrap();
    assert_eq!(
        id_files(&tmp.root()),
        before,
        "les fichiers de l'autre compagnon sont identiques octet pour octet"
    );
    let list = repo.list_companions().unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].id, other);
}

#[test]
fn a_shared_provider_and_its_key_are_kept_and_reported() {
    let tmp = TempDir::new("del-shared");
    let repo = repo(&tmp);
    let secrets = InMemorySecretStore::new();
    let fx = populate(&repo, &secrets);
    let other = repo.create_companion(Some(profile("Sol"))).unwrap();
    assert_eq!(
        repo.provider_for(&other).unwrap().unwrap().id,
        fx.provider,
        "l'unique profil est partagé"
    );
    let impact = repo
        .preview_deletion(&fx.companion)
        .unwrap()
        .provider
        .unwrap();
    assert!(!impact.secret_deleted);
    assert_eq!(impact.shared_with, 1);
    let report = repo.delete_companion(&fx.companion, &secrets).unwrap();
    assert_eq!(report.provider_kept.as_deref(), Some("OpenAI"));
    assert_eq!(report.provider_removed, None);
    assert_eq!(report.secrets_removed, 0);
    assert_eq!(
        secrets.names(),
        [secret_name(&fx.provider)],
        "la clé reste pour l'autre compagnon"
    );
    assert_eq!(repo.provider_for(&other).unwrap().unwrap().id, fx.provider);
    // Quand le dernier compagnon qui l'utilise part, la clé part aussi.
    let last = repo.delete_companion(&other, &secrets).unwrap();
    assert_eq!(last.provider_removed.as_deref(), Some("OpenAI"));
    assert!(secrets.names().is_empty());
}

#[test]
fn a_failing_secret_store_is_never_silent_and_is_retried() {
    let tmp = TempDir::new("del-secretfail");
    let repo = repo(&tmp);
    let secrets = InMemorySecretStore::new();
    let fx = populate(&repo, &secrets);
    secrets.set_failing(true);
    let report = repo.delete_companion(&fx.companion, &secrets).unwrap();
    assert_eq!(report.warnings, ["secret_delete_failed"]);
    assert_eq!(report.secrets_removed, 0);
    assert!(
        scan_for_id(&tmp.root(), &fx.companion).is_empty(),
        "les données du compagnon sont parties malgré l'échec"
    );
    secrets.set_failing(false);
    assert_eq!(secrets.names().len(), 1);
    let again = repo.recover_pending(&secrets).unwrap();
    assert_eq!(again.secrets_removed, 1);
    assert!(secrets.names().is_empty());
    let third = repo.recover_pending(&secrets).unwrap();
    assert_eq!((third.secrets_removed, third.warnings.len()), (0, 0));
}

#[test]
fn an_interruption_at_every_step_is_recovered_without_residue() {
    for point in [
        FailPoint::AfterIntent,
        FailPoint::AfterTrash,
        FailPoint::AfterSecrets,
    ] {
        let tmp = TempDir::new("del-crash");
        let secrets = InMemorySecretStore::new();
        let fx = {
            let repo = repo(&tmp);
            let fx = populate(&repo, &secrets);
            repo.inject_failure(point);
            assert_eq!(
                repo.delete_companion(&fx.companion, &secrets).unwrap_err(),
                StoreError::Injected,
                "{point:?}"
            );
            fx
        }; // « le processus s'arrête ici »
        let repo = repo(&tmp); // redémarrage
        assert!(
            repo.list_companions().unwrap().is_empty(),
            "{point:?} : déjà logiquement supprimé"
        );
        assert_eq!(
            repo.read_companion(&fx.companion).unwrap_err(),
            StoreError::NotFound,
            "{point:?}"
        );
        assert_eq!(
            repo.create_conversation(&fx.companion, 1).unwrap_err(),
            StoreError::NotFound,
            "{point:?}"
        );

        let report = repo.recover_pending(&secrets).unwrap();
        assert!(report.warnings.is_empty(), "{point:?} : {report:?}");
        assert!(
            scan_for_id(&tmp.root(), &fx.companion).is_empty(),
            "{point:?} : {:?}",
            scan_for_id(&tmp.root(), &fx.companion)
        );
        assert!(!tmp.root().join("trash").exists(), "{point:?}");
        assert!(
            secrets.names().is_empty(),
            "{point:?} : la clé est effacée à la reprise"
        );

        let second = repo.recover_pending(&secrets).unwrap();
        assert_eq!(
            (second.secrets_removed, second.warnings.len()),
            (0, 0),
            "{point:?} : la reprise est idempotente"
        );
        assert!(
            repo.delete_companion(&fx.companion, &secrets)
                .unwrap()
                .already_deleted,
            "{point:?}"
        );
    }
}

#[test]
fn deleting_twice_is_harmless() {
    let tmp = TempDir::new("del-twice");
    let repo = repo(&tmp);
    let secrets = InMemorySecretStore::new();
    let fx = populate(&repo, &secrets);
    assert!(
        !repo
            .delete_companion(&fx.companion, &secrets)
            .unwrap()
            .already_deleted
    );
    let second = repo.delete_companion(&fx.companion, &secrets).unwrap();
    assert!(second.already_deleted);
    assert!(second.warnings.is_empty() && second.residual.is_empty());
    let never_existed = repo
        .delete_companion("00000000-0000-4000-8000-0000000000dd", &secrets)
        .unwrap();
    assert!(never_existed.already_deleted);
}

#[test]
fn a_late_write_cannot_resurrect_a_deleted_companion() {
    let tmp = TempDir::new("del-late");
    let repo = repo(&tmp);
    let secrets = InMemorySecretStore::new();
    let fx = populate(&repo, &secrets);
    let conv = repo.list_conversations(&fx.companion).unwrap()[0]
        .id
        .clone();
    repo.delete_companion(&fx.companion, &secrets).unwrap();
    // Ce qu'ferait une réponse du fournisseur arrivée après la suppression :
    let late_reply = repo.modify_conversation(&fx.companion, &conv, |c| {
        c.set_status(&c.messages[0].id.clone(), MessageStatus::Answered, None, 99)?;
        Ok(())
    });
    assert_eq!(late_reply.unwrap_err(), StoreError::NotFound);
    assert_eq!(
        repo.update_companion(&fx.companion, |_| Ok(()))
            .unwrap_err(),
        StoreError::NotFound
    );
    assert_eq!(
        repo.create_conversation(&fx.companion, 1).unwrap_err(),
        StoreError::NotFound
    );
    assert_eq!(
        repo.bind_provider(&fx.companion, None).unwrap_err(),
        StoreError::NotFound
    );
    assert!(
        scan_for_id(&tmp.root(), &fx.companion).is_empty(),
        "rien n'a été recréé"
    );
}

#[test]
fn the_active_companion_moves_on_and_the_last_one_leaves_an_empty_state() {
    let tmp = TempDir::new("del-active");
    let repo = repo(&tmp);
    let secrets = InMemorySecretStore::new();
    let a = repo.create_companion(None).unwrap();
    let b = repo.create_companion(None).unwrap();
    repo.set_active(&a).unwrap();
    repo.delete_companion(&a, &secrets).unwrap();
    assert_eq!(
        repo.active_companion().unwrap().as_deref(),
        Some(b.as_str())
    );
    repo.delete_companion(&b, &secrets).unwrap();
    assert_eq!(repo.active_companion().unwrap(), None);
    assert!(repo.list_companions().unwrap().is_empty());
    let created = repo.create_companion(None).unwrap();
    assert_eq!(
        repo.active_companion().unwrap().as_deref(),
        Some(created.as_str())
    );
}

#[test]
fn a_trash_move_failure_leaves_the_deletion_pending_and_it_is_finished_later() {
    let tmp = TempDir::new("del-trashfail");
    let repo = repo(&tmp);
    let secrets = InMemorySecretStore::new();
    let fx = populate(&repo, &secrets);
    fs::write(tmp.root().join("trash"), "un fichier à la place du dossier").unwrap(); // la corbeille ne peut pas être créée
    let report = repo.delete_companion(&fx.companion, &secrets).unwrap();
    assert_eq!(report.warnings, ["trash_move_failed"]);
    assert!(
        repo.list_companions().unwrap().is_empty(),
        "logiquement supprimé dès l'engagement"
    );
    assert_eq!(
        repo.read_companion(&fx.companion).unwrap_err(),
        StoreError::NotFound
    );
    assert!(
        !scan_for_id(&tmp.root(), &fx.companion).is_empty(),
        "les fichiers sont encore là en attendant"
    );
    fs::remove_file(tmp.root().join("trash")).unwrap();
    let recovered = repo.recover_pending(&secrets).unwrap();
    assert!(recovered.warnings.is_empty(), "{recovered:?}");
    assert!(scan_for_id(&tmp.root(), &fx.companion).is_empty());
    assert!(secrets.names().is_empty());
}

#[test]
fn write_residues_are_swept_with_the_companion() {
    let tmp = TempDir::new("del-residue");
    let repo = repo(&tmp);
    let secrets = InMemorySecretStore::new();
    let fx = populate(&repo, &secrets);
    fs::write(
        tmp.root().join(format!("{}.json.tmp", fx.companion)),
        "reste d'une écriture interrompue",
    )
    .unwrap();
    fs::write(
        tmp.root().join(format!("{}.json.bak", fx.companion)),
        "ancienne copie",
    )
    .unwrap();
    repo.delete_companion(&fx.companion, &secrets).unwrap();
    assert!(
        scan_for_id(&tmp.root(), &fx.companion).is_empty(),
        "{:?}",
        file_names(&tmp.root())
    );
}

#[test]
fn delete_all_wipes_every_companion_provider_and_key() {
    let tmp = TempDir::new("del-everything");
    let repo = repo(&tmp);
    let secrets = InMemorySecretStore::new();
    let fx = populate(&repo, &secrets);
    let other = repo.create_companion(Some(profile("Sol"))).unwrap();
    repo.create_conversation(&other, 3).unwrap();
    let unbound = repo
        .save_provider(provider_input("Ollama", "http://localhost:11434/v1"))
        .unwrap();
    secrets.set(&secret_name(&unbound.id), "autre-cle").unwrap();
    assert_eq!(secrets.names().len(), 2);

    let report = repo.delete_all(&secrets).unwrap();
    assert!(report.warnings.is_empty(), "{report:?}");
    assert_eq!(report.secrets_removed, 2);
    assert!(
        secrets.names().is_empty(),
        "aucune clé Companion ne subsiste"
    );
    assert!(
        !tmp.root().exists() || file_names(&tmp.root()).is_empty(),
        "{:?}",
        file_names(&tmp.root())
    );
    for id in [&fx.companion, &other, &fx.provider, &unbound.id] {
        assert!(scan_for_id(&tmp.root(), id).is_empty());
    }
    assert!(repo.list_companions().unwrap().is_empty());
    assert!(repo.list_providers().unwrap().is_empty());
    repo.create_companion(None).unwrap(); // repart de zéro
}

#[test]
fn delete_all_with_a_failing_secret_store_keeps_what_is_needed_to_retry() {
    let tmp = TempDir::new("del-everything-fail");
    let repo = repo(&tmp);
    let secrets = InMemorySecretStore::new();
    populate(&repo, &secrets);
    secrets.set_failing(true);
    let report = repo.delete_all(&secrets).unwrap();
    assert!(
        report.warnings.contains(&"secret_delete_failed".to_owned()),
        "{report:?}"
    );
    assert!(
        tmp.root().join("meta.json").exists(),
        "l'index reste pour retenter l'effacement de la clé"
    );
    secrets.set_failing(false);
    let recovered = repo.recover_pending(&secrets).unwrap();
    assert_eq!(recovered.secrets_removed, 1);
    assert!(secrets.names().is_empty());
    assert!(!fs::read_to_string(tmp.root().join("meta.json"))
        .unwrap()
        .contains("provider-"));
}

#[test]
fn a_corrupt_index_does_not_prevent_a_full_wipe() {
    let tmp = TempDir::new("del-everything-corrupt");
    let repo = repo(&tmp);
    let secrets = InMemorySecretStore::new();
    let fx = populate(&repo, &secrets);
    fs::write(tmp.root().join("meta.json"), "{ cassé").unwrap();
    let report = repo.delete_all(&secrets).unwrap();
    assert!(
        report.warnings.contains(&"meta_unreadable".to_owned()),
        "{report:?}"
    );
    assert!(scan_for_id(&tmp.root(), &fx.companion).is_empty());
    assert!(!tmp.root().join("conversations").exists());
}
