//! De bout en bout : le moteur d'envoi avec le vrai client HTTP contre de faux serveurs locaux (sans clé réelle).

mod support;

use ai_companion_core::{
    conversation::{FailureKind, MessageStatus, Role},
    profile::AgeStatus,
};
use ai_companion_runtime::{
    reply::Input, CancelOutcome, Inflight, OpenAiFactory, OutcomeStatus, ReplyEngine, SendRequest,
};
use ai_companion_store::{
    new_id, scan_for_id, secret_name, testing::TempDir, InMemorySecretStore, ProviderInput,
    Repository, SecretStore,
};
use std::{
    sync::Arc,
    time::{Duration, Instant},
};
use support::*;

struct World {
    tmp: TempDir,
    repo: Arc<Repository>,
    secrets: Arc<InMemorySecretStore>,
    engine: Arc<ReplyEngine<OpenAiFactory>>,
    companion: String,
}

fn world(server: &FakeServer, factory: OpenAiFactory, key: Option<&str>) -> World {
    let tmp = TempDir::new("engine-http");
    let repo = Arc::new(Repository::new(tmp.root()));
    let secrets = Arc::new(InMemorySecretStore::new());
    let companion = repo.create_companion(Some(profile("Luna"))).unwrap();
    let provider = repo
        .save_provider(ProviderInput {
            id: None,
            label: "Local".into(),
            base_url: server.base_url(),
            model: "llama3.2".into(),
        })
        .unwrap();
    repo.grant_consent(&provider.id, 1).unwrap();
    if let Some(key) = key {
        secrets.set(&secret_name(&provider.id), key).unwrap();
    }
    let engine = Arc::new(ReplyEngine::new(
        repo.clone(),
        secrets.clone(),
        Arc::new(Inflight::new()),
        Arc::new(factory),
    ));
    World {
        tmp,
        repo,
        secrets,
        engine,
        companion,
    }
}

fn req(w: &World, text: &str) -> SendRequest {
    SendRequest {
        request_id: new_id(),
        companion_id: w.companion.clone(),
        conversation_id: None,
        input: Input::New(text.into()),
        age: AgeStatus::Unknown,
        voice: false,
    }
}

#[tokio::test]
async fn a_real_http_exchange_with_a_local_provider_and_no_key() {
    let server = FakeServer::start(respond(200, &ok_body("Bonjour depuis Ollama"))).await;
    let w = world(&server, OpenAiFactory::default(), None);
    let outcome = w.engine.send(req(&w, "Salut")).await.unwrap();
    assert_eq!(outcome.status, OutcomeStatus::Answered);
    assert_eq!(
        outcome.conversation.messages[1].text,
        "Bonjour depuis Ollama"
    );
    let recorded = &server.recorded()[0];
    assert_eq!(recorded.request_line, "POST /v1/chat/completions HTTP/1.1");
    assert!(
        !recorded.headers.contains_key("authorization"),
        "Ollama : pas de clé"
    );
    let body: serde_json::Value = serde_json::from_str(&recorded.body).unwrap();
    assert_eq!(body["model"], "llama3.2");
    assert_eq!(body["messages"][0]["role"], "system");
    assert_eq!(
        body["messages"].as_array().unwrap().last().unwrap()["content"],
        "Salut"
    );
}

