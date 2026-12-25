mod support;

use ai_companion_core::{
    conversation::{FailureKind, MessageStatus, Role},
    memory::{MemoryKind, MemoryStore},
    profile::AgeStatus,
};
use ai_companion_runtime::{
    reply::Input, CancelOutcome, Inflight, OutcomeStatus, ReplyEngine, SendError, SendRequest,
};
use ai_companion_store::{
    new_id, scan_for_id, secret_name, testing::TempDir, InMemorySecretStore, ProviderInput,
    ProviderProfile, Repository, SecretStore,
};
use std::{sync::Arc, time::Duration};
use support::*;

struct World {
    tmp: TempDir,
    repo: Arc<Repository>,
    secrets: Arc<InMemorySecretStore>,
    factory: Arc<FakeFactory>,
    engine: Arc<ReplyEngine<FakeFactory>>,
    companion: String,
    provider: ProviderProfile,
}

fn world(default: Script) -> World {
    let tmp = TempDir::new("reply");
    let repo = Arc::new(Repository::new(tmp.root()));
    let secrets = Arc::new(InMemorySecretStore::new());
    let companion = repo.create_companion(Some(profile("Luna"))).unwrap();
    let provider = repo
        .save_provider(ProviderInput {
            id: None,
            label: "Test".into(),
            base_url: "https://api.example.com/v1".into(),
            model: "gpt-test".into(),
        })
        .unwrap();
    let provider = repo.grant_consent(&provider.id, 1).unwrap();
    secrets
        .set(&secret_name(&provider.id), "sk-test-key")
        .unwrap();
    let factory = Arc::new(FakeFactory::new(default));
    let engine = Arc::new(ReplyEngine::new(
        repo.clone(),
        secrets.clone(),
        Arc::new(Inflight::new()),
        factory.clone(),
    ));
    World {
        tmp,
        repo,
        secrets,
        factory,
        engine,
        companion,
        provider,
    }
}

fn req(w: &World, text: &str) -> SendRequest {
    req_for(&w.companion, text)
}

fn req_for(companion: &str, text: &str) -> SendRequest {
    SendRequest {
        request_id: new_id(),
        companion_id: companion.to_owned(),
        conversation_id: None,
        input: Input::New(text.into()),
        age: AgeStatus::Unknown,
        voice: false,
    }
}

fn set_memory(w: &World, f: impl FnOnce(&mut MemoryStore)) {
    w.repo
        .update_companion(&w.companion, |d| {
            let mut store = MemoryStore::from_state(d.memory.clone()).unwrap();
            f(&mut store);
            d.memory = store.to_state();
            Ok(())
        })
        .unwrap();
}

fn last_system(w: &World) -> String {
    FakeFactory::system_of(
        w.factory
            .requests()
            .last()
            .expect("une requête a été envoyée"),
    )
}

#[tokio::test]
async fn a_normal_exchange_is_stored_and_the_request_is_system_prompt_then_context() {
    let w = world(Script::Reply("Salut !".into()));
    let outcome = w.engine.send(req(&w, "Bonjour\nça va ?")).await.unwrap();
    assert_eq!(outcome.status, OutcomeStatus::Answered);
    let c = outcome.conversation;
    assert_eq!(c.title.as_deref(), Some("Bonjour"));
    assert_eq!(c.messages.len(), 2);
    assert_eq!(
        (c.messages[0].role, c.messages[0].status),
        (Role::User, MessageStatus::Answered)
    );
    assert_eq!(
        (c.messages[1].role, c.messages[1].text.as_str()),
        (Role::Companion, "Salut !")
    );
    assert_eq!(
        w.repo
            .get_conversation(&w.companion, &c.id)
            .unwrap()
            .messages
            .len(),
        2,
        "relu sur le disque"
    );

    let request = &w.factory.requests()[0];
    assert_eq!(request.model, "gpt-test");
    assert_eq!(request.messages[0].role, "system");
    assert!(request.messages[0].content.contains("Luna"));
    let last = request.messages.last().unwrap();
    assert_eq!(
        (last.role, last.content.as_str()),
        ("user", "Bonjour\nça va ?")
    );
    assert_eq!(
        w.factory.keys.lock().unwrap().last().unwrap().as_deref(),
        Some("sk-test-key")
    );
    assert!(
        !serde_json::to_string(request)
            .unwrap()
            .contains("sk-test-key"),
        "la clé ne figure pas dans la requête"
    );
    assert!(w.engine.inflight().is_empty());
}

