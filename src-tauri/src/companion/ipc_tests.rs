//! Tests de bout en bout à travers la couche IPC de Tauri (runtime simulé) : les **vraies commandes** sont appelées
//! avec de **vrais arguments JSON** (camelCase, comme `src/companion/api.ts`), contre le vrai stockage, le vrai
//! moteur d'envoi et le vrai client HTTP, qui parle à un faux fournisseur local (sans clé, sans Internet).
//!
//! Ils prouvent que le chat, les personnalités, l'historique, la mémoire, l'annulation et la suppression
//! fonctionnent ensemble tels que la fenêtre les utilise. Lancer : `cargo test` dans `src-tauri` (hors CI : voir
//! `.github/workflows/ci.yml`). `open_companion_window` n'est pas testée ici : elle crée une vraie fenêtre.

use super::*;
use serde_json::{json, Value};
use std::{
    collections::VecDeque,
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    sync::atomic::{AtomicUsize, Ordering},
    thread,
};
use tauri::{
    ipc::{CallbackFn, InvokeBody},
    test::{get_ipc_response, mock_builder, mock_context, noop_assets, MockRuntime, INVOKE_KEY},
    webview::InvokeRequest,
    App, WebviewWindow, WebviewWindowBuilder,
};

// ---------------------------------------------------------------------------------------------------------------
// Faux fournisseur compatible OpenAI (std seulement).

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Reply,
    Silent,
}

struct FakeProvider {
    port: u16,
    bodies: Arc<Mutex<Vec<Value>>>,
    closed: Arc<AtomicUsize>,
    mode: Arc<Mutex<Mode>>,
    replies: Arc<Mutex<VecDeque<String>>>,
}

fn serve(mut stream: TcpStream, fake: &FakeProvider) {
    let mut buffer = Vec::new();
    let mut chunk = [0u8; 4096];
    let head_end = loop {
        if let Some(i) = buffer.windows(4).position(|w| w == b"\r\n\r\n") {
            break i + 4;
        }
        match stream.read(&mut chunk) {
            Ok(0) | Err(_) => return,
            Ok(n) => buffer.extend_from_slice(&chunk[..n]),
        }
    };
    let head = String::from_utf8_lossy(&buffer[..head_end]).to_ascii_lowercase();
    let length: usize = head
        .lines()
        .find_map(|l| {
            l.strip_prefix("content-length:")
                .map(|v| v.trim().parse().unwrap_or(0))
        })
        .unwrap_or(0);
    while buffer.len() < head_end + length {
        match stream.read(&mut chunk) {
            Ok(0) | Err(_) => break,
            Ok(n) => buffer.extend_from_slice(&chunk[..n]),
        }
    }
    let body: Value = serde_json::from_slice(&buffer[head_end..]).unwrap_or(Value::Null);
    fake.bodies.lock().unwrap().push(body);
    if *fake.mode.lock().unwrap() == Mode::Silent {
        // Ne répond jamais : attend que le client ferme la connexion (annulation réelle).
        while let Ok(n) = stream.read(&mut chunk) {
            if n == 0 {
                break;
            }
        }
        fake.closed.fetch_add(1, Ordering::SeqCst);
        return;
    }
    let text = fake
        .replies
        .lock()
        .unwrap()
        .pop_front()
        .unwrap_or_else(|| "Je t'écoute.".to_owned());
    let payload = json!({ "choices": [{ "message": { "content": text } }] }).to_string();
    let response = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{payload}", payload.len());
    let _ = stream.write_all(response.as_bytes());
}

fn start_provider() -> FakeProvider {
    let listener = TcpListener::bind("127.0.0.1:0").expect("port local");
    let fake = FakeProvider {
        port: listener.local_addr().unwrap().port(),
        bodies: Arc::new(Mutex::new(Vec::new())),
        closed: Arc::new(AtomicUsize::new(0)),
        mode: Arc::new(Mutex::new(Mode::Reply)),
        replies: Arc::new(Mutex::new(VecDeque::new())),
    };
    let shared = FakeProvider {
        port: fake.port,
        bodies: fake.bodies.clone(),
        closed: fake.closed.clone(),
        mode: fake.mode.clone(),
        replies: fake.replies.clone(),
    };
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let worker = FakeProvider {
                port: shared.port,
                bodies: shared.bodies.clone(),
                closed: shared.closed.clone(),
                mode: shared.mode.clone(),
                replies: shared.replies.clone(),
            };
            thread::spawn(move || serve(stream, &worker));
        }
    });
    fake
}

