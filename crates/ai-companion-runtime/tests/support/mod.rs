#![allow(dead_code)]
//! Faux serveur HTTP local (sans dépendance) et faux fournisseur pour tester sans clé réelle.

use ai_companion_core::{
    conversation::{FailureKind, Message, MessageStatus, Role},
    wire_openai::{build_chat_request, ChatRequest},
};
use ai_companion_runtime::{ChatProvider, ProviderError, ProviderFactory, Secret};
use ai_companion_store::ProviderProfile;
use std::{
    collections::{HashMap, VecDeque},
    net::SocketAddr,
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
};

#[derive(Clone, Debug)]
pub enum Behavior {
    Respond {
        status: u16,
        headers: Vec<(String, String)>,
        body: String,
    },
    /// Accepte, lit la requête, ne répond jamais.
    Silent,
    /// Envoie l'en-tête d'une réponse 200, puis se tait.
    HeadersThenSilence,
    /// Envoie le corps octet par octet, lentement.
    Drip { interval: Duration },
}

#[derive(Clone, Debug)]
pub struct Recorded {
    pub request_line: String,
    pub headers: HashMap<String, String>,
    pub body: String,
}

pub struct FakeServer {
    pub addr: SocketAddr,
    pub requests: Arc<Mutex<Vec<Recorded>>>,
    pub accepted: Arc<AtomicUsize>,
    pub closed: Arc<AtomicUsize>,
    task: tokio::task::JoinHandle<()>,
}

pub fn ok_body(text: &str) -> String {
    serde_json::json!({ "choices": [{ "message": { "content": text } }] }).to_string()
}

pub fn respond(status: u16, body: &str) -> Behavior {
    Behavior::Respond {
        status,
        headers: vec![],
        body: body.to_owned(),
    }
}

async fn read_request(stream: &mut TcpStream) -> Option<Recorded> {
    let mut buffer = Vec::new();
    let mut chunk = [0u8; 4096];
    let header_end = loop {
        if let Some(position) = buffer.windows(4).position(|w| w == b"\r\n\r\n") {
            break position + 4;
        }
        match stream.read(&mut chunk).await {
            Ok(0) | Err(_) => return None,
            Ok(n) => buffer.extend_from_slice(&chunk[..n]),
        }
    };
    let head = String::from_utf8_lossy(&buffer[..header_end]).into_owned();
    let mut lines = head.split("\r\n");
    let request_line = lines.next().unwrap_or_default().to_owned();
    let headers: HashMap<String, String> = lines
        .filter_map(|l| {
            l.split_once(':')
                .map(|(k, v)| (k.trim().to_ascii_lowercase(), v.trim().to_owned()))
        })
        .collect();
    let length: usize = headers
        .get("content-length")
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    while buffer.len() < header_end + length {
        match stream.read(&mut chunk).await {
            Ok(0) | Err(_) => break,
            Ok(n) => buffer.extend_from_slice(&chunk[..n]),
        }
    }
    let body = String::from_utf8_lossy(&buffer[header_end..]).into_owned();
    Some(Recorded {
        request_line,
        headers,
        body,
    })
}

/// Lit jusqu'à ce que le client ferme la connexion.
async fn wait_for_close(stream: &mut TcpStream) {
    let mut chunk = [0u8; 256];
    while let Ok(n) = stream.read(&mut chunk).await {
        if n == 0 {
            break;
        }
    }
}

impl FakeServer {
    pub async fn start(behavior: Behavior) -> FakeServer {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("port local");
        let addr = listener.local_addr().unwrap();
        let requests = Arc::new(Mutex::new(Vec::new()));
        let accepted = Arc::new(AtomicUsize::new(0));
        let closed = Arc::new(AtomicUsize::new(0));
        let (r, a, c) = (requests.clone(), accepted.clone(), closed.clone());
        let task = tokio::spawn(async move {
            loop {
                let Ok((mut stream, _)) = listener.accept().await else {
                    return;
                };
                a.fetch_add(1, Ordering::SeqCst);
                let (behavior, r, c) = (behavior.clone(), r.clone(), c.clone());
                tokio::spawn(async move {
                    if let Some(recorded) = read_request(&mut stream).await {
                        r.lock().unwrap().push(recorded);
                    }
                    match behavior {
                        Behavior::Respond {
                            status,
                            headers,
                            body,
                        } => {
                            let mut head = format!("HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n", body.len());
                            for (name, value) in headers {
                                head.push_str(&format!("{name}: {value}\r\n"));
                            }
                            let _ = stream
                                .write_all(format!("{head}\r\n{body}").as_bytes())
                                .await;
                            let _ = stream.shutdown().await;
                        }
                        Behavior::Silent => {
                            wait_for_close(&mut stream).await;
                            c.fetch_add(1, Ordering::SeqCst);
                        }
                        Behavior::HeadersThenSilence => {
                            let _ = stream
                                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 100000\r\n\r\n")
                                .await;
                            wait_for_close(&mut stream).await;
                            c.fetch_add(1, Ordering::SeqCst);
                        }
                        Behavior::Drip { interval } => {
                            let body = ok_body("goutte à goutte");
                            let _ = stream
                                .write_all(
                                    format!(
                                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n",
                                        body.len()
                                    )
                                    .as_bytes(),
                                )
                                .await;
                            for byte in body.bytes() {
                                tokio::time::sleep(interval).await;
                                if stream.write_all(&[byte]).await.is_err() {
                                    break;
                                }
                            }
                            wait_for_close(&mut stream).await;
                            c.fetch_add(1, Ordering::SeqCst);
                        }
                    }
                });
            }
        });
        FakeServer {
            addr,
            requests,
            accepted,
            closed,
            task,
        }
    }