#[tokio::test]
async fn memories_are_injected_only_when_the_memory_is_enabled_and_allowed() {
    let w = world(Script::Reply("ok".into()));
    let memory_id = new_id();
    set_memory(&w, |s| {
        s.set_enabled(true);
        s.remember(&memory_id, MemoryKind::Preference, "aime le thé vert", 1)
            .unwrap();
    });
    w.engine.send(req(&w, "un")).await.unwrap();
    assert!(
        last_system(&w).contains("aime le thé vert"),
        "activée : injectée"
    );

    set_memory(&w, |s| s.set_enabled(false));
    w.engine.send(req(&w, "deux")).await.unwrap();
    assert!(
        !last_system(&w).contains("aime le thé vert"),
        "désactivée : jamais injectée"
    );

    set_memory(&w, |s| {
        s.set_enabled(true);
        s.set_kind_allowed(MemoryKind::Preference, false);
    });
    w.engine.send(req(&w, "trois")).await.unwrap();
    assert!(
        !last_system(&w).contains("aime le thé vert"),
        "catégorie non autorisée : jamais injectée"
    );

    set_memory(&w, |s| {
        s.set_kind_allowed(MemoryKind::Preference, true);
        s.delete(&memory_id).unwrap();
    });
    w.engine.send(req(&w, "quatre")).await.unwrap();
    assert!(
        !last_system(&w).contains("aime le thé vert"),
        "souvenir supprimé : absent de la requête suivante"
    );
}

#[tokio::test]
async fn the_system_prompt_and_the_memories_are_never_written_to_the_history() {
    let w = world(Script::Reply("D'accord".into()));
    set_memory(&w, |s| {
        s.set_enabled(true);
        s.remember(
            &new_id(),
            MemoryKind::Preference,
            "souvenir-confidentiel",
            1,
        )
        .unwrap();
    });
    let outcome = w.engine.send(req(&w, "Bonjour")).await.unwrap();
    assert!(last_system(&w).contains("souvenir-confidentiel"));
    let dir = w.tmp.root().join("conversations");
    for (name, bytes) in walk(&dir) {
        let text = String::from_utf8_lossy(&bytes);
        assert!(!text.contains("souvenir-confidentiel"), "{name}");
        assert!(
            !text.contains("Tu es"),
            "{name} : la consigne système n'est pas enregistrée"
        );
    }
    assert_eq!(outcome.conversation.messages.len(), 2);
}

fn walk(dir: &std::path::Path) -> Vec<(String, Vec<u8>)> {
    let mut out = Vec::new();
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                out.extend(walk(&path));
            } else {
                out.push((path.display().to_string(), std::fs::read(&path).unwrap()));
            }
        }
    }
    out
}

#[tokio::test]
async fn two_companions_never_share_memory_or_history() {
    let w = world(Script::Reply("ok".into()));
    let other = w.repo.create_companion(Some(profile("Sol"))).unwrap();
    set_memory(&w, |s| {
        s.set_enabled(true);
        s.remember(&new_id(), MemoryKind::Preference, "secret-de-luna", 1)
            .unwrap();
    });
    w.engine.send(req(&w, "message-de-luna")).await.unwrap();
    w.engine.send(req_for(&other, "bonjour Sol")).await.unwrap();
    let request = w.factory.requests().last().unwrap().clone();
    let everything = serde_json::to_string(&request).unwrap();
    assert!(everything.contains("Sol") && !everything.contains("Luna"));
    assert!(!everything.contains("secret-de-luna") && !everything.contains("message-de-luna"));
    assert_eq!(w.repo.list_conversations(&other).unwrap().len(), 1);
}

