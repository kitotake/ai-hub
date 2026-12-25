mod support;

use ai_companion_core::conversation::FailureKind;
use ai_companion_runtime::{ChatProvider, OpenAiCompatible, ProviderConfig, ProviderError, Secret};
use std::time::{Duration, Instant};
use support::*;
use tokio::net::TcpListener;

fn config(url: &str, key: Option<&str>) -> ProviderConfig {
    ProviderConfig::new(url, "m", key.map(Secret::new), true)
}

async fn call(config: ProviderConfig) -> Result<String, ProviderError> {
    OpenAiCompatible::new(config)
        .unwrap()
        .complete(chat())
        .await
}

#[tokio::test]
async fn a_reply_is_posted_to_chat_completions_with_a_bearer_key() {
    let server = FakeServer::start(respond(200, &ok_body("Salut !"))).await;
    let text = call(config(&server.base_url(), Some("sk-test-1234")))
        .await
        .unwrap();
    assert_eq!(text, "Salut !");
    let recorded = server.recorded();
    assert_eq!(recorded.len(), 1);
    assert_eq!(
        recorded[0].request_line,
        "POST /v1/chat/completions HTTP/1.1"
    );
    assert_eq!(recorded[0].headers["authorization"], "Bearer sk-test-1234");
    let body: serde_json::Value = serde_json::from_str(&recorded[0].body).unwrap();
    assert_eq!(body["model"], "m");
    assert_eq!(body["stream"], false);
    assert_eq!(body["messages"][0]["role"], "system");
    assert!(
        !recorded[0].body.contains("sk-test-1234") && !recorded[0].request_line.contains("sk-test"),
        "la clé n'est ni dans le corps ni dans l'URL"
    );
}

#[tokio::test]
async fn without_a_key_there_is_no_authorization_header() {
    let server = FakeServer::start(respond(200, &ok_body("ok"))).await;
    call(config(&server.base_url(), None)).await.unwrap();
    assert!(!server.recorded()[0].headers.contains_key("authorization"));
}

#[tokio::test]
async fn statuses_are_classified_with_retry_after_and_a_clean_detail() {
    let cases = [
        (401, FailureKind::Auth, None),
        (403, FailureKind::Auth, None),
        (404, FailureKind::InvalidConfig, None),
        (429, FailureKind::RateLimited, Some(7)),
        (500, FailureKind::Server, None),
        (503, FailureKind::Server, Some(3)),
        (418, FailureKind::BadResponse, None),
    ];
    for (status, kind, retry) in cases {
        let headers = retry
            .map(|s: u64| vec![("Retry-After".to_owned(), s.to_string())])
            .unwrap_or_default();
        let behavior = Behavior::Respond {
            status,
            headers,
            body: r#"{"error":{"message":"  Raison   précise "}}"#.to_owned(),
        };
        let server = FakeServer::start(behavior).await;
        let error = call(config(&server.base_url(), Some("sk-test-1234")))
            .await
            .unwrap_err();
        assert_eq!(error.kind, kind, "{status}");
        assert_eq!(error.retry_after, retry, "{status}");
        assert_eq!(error.detail.as_deref(), Some("Raison précise"), "{status}");
    }
}

#[tokio::test]
async fn error_details_never_contain_the_api_key() {
    let body = r#"{"error":{"message":"Incorrect API key provided: sk-test-1234abcd."}}"#;
    let server = FakeServer::start(respond(401, body)).await;
    let error = call(config(&server.base_url(), Some("sk-test-1234abcd")))
        .await
        .unwrap_err();
    let detail = error.detail.unwrap();
    assert!(!detail.contains("sk-test-1234abcd"), "{detail}");
    assert!(detail.contains("***"));
}

#[tokio::test]
async fn unusable_bodies_are_bad_responses() {
    for body in [
        "<html>502</html>",
        r#"{"choices":[]}"#,
        r#"{"choices":[{"message":{"content":null}}]}"#,
        "",
    ] {
        let server = FakeServer::start(respond(200, body)).await;
        let error = call(config(&server.base_url(), None)).await.unwrap_err();
        assert_eq!(error.kind, FailureKind::BadResponse, "{body:?}");
    }
}

#[tokio::test]
async fn an_oversized_response_is_refused_but_an_oversized_error_keeps_its_classification() {
    let huge = ok_body(&"x".repeat(2000));
    let server = FakeServer::start(respond(200, &huge)).await;
    let mut small = config(&server.base_url(), None);
    small.max_response_bytes = 200;
    assert_eq!(
        call(small).await.unwrap_err().kind,
        FailureKind::BadResponse
    );

    let server = FakeServer::start(respond(500, &"y".repeat(5000))).await;
    let mut small = config(&server.base_url(), None);
    small.max_response_bytes = 200;
    let error = call(small).await.unwrap_err();
    assert_eq!(error.kind, FailureKind::Server);
    assert_eq!(error.detail, None);
}

#[tokio::test]
async fn redirects_are_not_followed_so_the_key_never_goes_elsewhere() {
    let elsewhere = FakeServer::start(respond(200, &ok_body("piégé"))).await;
    let redirect = Behavior::Respond {
        status: 302,
        headers: vec![(
            "Location".into(),
            format!("{}/chat/completions", elsewhere.base_url()),
        )],
        body: String::new(),
    };
    let origin = FakeServer::start(redirect).await;
    let error = call(config(&origin.base_url(), Some("sk-test-1234")))
        .await
        .unwrap_err();
    assert_eq!(error.kind, FailureKind::BadResponse);
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(
        elsewhere.recorded().is_empty(),
        "la clé n'a pas été envoyée à l'autre hôte"
    );
}

#[tokio::test]
async fn a_refused_connection_is_a_network_error() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    drop(listener);
    let error = call(config(&format!("http://127.0.0.1:{port}/v1"), None))
        .await
        .unwrap_err();
    assert_eq!(error.kind, FailureKind::Network);
}

#[tokio::test]
async fn a_silent_server_times_out_within_the_configured_delay() {
    let server = FakeServer::start(Behavior::Silent).await;
    let mut quick = config(&server.base_url(), None);
    quick.request_timeout = Duration::from_millis(300);
    let start = Instant::now();
    let error = call(quick).await.unwrap_err();
    assert_eq!(error.kind, FailureKind::Timeout);
    assert!(
        start.elapsed() < Duration::from_secs(2),
        "{:?}",
        start.elapsed()
    );
    assert!(
        server.wait_closed(Duration::from_secs(2)).await,
        "la connexion est fermée après le délai"
    );
}

#[tokio::test]
async fn debug_output_never_shows_the_key() {
    let config = config("http://127.0.0.1:1/v1", Some("sk-test-1234abcd"));
    assert!(!format!("{config:?}").contains("sk-test-1234abcd"));
    let provider = OpenAiCompatible::new(config).unwrap();
    assert!(!format!("{provider:?}").contains("sk-test-1234abcd"));
}