fn wait_for(what: impl Fn() -> bool) -> bool {
    for _ in 0..400 {
        if what() {
            return true;
        }
        thread::sleep(Duration::from_millis(5));
    }
    false
}

// ---------------------------------------------------------------------------------------------------------------
// Application simulée et appels IPC.

struct Harness {
    _app: App<MockRuntime>,
    window: WebviewWindow<MockRuntime>,
}

fn harness(dir: &std::path::Path) -> Harness {
    let app = mock_builder()
        .manage(CompanionRuntime::new(dir.to_path_buf()))
        .invoke_handler(tauri::generate_handler![
            list_companions,
            create_companion,
            set_active_companion,
            get_companion_state,
            save_companion_profile,
            set_companion_memory_enabled,
            set_companion_memory_kind_allowed,
            add_companion_memory,
            update_companion_memory,
            delete_companion_memory,
            clear_companion_memory,
            list_providers,
            save_provider,
            delete_provider,
            set_provider_key,
            clear_provider_key,
            bind_companion_provider,
            grant_provider_consent,
            revoke_provider_consent,
            test_provider_connection,
            list_conversations,
            get_conversation,
            create_conversation,
            delete_conversation,
            clear_conversation_history,
            send_companion_message,
            retry_companion_message,
            cancel_companion_reply,
            preview_companion_deletion,
            delete_companion,
            delete_all_companion_data
        ])
        .build(mock_context(noop_assets()))
        .expect("application simulée");
    let window = WebviewWindowBuilder::new(&app, "main", Default::default())
        .build()
        .expect("fenêtre simulée");
    Harness { _app: app, window }
}

fn call_on(window: &WebviewWindow<MockRuntime>, cmd: &str, args: Value) -> Result<Value, String> {
    // Origine locale de l'application (celle de la fenêtre Companion) : sans application manifest, les commandes
    // propres à l'application y sont autorisées.
    call_from(
        window,
        cmd,
        args,
        if cfg!(windows) {
            "http://tauri.localhost"
        } else {
            "tauri://localhost"
        },
    )
}

/// Appel avec l'origine de la page appelante : la fenêtre Companion est locale ; un site de fournisseur ne l'est pas.
fn call_from(
    window: &WebviewWindow<MockRuntime>,
    cmd: &str,
    args: Value,
    origin: &str,
) -> Result<Value, String> {
    let request = InvokeRequest {
        cmd: cmd.into(),
        callback: CallbackFn(0),
        error: CallbackFn(1),
        url: origin.parse().unwrap(),
        body: InvokeBody::Json(args),
        headers: Default::default(),
        invoke_key: INVOKE_KEY.to_string(),
    };
    match get_ipc_response(window, request) {
        Ok(body) => Ok(body.deserialize::<Value>().expect("réponse JSON")),
        Err(value) => Err(value
            .as_str()
            .map(str::to_owned)
            .unwrap_or_else(|| value.to_string())),
    }
}

impl Harness {
    fn call(&self, cmd: &str, args: Value) -> Result<Value, String> {
        call_on(&self.window, cmd, args)
    }

    fn ok(&self, cmd: &str, args: Value) -> Value {
        self.call(cmd, args)
            .unwrap_or_else(|e| panic!("{cmd} a échoué : {e}"))
    }
}

fn profile(name: &str, relationship: &str) -> Value {
    json!({
        "name": name, "backstory": null, "relationship": relationship, "traits": ["calm"], "affection": "low",
        "style": "warm", "nicknames": [], "interests": [],
        "conversation": { "reply_length": "medium", "use_emoji": false }
    })
}

fn send(h: &Harness, companion: &str, conversation: Option<&str>, text: &str) -> Value {
    h.ok(
        "send_companion_message",
        json!({ "requestId": new_id(), "companionId": companion, "conversationId": conversation, "text": text }),
    )
}