#[tokio::test]
async fn pre_flight_refusals_write_nothing() {
    let w = world(Script::Reply("ok".into()));
    let blank = w.repo.create_companion(None).unwrap(); // pas de profil
    let unbound = w.repo.create_companion(Some(profile("Libre"))).unwrap();
    w.repo.bind_provider(&unbound, None).unwrap();

    assert_eq!(
        w.engine.send(req_for(&blank, "x")).await.unwrap_err(),
        SendError::NoProfile
    );
    assert_eq!(
        w.engine.send(req_for(&unbound, "x")).await.unwrap_err(),
        SendError::NoProvider
    );
    assert_eq!(
        w.engine.send(req(&w, "  \n ")).await.unwrap_err(),
        SendError::Invalid("empty_message".into())
    );
    assert_eq!(
        w.engine.send(req(&w, &"x".repeat(4001))).await.unwrap_err(),
        SendError::Invalid("message_too_long".into())
    );
    assert_eq!(
        w.engine
            .send(req_for("00000000-0000-4000-8000-0000000000ab", "x"))
            .await
            .unwrap_err(),
        SendError::NotFound
    );
    assert_eq!(
        w.engine.send(req_for("../x", "x")).await.unwrap_err(),
        SendError::InvalidRequest
    );
    w.repo.revoke_consent(&w.provider.id).unwrap();
    assert_eq!(
        w.engine.send(req(&w, "x")).await.unwrap_err(),
        SendError::NoConsent
    );

    for id in [&w.companion, &blank, &unbound] {
        assert!(
            w.repo.list_conversations(id).unwrap().is_empty(),
            "rien n'est écrit : le texte reste dans la zone de saisie"
        );
    }
    assert!(w.factory.requests().is_empty() && w.engine.inflight().is_empty());
}

#[tokio::test]
async fn consent_does_not_follow_the_provider_to_another_host() {
    let w = world(Script::Reply("ok".into()));
    w.engine.send(req(&w, "avant")).await.unwrap();
    w.repo
        .save_provider(ProviderInput {
            id: Some(w.provider.id.clone()),
            label: "Test".into(),
            base_url: "https://autre-hote.example.org/v1".into(),
            model: "gpt-test".into(),
        })
        .unwrap();
    assert_eq!(
        w.engine.send(req(&w, "après")).await.unwrap_err(),
        SendError::NoConsent
    );
}

#[tokio::test]
async fn a_provider_failure_is_stored_and_retry_does_not_duplicate_the_message() {
    let w = world(Script::Reply("enfin".into()));
    w.factory.push(fail(FailureKind::Auth));
    let first = w.engine.send(req(&w, "Allô ?")).await.unwrap();
    assert!(
        matches!(
            first.status,
            OutcomeStatus::Failed {
                kind: FailureKind::Auth,
                ..
            }
        ),
        "{:?}",
        first.status
    );
    let conversation = first.conversation;
    assert_eq!(conversation.messages.len(), 1);
    assert_eq!(conversation.messages[0].status, MessageStatus::Failed);
    assert_eq!(conversation.messages[0].failure, Some(FailureKind::Auth));

    let retry = SendRequest {
        request_id: new_id(),
        companion_id: w.companion.clone(),
        conversation_id: Some(conversation.id.clone()),
        input: Input::Retry(conversation.messages[0].id.clone()),
        age: AgeStatus::Unknown,
        voice: false,
    };
    let second = w.engine.send(retry.clone()).await.unwrap();
    assert_eq!(second.status, OutcomeStatus::Answered);
    assert_eq!(
        second.conversation.messages.len(),
        2,
        "aucun doublon du message de l'utilisateur"
    );
    assert_eq!(
        second.conversation.messages[0].status,
        MessageStatus::Answered
    );

    let again = SendRequest {
        request_id: new_id(),
        ..retry
    };
    assert_eq!(
        w.engine.send(again).await.unwrap_err(),
        SendError::Invalid("not_retryable".into()),
        "un message répondu ne se renvoie pas"
    );
}