    pub fn base_url(&self) -> String {
        format!("http://127.0.0.1:{}/v1", self.addr.port())
    }

    pub fn recorded(&self) -> Vec<Recorded> {
        self.requests.lock().unwrap().clone()
    }

    pub async fn wait_for(&self, what: impl Fn() -> bool, max: Duration) -> bool {
        let start = Instant::now();
        while !what() {
            if start.elapsed() > max {
                return false;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        true
    }

    pub async fn wait_request(&self, max: Duration) -> bool {
        self.wait_for(|| !self.requests.lock().unwrap().is_empty(), max)
            .await
    }

    pub async fn wait_closed(&self, max: Duration) -> bool {
        self.wait_for(|| self.closed.load(Ordering::SeqCst) >= 1, max)
            .await
    }
}

impl Drop for FakeServer {
    fn drop(&mut self) {
        self.task.abort();
    }
}

pub fn user_message(text: &str) -> Message {
    Message {
        id: "m".into(),
        role: Role::User,
        text: text.into(),
        created_at: 1,
        status: MessageStatus::Pending,
        failure: None,
    }
}

pub fn chat() -> ChatRequest {
    let message = user_message("Bonjour");
    build_chat_request("m", "SYS", &[&message])
}

// ---------------------------------------------------------------------------------------------------------------
// Faux fournisseur pour tester l'orchestration sans réseau.

#[derive(Clone, Debug)]
pub enum Script {
    Reply(String),
    Fail(ProviderError),
    /// Ne répond jamais (annulable seulement par abandon).
    Hang,
    Delay(Duration, String),
}

pub fn fail(kind: FailureKind) -> Script {
    Script::Fail(ProviderError::new(kind))
}

pub struct FakeProvider {
    script: Script,
    captured: Arc<Mutex<Vec<ChatRequest>>>,
}

impl ChatProvider for FakeProvider {
    async fn complete(&self, request: ChatRequest) -> Result<String, ProviderError> {
        self.captured.lock().unwrap().push(request);
        match self.script.clone() {
            Script::Reply(text) => Ok(text),
            Script::Fail(error) => Err(error),
            Script::Hang => std::future::pending().await,
            Script::Delay(delay, text) => {
                tokio::time::sleep(delay).await;
                Ok(text)
            }
        }
    }
}

pub struct FakeFactory {
    pub scripts: Mutex<VecDeque<Script>>,
    pub default: Mutex<Script>,
    pub captured: Arc<Mutex<Vec<ChatRequest>>>,
    pub keys: Mutex<Vec<Option<String>>>,
}

impl FakeFactory {
    pub fn new(default: Script) -> Self {
        Self {
            scripts: Mutex::new(VecDeque::new()),
            default: Mutex::new(default),
            captured: Arc::new(Mutex::new(Vec::new())),
            keys: Mutex::new(Vec::new()),
        }
    }

    pub fn push(&self, script: Script) {
        self.scripts.lock().unwrap().push_back(script);
    }

    pub fn set_default(&self, script: Script) {
        *self.default.lock().unwrap() = script;
    }

    pub fn requests(&self) -> Vec<ChatRequest> {
        self.captured.lock().unwrap().clone()
    }

    pub fn system_of(request: &ChatRequest) -> String {
        request.messages[0].content.clone()
    }
}

impl ProviderFactory for FakeFactory {
    type Provider = FakeProvider;

    fn build(
        &self,
        _profile: &ProviderProfile,
        api_key: Option<Secret>,
    ) -> Result<FakeProvider, ProviderError> {
        self.keys
            .lock()
            .unwrap()
            .push(api_key.map(|k| k.expose().to_owned()));
        let script = self
            .scripts
            .lock()
            .unwrap()
            .pop_front()
            .unwrap_or_else(|| self.default.lock().unwrap().clone());
        Ok(FakeProvider {
            script,
            captured: self.captured.clone(),
        })
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Aides communes aux tests d'orchestration.

use ai_companion_core::profile::{
    AffectionLevel, CompanionProfile, ConversationPrefs, Relationship, ReplyLength, SpeakingStyle,
    Trait,
};

pub fn profile(name: &str) -> CompanionProfile {
    CompanionProfile {
        name: name.into(),
        backstory: None,
        relationship: Relationship::Friend,
        traits: vec![Trait::Calm],
        affection: AffectionLevel::Low,
        style: SpeakingStyle::Warm,
        nicknames: vec![],
        interests: vec![],
        conversation: ConversationPrefs {
            reply_length: ReplyLength::Medium,
            use_emoji: false,
        },
    }
}

pub async fn wait_until(what: impl Fn() -> bool, max: Duration) -> bool {
    let start = Instant::now();
    while !what() {
        if start.elapsed() > max {
            return false;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    true
}
