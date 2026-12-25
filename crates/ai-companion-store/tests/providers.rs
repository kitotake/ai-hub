mod common;

use ai_companion_store::{
    consent_is_valid, secret_name, testing::TempDir, InMemorySecretStore, SecretStore, StoreError,
    MAX_PROVIDERS,
};
use common::*;

#[test]
fn the_first_provider_is_applied_to_existing_companions_and_new_ones() {
    let tmp = TempDir::new("firstprov");
    let repo = repo(&tmp);
    let a = repo.create_companion(None).unwrap();
    let b = repo.create_companion(None).unwrap();
    assert!(repo.provider_for(&a).unwrap().is_none());
    let first = repo
        .save_provider(provider_input("Ollama", "http://localhost:11434/v1"))
        .unwrap();
    assert_eq!(repo.provider_for(&a).unwrap().unwrap().id, first.id);
    assert_eq!(repo.provider_for(&b).unwrap().unwrap().id, first.id);
    let c = repo.create_companion(None).unwrap();
    assert_eq!(
        repo.provider_for(&c).unwrap().unwrap().id,
        first.id,
        "un nouveau compagnon reçoit l'unique profil"
    );
    let second = repo
        .save_provider(provider_input("OpenAI", "https://api.openai.com/v1"))
        .unwrap();
    assert_eq!(
        repo.provider_for(&a).unwrap().unwrap().id,
        first.id,
        "un second profil ne délie personne"
    );
    let d = repo.create_companion(None).unwrap();
    assert!(
        repo.provider_for(&d).unwrap().is_none(),
        "plusieurs profils : le choix est explicite"
    );
    repo.bind_provider(&d, Some(&second.id)).unwrap();
    assert_eq!(repo.provider_for(&d).unwrap().unwrap().id, second.id);
    repo.bind_provider(&d, None).unwrap();
    assert!(repo.provider_for(&d).unwrap().is_none());
}

#[test]
fn consent_is_tied_to_the_host_and_reset_when_it_changes() {
    let tmp = TempDir::new("consent");
    let repo = repo(&tmp);
    let profile = repo
        .save_provider(provider_input("OpenAI", "https://api.openai.com/v1"))
        .unwrap();
    assert!(!consent_is_valid(&profile), "aucun consentement par défaut");
    let granted = repo.grant_consent(&profile.id, 42).unwrap();
    assert!(consent_is_valid(&granted));
    assert_eq!(granted.consent.as_ref().unwrap().host, "api.openai.com");

    let mut edit = provider_input("OpenAI", "https://api.openai.com/v1/");
    edit.id = Some(profile.id.clone());
    edit.model = "autre-modele".into();
    let same_host = repo.save_provider(edit).unwrap();
    assert!(
        consent_is_valid(&same_host),
        "même hôte : le consentement reste"
    );

    let mut moved = provider_input("OpenAI", "https://evil.example.com/v1");
    moved.id = Some(profile.id.clone());
    let other_host = repo.save_provider(moved).unwrap();
    assert!(
        !consent_is_valid(&other_host),
        "autre hôte : consentement retiré"
    );
    assert!(repo.get_provider(&profile.id).unwrap().consent.is_none());

    repo.grant_consent(&profile.id, 43).unwrap();
    assert!(repo.revoke_consent(&profile.id).unwrap().consent.is_none());
}

#[test]
fn invalid_inputs_are_rejected_with_a_code() {
    let tmp = TempDir::new("invalidprov");
    let repo = repo(&tmp);
    let cases = [
        (provider_input("X", "http://example.com/v1"), "insecure_url"),
        (
            provider_input("X", "https://u:p@example.com"),
            "url_has_credentials",
        ),
        (provider_input("X", "ftp://example.com"), "invalid_url"),
        (
            provider_input(" ", "https://example.com/v1"),
            "invalid_label",
        ),
    ];
    for (input, code) in cases {
        assert_eq!(
            repo.save_provider(input).unwrap_err(),
            StoreError::Invalid(code.into()),
            "{code}"
        );
    }
    let mut bad_model = provider_input("X", "https://example.com/v1");
    bad_model.model = "deux mots".into();
    assert_eq!(
        repo.save_provider(bad_model).unwrap_err(),
        StoreError::Invalid("invalid_model".into())
    );
    assert!(repo.list_providers().unwrap().is_empty());
}

#[test]
fn the_number_of_providers_is_bounded() {
    let tmp = TempDir::new("provlimit");
    let repo = repo(&tmp);
    for i in 0..MAX_PROVIDERS {
        repo.save_provider(provider_input(&format!("P{i}"), "https://example.com/v1"))
            .unwrap();
    }
    assert_eq!(
        repo.save_provider(provider_input("Z", "https://example.com/v1"))
            .unwrap_err(),
        StoreError::Limit("providers")
    );
}

#[test]
fn deleting_a_provider_unbinds_companions_and_erases_its_key() {
    let tmp = TempDir::new("delprov");
    let repo = repo(&tmp);
    let secrets = InMemorySecretStore::new();
    let companion = repo.create_companion(None).unwrap();
    let provider = repo
        .save_provider(provider_input("OpenAI", "https://api.openai.com/v1"))
        .unwrap();
    secrets.set(&secret_name(&provider.id), "sk-test").unwrap();
    let warnings = repo.delete_provider(&provider.id, &secrets).unwrap();
    assert!(warnings.is_empty());
    assert!(secrets.names().is_empty());
    assert!(repo.provider_for(&companion).unwrap().is_none());
    assert!(repo.list_providers().unwrap().is_empty());
}

#[test]
fn a_secret_store_failure_is_kept_pending_and_retried_on_recovery() {
    let tmp = TempDir::new("provfail");
    let repo = repo(&tmp);
    let secrets = InMemorySecretStore::new();
    let provider = repo
        .save_provider(provider_input("OpenAI", "https://api.openai.com/v1"))
        .unwrap();
    secrets.set(&secret_name(&provider.id), "sk-test").unwrap();
    secrets.set_failing(true);
    let warnings = repo.delete_provider(&provider.id, &secrets).unwrap();
    assert_eq!(warnings, ["secret_delete_failed"]);
    secrets.set_failing(false);
    assert_eq!(
        secrets.names().len(),
        1,
        "la clé est encore là, mais le profil est supprimé"
    );
    let report = repo.recover_pending(&secrets).unwrap();
    assert_eq!(report.secrets_removed, 1);
    assert!(
        secrets.names().is_empty(),
        "la reprise efface la clé restée en échec"
    );
}
