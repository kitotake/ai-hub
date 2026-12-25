mod support;

use ai_companion_runtime::{ChatProvider, OpenAiCompatible, ProviderConfig};
use std::{
    sync::Arc,
    time::{Duration, Instant},
};
use support::*;

/// B1 + B2 : annuler une requête que le fournisseur ne termine jamais rend la main vite, et le serveur voit la
/// connexion se fermer (preuve que l'annulation est réelle, pas seulement un masquage dans l'interface).
async fn assert_cancel_closes_the_connection(behavior: Behavior) {
    let server = FakeServer::start(behavior).await;
    // Délais par défaut (120 s) : seul l'abandon explicite peut terminer cet appel dans le temps du test.
    let provider = Arc::new(
        OpenAiCompatible::new(ProviderConfig::new(server.base_url(), "m", None, true)).unwrap(),
    );
    let task = tokio::spawn({
        let provider = provider.clone();
        async move { provider.complete(chat()).await }
    });
    assert!(
        server.wait_request(Duration::from_secs(3)).await,
        "la requête est partie"
    );
    tokio::time::sleep(Duration::from_millis(150)).await; // le client attend maintenant la réponse

    let start = Instant::now();
    task.abort();
    assert!(task.await.unwrap_err().is_cancelled());
    assert!(
        start.elapsed() < Duration::from_secs(1),
        "annulation lente : {:?}",
        start.elapsed()
    );
    assert!(
        server.wait_closed(Duration::from_secs(1)).await,
        "le serveur doit voir la connexion fermée"
    );
}

#[tokio::test]
async fn cancelling_a_server_that_never_answers_closes_the_connection() {
    assert_cancel_closes_the_connection(Behavior::Silent).await;
}

#[tokio::test]
async fn cancelling_after_the_headers_closes_the_connection() {
    assert_cancel_closes_the_connection(Behavior::HeadersThenSilence).await;
}

#[tokio::test]
async fn cancelling_a_response_that_drips_closes_the_connection() {
    assert_cancel_closes_the_connection(Behavior::Drip {
        interval: Duration::from_millis(40),
    })
    .await;
}