#[tokio::test]
async fn cancelling_an_unresponsive_provider_closes_the_socket_and_frees_the_companion() {
    let server = FakeServer::start(Behavior::Silent).await; // délais par défaut : 120 s
    let w = world(&server, OpenAiFactory::default(), Some("sk-test-key"));
    let request = req(&w, "Il y a quelqu'un ?");
    let id = request.request_id.clone();
    let engine = w.engine.clone();
    let handle = tokio::spawn(async move { engine.send(request).await });
    assert!(
        server.wait_request(Duration::from_secs(3)).await,
        "la requête est partie"
    );
    assert!(w.engine.inflight().is_busy(&w.companion));

    let start = Instant::now();
    assert_eq!(w.engine.cancel(&id).await, CancelOutcome::Cancelled);
    assert!(
        start.elapsed() < Duration::from_secs(1),
        "annulation lente : {:?}",
        start.elapsed()
    );
    let outcome = handle.await.unwrap().unwrap();
    assert_eq!(outcome.status, OutcomeStatus::Cancelled);
    assert!(
        server.wait_closed(Duration::from_secs(1)).await,
        "le serveur voit la connexion fermée"
    );

    let messages = &outcome.conversation.messages;
    assert_eq!(messages.len(), 1);
    assert_eq!(messages[0].status, MessageStatus::Cancelled);
    assert!(w.engine.inflight().is_empty());
    // Le compagnon est libre : un nouvel envoi est accepté tout de suite (la réponse, elle, n'arrive pas : on l'annule).
    let next = req(&w, "Et maintenant ?");
    let next_id = next.request_id.clone();
    let engine = w.engine.clone();
    let handle = tokio::spawn(async move { engine.send(next).await });
    assert!(
        wait_until(
            || w.engine.inflight().contains(&next_id),
            Duration::from_secs(3)
        )
        .await
    );
    w.engine.cancel(&next_id).await;
    assert_eq!(
        handle.await.unwrap().unwrap().status,
        OutcomeStatus::Cancelled
    );
}

#[tokio::test]
async fn a_silent_provider_ends_in_a_recorded_timeout() {
    let server = FakeServer::start(Behavior::Silent).await;
    let factory = OpenAiFactory {
        connect_timeout: Duration::from_secs(2),
        request_timeout: Duration::from_millis(300),
    };
    let w = world(&server, factory, None);
    let start = Instant::now();
    let outcome = w.engine.send(req(&w, "Allô")).await.unwrap();
    assert!(
        start.elapsed() < Duration::from_secs(3),
        "{:?}",
        start.elapsed()
    );
    assert!(
        matches!(
            outcome.status,
            OutcomeStatus::Failed {
                kind: FailureKind::Timeout,
                ..
            }
        ),
        "{:?}",
        outcome.status
    );
    assert_eq!(
        outcome.conversation.messages[0].status,
        MessageStatus::Failed
    );
    assert_eq!(
        outcome.conversation.messages[0].failure,
        Some(FailureKind::Timeout)
    );
    assert!(w.engine.inflight().is_empty());
    assert!(server.wait_closed(Duration::from_secs(2)).await);
}

#[tokio::test]
async fn cancel_all_stops_the_request_and_closes_the_socket() {
    // Ce que fait la fermeture de la fenêtre Companion ou le rechargement de sa page.
    let server = FakeServer::start(Behavior::HeadersThenSilence).await;
    let w = world(&server, OpenAiFactory::default(), None);
    let request = req(&w, "bonjour");
    let engine = w.engine.clone();
    let handle = tokio::spawn(async move { engine.send(request).await });
    assert!(server.wait_request(Duration::from_secs(3)).await);
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(w.engine.inflight().cancel_all(), 1);
    assert_eq!(
        handle.await.unwrap().unwrap().status,
        OutcomeStatus::Cancelled
    );
    assert!(server.wait_closed(Duration::from_secs(1)).await);
    assert!(w.engine.inflight().is_empty());
}

#[tokio::test]
async fn deleting_a_companion_cancels_its_request_and_leaves_no_trace() {
    let server = FakeServer::start(Behavior::Silent).await;
    let w = world(&server, OpenAiFactory::default(), Some("sk-test-key"));
    let request = req(&w, "bonjour");
    let engine = w.engine.clone();
    let handle = tokio::spawn(async move { engine.send(request).await });
    assert!(server.wait_request(Duration::from_secs(3)).await);

    assert_eq!(w.engine.cancel_companion(&w.companion).await, 1);
    let outcome = handle.await.unwrap().unwrap();
    assert_eq!(outcome.status, OutcomeStatus::Cancelled);
    assert!(server.wait_closed(Duration::from_secs(1)).await);
    let report = w.repo.delete_companion(&w.companion, &*w.secrets).unwrap();
    assert!(
        report.warnings.is_empty() && report.residual.is_empty(),
        "{report:?}"
    );
    assert!(scan_for_id(&w.tmp.root(), &w.companion).is_empty());
    assert!(w.secrets.names().is_empty());
    assert!(outcome
        .conversation
        .messages
        .iter()
        .all(|m| m.role == Role::User));
}