#[tokio::test]
async fn one_request_per_companion_and_cancel_frees_it() {
    let w = world(Script::Hang);
    let first = req(&w, "un");
    let first_id = first.request_id.clone();
    let engine = w.engine.clone();
    let handle = tokio::spawn(async move { engine.send(first).await });
    assert!(wait_until(|| !w.factory.requests().is_empty(), Duration::from_secs(3)).await);
    assert!(w.engine.inflight().is_busy(&w.companion));
    assert_eq!(
        w.engine.send(req(&w, "deux")).await.unwrap_err(),
        SendError::Busy
    );

    assert_eq!(w.engine.cancel(&first_id).await, CancelOutcome::Cancelled);
    let outcome = handle.await.unwrap().unwrap();
    assert_eq!(outcome.status, OutcomeStatus::Cancelled);
    let c = outcome.conversation;
    assert_eq!(c.messages.len(), 1, "aucune réponse écrite");
    assert_eq!(c.messages[0].status, MessageStatus::Cancelled);
    assert!(w.engine.inflight().is_empty());
    assert_eq!(
        w.engine.cancel(&first_id).await,
        CancelOutcome::AlreadyFinished,
        "idempotent"
    );

    w.factory.set_default(Script::Reply("de retour".into()));
    let next = w.engine.send(req(&w, "trois")).await.unwrap();
    assert_eq!(
        next.status,
        OutcomeStatus::Answered,
        "le compagnon est libre aussitôt"
    );
}

#[tokio::test]
async fn a_reply_and_a_cancel_never_produce_two_outcomes() {
    let w = world(Script::Reply("réponse".into()));
    let (mut answered, mut cancelled) = (0, 0);
    for i in 0..100u64 {
        w.factory.set_default(Script::Delay(
            Duration::from_millis(i % 4),
            "réponse".into(),
        ));
        let request = req(&w, "salut");
        let id = request.request_id.clone();
        let engine = w.engine.clone();
        let handle = tokio::spawn(async move { engine.send(request).await });
        tokio::time::sleep(Duration::from_millis((i * 7) % 5)).await;
        let cancel = w.engine.cancel(&id).await;
        let outcome = handle.await.unwrap().unwrap();
        let messages = &outcome.conversation.messages;
        match outcome.status {
            OutcomeStatus::Answered => {
                answered += 1;
                assert_eq!(
                    cancel,
                    CancelOutcome::AlreadyFinished,
                    "i={i} : engagée avant l'annulation"
                );
                assert_eq!(messages.len(), 2, "i={i}");
                assert_eq!(messages[0].status, MessageStatus::Answered);
            }
            OutcomeStatus::Cancelled => {
                cancelled += 1;
                assert_eq!(cancel, CancelOutcome::Cancelled, "i={i}");
                assert_eq!(
                    messages.len(),
                    1,
                    "i={i} : aucune réponse écrite après annulation"
                );
                assert_eq!(messages[0].status, MessageStatus::Cancelled);
            }
            other => panic!("i={i} : {other:?}"),
        }
        assert!(w.engine.inflight().is_empty(), "i={i}");
        w.repo.clear_history(&w.companion).unwrap();
    }
    assert!(answered + cancelled == 100, "{answered} + {cancelled}");
}

#[tokio::test]
async fn a_late_reply_after_the_companion_was_deleted_creates_nothing() {
    let w = world(Script::Delay(Duration::from_millis(200), "tardive".into()));
    let engine = w.engine.clone();
    let request = req(&w, "bonjour");
    let handle = tokio::spawn(async move { engine.send(request).await });
    assert!(wait_until(|| !w.factory.requests().is_empty(), Duration::from_secs(3)).await);
    w.repo.delete_companion(&w.companion, &*w.secrets).unwrap(); // sans annuler d'abord : le pire cas
    assert_eq!(handle.await.unwrap().unwrap_err(), SendError::Gone);
    assert!(
        scan_for_id(&w.tmp.root(), &w.companion).is_empty(),
        "{:?}",
        scan_for_id(&w.tmp.root(), &w.companion)
    );
    assert!(w.engine.inflight().is_empty());
}