fn system_of(body: &Value) -> String {
    body["messages"][0]["content"]
        .as_str()
        .unwrap_or_default()
        .to_owned()
}

fn contents(body: &Value) -> Vec<String> {
    body["messages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["content"].as_str().unwrap_or_default().to_owned())
        .collect()
}

// ---------------------------------------------------------------------------------------------------------------

#[test]
fn the_chat_personalities_history_and_memory_work_together_through_the_real_commands() {
    let tmp = ai_companion_store::testing::TempDir::new("ipc");
    let fake = start_provider();
    let h = harness(tmp.path());

    // 1. Premier lancement : rien, et ce que l'âge inconnu autorise.
    let overview = h.ok("list_companions", json!({}));
    assert_eq!(overview["companions"], json!([]));
    assert_eq!(
        overview["allowed_relationships"],
        json!(["friend", "confidant", "neutral"])
    );
    assert_eq!(overview["max_affection"], "medium");
    assert_eq!(overview["secret_store"], cfg!(windows));

    // 2. Personnalités : les trois ouvertes se créent, les réservées aux adultes sont refusées (sans bypass).
    let friend = h
        .ok(
            "create_companion",
            json!({ "profile": profile("Amélie", "friend") }),
        )
        .as_str()
        .unwrap()
        .to_owned();
    let confidant = h
        .ok(
            "create_companion",
            json!({ "profile": profile("Camille", "confidant") }),
        )
        .as_str()
        .unwrap()
        .to_owned();
    let neutral = h
        .ok(
            "create_companion",
            json!({ "profile": profile("Noa", "neutral") }),
        )
        .as_str()
        .unwrap()
        .to_owned();
    for closed in ["affectionate", "romantic"] {
        assert_eq!(
            h.call(
                "create_companion",
                json!({ "profile": profile("X", closed) })
            )
            .unwrap_err(),
            "invalid: profile:requires_adult"
        );
    }
    let mut too_attached = profile("X", "friend");
    too_attached["affection"] = json!("high");
    assert_eq!(
        h.call("create_companion", json!({ "profile": too_attached }))
            .unwrap_err(),
        "invalid: profile:affection_too_high"
    );
    assert_eq!(
        h.call(
            "save_companion_profile",
            json!({ "companionId": friend, "profile": profile("Amélie", "affectionate") })
        )
        .unwrap_err(),
        "invalid: profile:requires_adult"
    );
    assert_eq!(
        h.ok("list_companions", json!({}))["companions"]
            .as_array()
            .unwrap()
            .len(),
        3,
        "les refus n'ont rien créé"
    );

    // 3. Fournisseur local (Ollama), consentement : rien ne part avant l'accord.
    let provider = h.ok("save_provider", json!({ "input": { "id": null, "label": "Ollama", "base_url": format!("http://127.0.0.1:{}/v1", fake.port), "model": "llama3.2" } }));
    assert_eq!(
        (
            provider["has_key"].clone(),
            provider["consent_valid"].clone()
        ),
        (json!(false), json!(false))
    );
    let provider_id = provider["id"].as_str().unwrap().to_owned();
    assert!(
        h.ok("list_companions", json!({}))["companions"]
            .as_array()
            .unwrap()
            .iter()
            .all(|c| c["provider_id"] == provider_id),
        "le premier fournisseur est appliqué à chacun"
    );
    assert_eq!(h.call("send_companion_message", json!({ "requestId": new_id(), "companionId": friend, "conversationId": null, "text": "Bonjour" })).unwrap_err(), "no_consent");
    assert!(
        fake.bodies.lock().unwrap().is_empty(),
        "aucune requête n'est partie sans consentement"
    );
    assert_eq!(
        h.ok(
            "grant_provider_consent",
            json!({ "providerId": provider_id })
        )["consent_valid"],
        true
    );

    // 4. Chaque personnalité parle à sa manière.
    for (id, marker, name) in [
        (&friend, "amitié", "Amélie"),
        (&confidant, "tu écoutes et tu soutiens", "Camille"),
        (&neutral, "sois efficace et sobre", "Noa"),
    ] {
        let result = send(&h, id, None, "Bonjour");
        assert_eq!(result["status"], "answered", "{name}");
        let system = system_of(fake.bodies.lock().unwrap().last().unwrap());
        assert!(
            system.contains(marker) && system.contains(name),
            "{name} : {system}"
        );
    }
    let systems: Vec<String> = fake.bodies.lock().unwrap().iter().map(system_of).collect();
    assert!(
        systems[0] != systems[1] && systems[1] != systems[2] && systems[0] != systems[2],
        "trois consignes distinctes"
    );
    assert!(
        !systems[1].contains("Amélie") && !systems[2].contains("Camille"),
        "aucune fuite d'un compagnon à l'autre"
    );

    // 5. Historique : une conversation continue, le contexte précédent est renvoyé.
    let conversations = h.ok("list_conversations", json!({ "companionId": friend }));
    assert_eq!(conversations.as_array().unwrap().len(), 1);
    let conversation_id = conversations[0]["id"].as_str().unwrap().to_owned();
    assert_eq!(conversations[0]["title"], "Bonjour");
    let second = send(
        &h,
        &friend,
        Some(&conversation_id),
        "Tu te souviens de moi ?",
    );
    assert_eq!(
        second["conversation"]["messages"].as_array().unwrap().len(),
        4
    );
    let last = contents(fake.bodies.lock().unwrap().last().unwrap());
    assert_eq!(
        &last[1..],
        ["Bonjour", "Je t'écoute.", "Tu te souviens de moi ?"],
        "le contexte contient l'échange précédent, dans l'ordre"
    );

    // 6. « Redémarrage » : une nouvelle application sur le même dossier retrouve tout.
    drop(h);
    let h = harness(tmp.path());
    let overview = h.ok("list_companions", json!({}));
    let names: Vec<String> = overview["companions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["name"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(names, ["Amélie", "Camille", "Noa"]);
    let reloaded = h.ok(
        "get_conversation",
        json!({ "companionId": friend, "conversationId": conversation_id }),
    );
    assert_eq!(reloaded["messages"].as_array().unwrap().len(), 4);
    assert_eq!(
        h.ok("list_providers", json!({}))[0]["consent_valid"],
        true,
        "le consentement survit au redémarrage"
    );
    let third = send(
        &h,
        &friend,
        Some(&conversation_id),
        "Et après le redémarrage ?",
    );
    assert_eq!(
        third["conversation"]["messages"].as_array().unwrap().len(),
        6
    );

    // 7. Mémoire : désactivée par défaut, injectée seulement quand elle est activée et autorisée.
    let memory = h.ok("get_companion_state", json!({ "companionId": friend }))["memory"].clone();
    assert_eq!(memory["settings"]["enabled"], false);
    assert!(
        h.call(
            "add_companion_memory",
            json!({ "companionId": friend, "kind": "preference", "text": "aime le thé vert" })
        )
        .is_err(),
        "désactivée : on n'ajoute pas"
    );
    h.ok(
        "set_companion_memory_enabled",
        json!({ "companionId": friend, "enabled": true }),
    );
    let items = h.ok(
        "add_companion_memory",
        json!({ "companionId": friend, "kind": "preference", "text": "aime le thé vert" }),
    );
    let memory_id = items[0]["id"].as_str().unwrap().to_owned();
    send(&h, &friend, Some(&conversation_id), "Je prends quoi ?");
    assert!(
        system_of(fake.bodies.lock().unwrap().last().unwrap()).contains("aime le thé vert"),
        "activée : injectée"
    );
    assert!(
        !system_of(fake.bodies.lock().unwrap().iter().rev().nth(1).unwrap()).contains("thé vert")
    );

    h.ok(
        "set_companion_memory_enabled",
        json!({ "companionId": friend, "enabled": false }),
    );
    send(&h, &friend, Some(&conversation_id), "Et maintenant ?");
    assert!(
        !system_of(fake.bodies.lock().unwrap().last().unwrap()).contains("thé vert"),
        "désactivée : jamais injectée"
    );

    h.ok(
        "set_companion_memory_enabled",
        json!({ "companionId": friend, "enabled": true }),
    );
    h.ok(
        "set_companion_memory_kind_allowed",
        json!({ "companionId": friend, "kind": "preference", "allowed": false }),
    );
    send(&h, &friend, Some(&conversation_id), "Catégorie fermée ?");
    assert!(
        !system_of(fake.bodies.lock().unwrap().last().unwrap()).contains("thé vert"),
        "catégorie non autorisée : jamais injectée"
    );

    h.ok(
        "set_companion_memory_kind_allowed",
        json!({ "companionId": friend, "kind": "preference", "allowed": true }),
    );
    h.ok(
        "update_companion_memory",
        json!({ "companionId": friend, "memoryId": memory_id, "text": "aime le café" }),
    );
    send(&h, &friend, Some(&conversation_id), "Modifié ?");
    let system = system_of(fake.bodies.lock().unwrap().last().unwrap());
    assert!(
        system.contains("aime le café") && !system.contains("thé vert"),
        "le souvenir modifié est celui qui part"
    );
    h.ok(
        "delete_companion_memory",
        json!({ "companionId": friend, "memoryId": memory_id }),
    );
    send(&h, &friend, Some(&conversation_id), "Supprimé ?");
    assert!(
        !system_of(fake.bodies.lock().unwrap().last().unwrap()).contains("café"),
        "souvenir supprimé : absent"
    );
    // Rien du prompt ni des souvenirs n'est dans l'historique.
    let stored = h.ok(
        "get_conversation",
        json!({ "companionId": friend, "conversationId": conversation_id }),
    );
    assert!(
        !stored.to_string().contains("aime le café") && !stored.to_string().contains("Tu es"),
        "la consigne système n'est jamais enregistrée"
    );

    // 8. Les identifiants piégés et inconnus sont refusés proprement.
    assert_eq!(
        h.call("get_companion_state", json!({ "companionId": "../x" }))
            .unwrap_err(),
        "invalid_id"
    );
    assert_eq!(
        h.call(
            "get_conversation",
            json!({ "companionId": friend, "conversationId": new_id() })
        )
        .unwrap_err(),
        "not_found"
    );
    assert_eq!(
        h.call("get_companion_state", json!({ "companionId": new_id() }))
            .unwrap_err(),
        "not_found"
    );

    // 9. Les clés d'API : refusées ici (pas de coffre Windows sous Linux), jamais renvoyées.
    if !cfg!(windows) {
        let refused = h
            .call(
                "set_provider_key",
                json!({ "providerId": provider_id, "key": "sk-secret" }),
            )
            .unwrap_err();
        assert!(refused.starts_with("secret_store"), "{refused}");
        assert!(!refused.contains("sk-secret"));
    }
    assert!(!h
        .ok("list_providers", json!({}))
        .to_string()
        .contains("sk-secret"));

    // 10. Suppression : aperçu, confirmation par le nom, rapport ; puis tout effacer.
    let preview = h.ok(
        "preview_companion_deletion",
        json!({ "companionId": friend }),
    );
    assert_eq!(
        (preview["name"].clone(), preview["conversations"].clone()),
        (json!("Amélie"), json!(1))
    );
    assert_eq!(
        preview["provider"]["secret_deleted"], false,
        "le fournisseur est partagé avec les deux autres"
    );
    assert_eq!(
        h.call(
            "delete_companion",
            json!({ "companionId": friend, "confirmName": "Camille" })
        )
        .unwrap_err(),
        "confirmation_mismatch"
    );
    assert_eq!(
        h.ok("list_companions", json!({}))["companions"]
            .as_array()
            .unwrap()
            .len(),
        3,
        "rien n'a été supprimé"
    );
    let report = h.ok(
        "delete_companion",
        json!({ "companionId": friend, "confirmName": " amélie " }),
    );
    assert_eq!(report["conversations_removed"], 1);
    assert_eq!(report["provider_kept"], "Ollama");
    assert_eq!(report["warnings"], json!([]));
    assert_eq!(report["residual"], json!([]));
    assert!(
        ai_companion_store::scan_for_id(&tmp.path().join("companions"), &friend).is_empty(),
        "plus aucune trace sur le disque"
    );
    assert_eq!(
        h.call(
            "get_conversation",
            json!({ "companionId": friend, "conversationId": conversation_id })
        )
        .unwrap_err(),
        "not_found"
    );
    assert_eq!(
        h.ok("list_companions", json!({}))["companions"]
            .as_array()
            .unwrap()
            .len(),
        2
    );

    assert_eq!(
        h.call("delete_all_companion_data", json!({ "confirm": "oui" }))
            .unwrap_err(),
        "confirmation_mismatch"
    );
    let wiped = h.ok(
        "delete_all_companion_data",
        json!({ "confirm": "SUPPRIMER" }),
    );
    assert_eq!(wiped["warnings"], json!([]));
    assert_eq!(h.ok("list_companions", json!({}))["companions"], json!([]));
    assert_eq!(h.ok("list_providers", json!({})), json!([]));
    let left = std::fs::read_dir(tmp.path().join("companions"))
        .map(|d| d.count())
        .unwrap_or(0);
    assert_eq!(left, 0, "le dossier Companion est vide");
}

#[test]
fn cancelling_through_the_ipc_layer_really_closes_the_connection() {
    let tmp = ai_companion_store::testing::TempDir::new("ipc-cancel");
    let fake = start_provider();
    *fake.mode.lock().unwrap() = Mode::Silent;
    let h = harness(tmp.path());
    let companion = h
        .ok(
            "create_companion",
            json!({ "profile": profile("Luna", "friend") }),
        )
        .as_str()
        .unwrap()
        .to_owned();
    let provider = h.ok("save_provider", json!({ "input": { "id": null, "label": "Ollama", "base_url": format!("http://127.0.0.1:{}/v1", fake.port), "model": "m" } }));
    h.ok(
        "grant_provider_consent",
        json!({ "providerId": provider["id"] }),
    );

    let request_id = new_id();
    let window = h.window.clone();
    let id = request_id.clone();
    let companion_for_thread = companion.clone();
    let sender = thread::spawn(move || {
        call_on(
            &window,
            "send_companion_message",
            json!({ "requestId": id, "companionId": companion_for_thread, "conversationId": null, "text": "Il y a quelqu'un ?" }),
        )
    });
    assert!(
        wait_for(|| !fake.bodies.lock().unwrap().is_empty()),
        "la requête est partie vers le fournisseur"
    );
    assert_eq!(h.call("send_companion_message", json!({ "requestId": new_id(), "companionId": companion, "conversationId": null, "text": "Deuxième" })).unwrap_err(), "busy", "une seule requête par compagnon");

    let started = Instant::now();
    assert_eq!(
        h.ok("cancel_companion_reply", json!({ "requestId": request_id })),
        "cancelled"
    );
    assert!(
        started.elapsed() < Duration::from_secs(1),
        "annulation lente : {:?}",
        started.elapsed()
    );
    let result = sender
        .join()
        .unwrap()
        .expect("l'envoi se termine proprement");
    assert_eq!(result["status"], "cancelled");
    assert!(
        wait_for(|| fake.closed.load(Ordering::SeqCst) == 1),
        "le fournisseur voit la connexion fermée"
    );

    let messages = result["conversation"]["messages"].as_array().unwrap();
    assert_eq!(messages.len(), 1, "aucune réponse écrite");
    assert_eq!(messages[0]["status"], "cancelled");
    assert_eq!(
        h.ok("cancel_companion_reply", json!({ "requestId": request_id })),
        "already_finished",
        "idempotent"
    );

    // Le compagnon est libre ; « Réessayer » renvoie le même message sans le dupliquer.
    *fake.mode.lock().unwrap() = Mode::Reply;
    let conversation_id = result["conversation"]["id"].as_str().unwrap();
    let retried = h.ok(
        "retry_companion_message",
        json!({ "requestId": new_id(), "companionId": companion, "conversationId": conversation_id, "messageId": messages[0]["id"] }),
    );
    assert_eq!(retried["status"], "answered");
    assert_eq!(
        retried["conversation"]["messages"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
}

#[test]
fn a_provider_failure_is_a_result_with_its_reason_and_the_message_is_kept() {
    let tmp = ai_companion_store::testing::TempDir::new("ipc-failure");
    let h = harness(tmp.path());
    let companion = h
        .ok(
            "create_companion",
            json!({ "profile": profile("Luna", "friend") }),
        )
        .as_str()
        .unwrap()
        .to_owned();
    // Aucun serveur n'écoute sur ce port : le fournisseur est injoignable.
    let closed_port = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let provider = h.ok("save_provider", json!({ "input": { "id": null, "label": "Hors ligne", "base_url": format!("http://127.0.0.1:{closed_port}/v1"), "model": "m" } }));
    h.ok(
        "grant_provider_consent",
        json!({ "providerId": provider["id"] }),
    );
    let result = send(&h, &companion, None, "Allô ?");
    assert_eq!(result["status"], "failed");
    assert_eq!(result["failure"], "network");
    let message = &result["conversation"]["messages"][0];
    assert_eq!(
        (message["status"].clone(), message["failure"].clone()),
        (json!("failed"), json!("network"))
    );
    let test = h.ok(
        "test_provider_connection",
        json!({ "providerId": provider["id"] }),
    );
    assert_eq!(
        (test["ok"].clone(), test["failure"].clone()),
        (json!(false), json!("network"))
    );
}

#[test]
fn a_provider_website_can_not_call_the_companion_commands() {
    // Les webviews des fournisseurs (claude.ai, chatgpt.com…) affichent des pages distantes : aucune commande
    // Companion ne doit leur répondre, ni pour lire des souvenirs, ni pour lire ou envoyer des messages.
    let tmp = ai_companion_store::testing::TempDir::new("ipc-remote");
    let h = harness(tmp.path());
    let companion = h
        .ok(
            "create_companion",
            json!({ "profile": profile("Luna", "friend") }),
        )
        .as_str()
        .unwrap()
        .to_owned();
    for origin in [
        "https://claude.ai",
        "https://chatgpt.com",
        "http://localhost.evil.example",
        "https://tauri.localhost.evil.example",
    ] {
        for (cmd, args) in [
            ("list_companions", json!({})),
            ("get_companion_state", json!({ "companionId": companion })),
            (
                "send_companion_message",
                json!({ "requestId": new_id(), "companionId": companion, "conversationId": null, "text": "x" }),
            ),
            (
                "delete_all_companion_data",
                json!({ "confirm": "SUPPRIMER" }),
            ),
        ] {
            let refused = call_from(&h.window, cmd, args, origin)
                .expect_err(&format!("{cmd} depuis {origin} aurait dû être refusée"));
            assert!(
                refused.contains("not allowed"),
                "{cmd} depuis {origin} : {refused}"
            );
        }
    }
    assert_eq!(
        h.ok("list_companions", json!({}))["companions"]
            .as_array()
            .unwrap()
            .len(),
        1,
        "rien n'a été supprimé"
    );
}

// ---------------------------------------------------------------------------------------------------------------
// Pont UI ↔ Rust pour tests/ui/real-backend.test.mjs : la VRAIE interface (React, dans Chromium) parle au VRAI
// backend (stockage, moteur d'envoi, client HTTP) à travers la couche IPC de Tauri, avec un faux fournisseur local.
// Ignoré par défaut : lancé explicitement par le test Node (voir docs/COMPANION.md).

fn read_http(stream: &mut TcpStream) -> Option<(String, String, Vec<u8>)> {
    let mut buffer = Vec::new();
    let mut chunk = [0u8; 4096];
    let head_end = loop {
        if let Some(i) = buffer.windows(4).position(|w| w == b"\r\n\r\n") {
            break i + 4;
        }
        match stream.read(&mut chunk) {
            Ok(0) | Err(_) => return None,
            Ok(n) => buffer.extend_from_slice(&chunk[..n]),
        }
    };
    let head = String::from_utf8_lossy(&buffer[..head_end]).into_owned();
    let mut first = head.lines().next().unwrap_or_default().split(' ');
    let method = first.next().unwrap_or_default().to_owned();
    let path = first.next().unwrap_or_default().to_owned();
    let length: usize = head
        .to_ascii_lowercase()
        .lines()
        .find_map(|l| {
            l.strip_prefix("content-length:")
                .map(|v| v.trim().parse().unwrap_or(0))
        })
        .unwrap_or(0);
    while buffer.len() < head_end + length {
        match stream.read(&mut chunk) {
            Ok(0) | Err(_) => break,
            Ok(n) => buffer.extend_from_slice(&chunk[..n]),
        }
    }
    Some((method, path, buffer[head_end..].to_vec()))
}

fn reply_json(stream: &mut TcpStream, status: &str, body: &Value) {
    let payload = body.to_string();
    let response = format!(
        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nAccess-Control-Allow-Origin: *\r\nAccess-Control-Allow-Headers: content-type\r\nAccess-Control-Allow-Methods: GET, POST, OPTIONS\r\nConnection: close\r\n\r\n{payload}",
        payload.len()
    );
    let _ = stream.write_all(response.as_bytes());
}

#[test]
#[ignore = "pont UI ↔ Rust : lancé par tests/ui/real-backend.test.mjs"]
fn serve_the_real_backend_to_the_ui_tests() {
    let Some(port_file) = std::env::var_os("COMPANION_BRIDGE_PORT_FILE") else {
        return;
    };
    let tmp = ai_companion_store::testing::TempDir::new("bridge");
    let fake = Arc::new(start_provider());
    let h = harness(tmp.path());
    let listener = TcpListener::bind("127.0.0.1:0").expect("port du pont");
    std::fs::write(
        &port_file,
        json!({ "bridge": listener.local_addr().unwrap().port(), "provider": fake.port })
            .to_string(),
    )
    .unwrap();
    let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let root = tmp.path().join("companions");
    listener.set_nonblocking(true).unwrap();
    while !stop.load(Ordering::SeqCst) {
        let Ok((mut stream, _)) = listener.accept() else {
            thread::sleep(Duration::from_millis(5));
            continue;
        };
        let _ = stream.set_nonblocking(false);
        let (window, fake, stop, root) =
            (h.window.clone(), fake.clone(), stop.clone(), root.clone());
        thread::spawn(move || {
            let Some((method, path, body)) = read_http(&mut stream) else {
                return;
            };
            let text = String::from_utf8_lossy(&body).into_owned();
            match (method.as_str(), path.as_str()) {
                ("OPTIONS", _) => reply_json(&mut stream, "204 No Content", &Value::Null),
                ("POST", "/invoke") => {
                    let request: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
                    let cmd = request["cmd"].as_str().unwrap_or_default();
                    let reply = match call_on(&window, cmd, request["args"].clone()) {
                        Ok(value) => json!({ "ok": value }),
                        Err(error) => json!({ "err": error }),
                    };
                    reply_json(&mut stream, "200 OK", &reply);
                }
                ("GET", "/__bodies") => reply_json(
                    &mut stream,
                    "200 OK",
                    &Value::Array(fake.bodies.lock().unwrap().clone()),
                ),
                ("GET", "/__stats") => reply_json(
                    &mut stream,
                    "200 OK",
                    &json!({ "closed": fake.closed.load(Ordering::SeqCst), "requests": fake.bodies.lock().unwrap().len() }),
                ),
                ("POST", "/__mode") => {
                    *fake.mode.lock().unwrap() = if text.trim() == "silent" {
                        Mode::Silent
                    } else {
                        Mode::Reply
                    };
                    reply_json(&mut stream, "200 OK", &json!(true));
                }
                ("POST", "/__scan") => reply_json(
                    &mut stream,
                    "200 OK",
                    &json!(ai_companion_store::scan_for_id(&root, text.trim())),
                ),
                ("POST", "/__shutdown") => {
                    stop.store(true, Ordering::SeqCst);
                    reply_json(&mut stream, "200 OK", &json!(true));
                }
                _ => reply_json(
                    &mut stream,
                    "404 Not Found",
                    &json!({ "err": "unknown route" }),
                ),
            }
        });
    }
}