#[tokio::test]
async fn deleting_after_cancelling_the_request_leaves_nothing_behind() {
    let w = world(Script::Hang);
    let engine = w.engine.clone();
    let request = req(&w, "bonjour");
    let handle = tokio::spawn(async move { engine.send(request).await });
    assert!(wait_until(|| !w.factory.requests().is_empty(), Duration::from_secs(3)).await);
    assert_eq!(w.engine.cancel_companion(&w.companion).await, 1);
    assert_eq!(
        handle.await.unwrap().unwrap().status,
        OutcomeStatus::Cancelled
    );
    let report = w.repo.delete_companion(&w.companion, &*w.secrets).unwrap();
    assert!(
        report.warnings.is_empty() && report.residual.is_empty(),
        "{report:?}"
    );
    assert!(scan_for_id(&w.tmp.root(), &w.companion).is_empty());
    assert!(
        w.secrets.names().is_empty(),
        "la clé du dernier compagnon est effacée avec lui"
    );
}

#[tokio::test]
async fn the_context_sent_to_the_provider_is_bounded() {
    let w = world(Script::Reply("ok".into()));
    let conversation = w.repo.create_conversation(&w.companion, 1).unwrap();
    for _ in 0..60 {
        w.repo
            .modify_conversation(&w.companion, &conversation.id, |c| {
                let id = new_id();
                c.push_user(&id, "question", 2)?;
                c.complete(&id, &new_id(), "réponse", 3)?;
                Ok(())
            })
            .unwrap();
    }
    let request = SendRequest {
        request_id: new_id(),
        companion_id: w.companion.clone(),
        conversation_id: Some(conversation.id),
        input: Input::New("la suite".into()),
        age: AgeStatus::Unknown,
        voice: false,
    };
    w.engine.send(request).await.unwrap();
    let sent = &w.factory.requests()[0].messages;
    assert!(
        sent.len() <= 41,
        "consigne + 40 messages au plus, reçu {}",
        sent.len()
    );
    assert_eq!(sent[0].role, "system");
    assert_eq!(sent[1].role, "user");
    assert_eq!(sent.last().unwrap().content, "la suite");
}

#[tokio::test]
async fn a_failing_secret_store_blocks_the_send_without_writing() {
    let w = world(Script::Reply("ok".into()));
    w.secrets.set_failing(true);
    assert_eq!(
        w.engine.send(req(&w, "x")).await.unwrap_err(),
        SendError::SecretStore
    );
    assert!(w.repo.list_conversations(&w.companion).unwrap().is_empty());
}

#[tokio::test]
async fn a_message_left_pending_by_a_crash_can_be_retried_without_duplicating_it() {
    let w = world(Script::Reply("de retour".into()));
    // Simule l'état laissé par un arrêt brutal : message envoyé, requête perdue.
    let conversation = w.repo.create_conversation(&w.companion, 1).unwrap();
    let message_id = new_id();
    w.repo
        .modify_conversation(&w.companion, &conversation.id, |c| {
            Ok(c.push_user(&message_id, "Tu es là ?", 2)?)
        })
        .unwrap();
    let retry = SendRequest {
        request_id: new_id(),
        companion_id: w.companion.clone(),
        conversation_id: Some(conversation.id),
        input: Input::Retry(message_id),
        age: AgeStatus::Unknown,
        voice: false,
    };
    let outcome = w.engine.send(retry).await.unwrap();
    assert_eq!(outcome.status, OutcomeStatus::Answered);
    assert_eq!(outcome.conversation.messages.len(), 2, "aucun doublon");
}
