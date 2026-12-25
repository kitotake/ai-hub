//! Rejoue `conversation-cases.json` et `openai-wire-cases.json` contre l'implémentation Rust (référence).
//! TypeScript en reprend le vocabulaire, les limites et les formes ; le Kotlin ne reprend pas encore la conversation.

use ai_companion_core::conversation::{
    clean_reply, select_context, validate_user_text, Conversation, ConversationError, FailureKind,
    Message, MessageStatus, Role, MAX_CONTEXT_CHARS, MAX_CONTEXT_MESSAGES,
    MAX_CONVERSATION_MESSAGES, MAX_MESSAGE_CHARS, MAX_REPLY_CHARS, MAX_TITLE_CHARS,
};
use ai_companion_core::text::clean_multiline;
use ai_companion_core::wire_openai::{
    build_chat_request, classify_status, parse_chat_response, parse_error_detail,
    parse_retry_after, WireError, MAX_DETAIL_CHARS,
};
use serde_json::{json, Value};
use std::fs;

fn fixture(name: &str) -> Value {
    let path = format!(
        "{}/../../contract/companion/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    let raw = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path} : {e}"));
    serde_json::from_str(&raw).unwrap_or_else(|e| panic!("{path} : {e}"))
}

fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key]
        .as_str()
        .unwrap_or_else(|| panic!("« {key} » absent ou non textuel dans {v}"))
}

fn list<'a>(v: &'a Value, key: &str) -> &'a Vec<Value> {
    v[key]
        .as_array()
        .unwrap_or_else(|| panic!("« {key} » absent ou non liste"))
}

fn names(v: &Value) -> Vec<&str> {
    v.as_array()
        .expect("liste")
        .iter()
        .map(|x| x.as_str().expect("nom"))
        .collect()
}

/// Texte d'un cas : `input`, ou `repeat` (`text` répété `times` fois) pour éviter des fichiers énormes.
fn case_input(case: &Value) -> String {
    if let Some(repeat) = case.get("repeat") {
        return text(repeat, "text").repeat(repeat["times"].as_u64().expect("times") as usize);
    }
    text(case, "input").to_owned()
}

fn role(v: &str) -> Role {
    Role::from_wire(v).unwrap_or_else(|| panic!("rôle inconnu : {v}"))
}

fn status(v: &str) -> MessageStatus {
    MessageStatus::from_wire(v).unwrap_or_else(|| panic!("état inconnu : {v}"))
}

fn message(id: &str, role: Role, status: MessageStatus, text: String) -> Message {
    Message {
        id: id.into(),
        role,
        text,
        created_at: 1,
        status,
        failure: None,
    }
}

#[test]
fn conversation_vocabulary_and_limits_match_the_rust_enums() {
    let doc = fixture("conversation-cases.json");
    let vocabulary = &doc["vocabulary"];
    macro_rules! same {
        ($key:literal => $ty:ty) => {
            let actual: Vec<&str> = <$ty>::ALL.iter().map(|v| v.wire()).collect();
            assert_eq!(actual, names(&vocabulary[$key]), "vocabulary.{}", $key);
        };
    }
    same!("role" => Role);
    same!("message_status" => MessageStatus);
    same!("failure_kind" => FailureKind);
    same!("conversation_error" => ConversationError);
    assert_eq!(
        vocabulary.as_object().unwrap().len(),
        4,
        "une énumération du contrat n'est pas vérifiée"
    );

    let limits = &doc["limits"];
    let expected = json!({
        "message_chars": MAX_MESSAGE_CHARS,
        "reply_chars": MAX_REPLY_CHARS,
        "conversation_messages": MAX_CONVERSATION_MESSAGES,
        "context_messages": MAX_CONTEXT_MESSAGES,
        "context_chars": MAX_CONTEXT_CHARS,
        "title_chars": MAX_TITLE_CHARS,
    });
    assert_eq!(limits, &expected);
}

#[test]
fn clean_message_cases() {
    for case in list(&fixture("conversation-cases.json"), "clean_message_cases") {
        assert_eq!(
            clean_multiline(text(case, "input")),
            text(case, "expect"),
            "{case}"
        );
    }
}

fn check_text_case(case: &Value, result: Result<String, ConversationError>) {
    let expect = &case["expect"];
    match (
        result,
        expect.get("ok"),
        expect.get("ok_chars"),
        expect.get("error"),
    ) {
        (Ok(got), Some(ok), None, None) => {
            assert_eq!(got, ok.as_str().unwrap(), "{}", case["name"])
        }
        (Ok(got), None, Some(n), None) => {
            assert_eq!(
                got.chars().count(),
                n.as_u64().unwrap() as usize,
                "{}",
                case["name"]
            );
            if let Some(end) = expect.get("ends_with") {
                assert!(got.ends_with(end.as_str().unwrap()), "{}", case["name"]);
            }
        }
        (Err(error), None, None, Some(name)) => {
            assert_eq!(error.wire(), name.as_str().unwrap(), "{}", case["name"])
        }
        (other, ..) => panic!(
            "{} : résultat inattendu {other:?} pour {expect}",
            case["name"]
        ),
    }
}

#[test]
fn user_text_and_reply_cases() {
    let doc = fixture("conversation-cases.json");
    for case in list(&doc, "user_text_cases") {
        check_text_case(case, validate_user_text(&case_input(case)));
    }
    for case in list(&doc, "reply_cases") {
        check_text_case(case, clean_reply(&case_input(case)));
    }
}

#[test]
fn context_cases() {
    for case in list(&fixture("conversation-cases.json"), "context_cases") {
        let system_chars = case["system_chars"].as_u64().unwrap() as usize;
        let mut messages: Vec<Message> = Vec::new();
        let build = |m: &Value| {
            message(
                text(m, "id"),
                role(text(m, "role")),
                status(text(m, "status")),
                "x".repeat(m["chars"].as_u64().unwrap() as usize),
            )
        };
        if let Some(generate) = case.get("generate") {
            for i in 0..generate["pairs"].as_u64().unwrap() {
                let chars = generate["chars"].as_u64().unwrap() as usize;
                messages.push(message(
                    &format!("u{i}"),
                    Role::User,
                    MessageStatus::Answered,
                    "x".repeat(chars),
                ));
                messages.push(message(
                    &format!("b{i}"),
                    Role::Companion,
                    MessageStatus::Answered,
                    "x".repeat(chars),
                ));
            }
            messages.push(build(&generate["last"]));
        }
        for m in case
            .get("messages")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            messages.push(build(m));
        }
        let picked = select_context(&messages, system_chars);
        if let Some(expect) = case.get("expect_ids") {
            assert_eq!(
                picked.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(),
                names(expect),
                "{}",
                case["name"]
            );
        }
        if let Some(max) = case.get("expect_count_at_most") {
            assert!(
                picked.len() <= max.as_u64().unwrap() as usize,
                "{}",
                case["name"]
            );
        }
        if let Some(last) = case.get("expect_last") {
            assert_eq!(
                picked.last().unwrap().id,
                last.as_str().unwrap(),
                "{}",
                case["name"]
            );
        }
        if let Some(first_role) = case.get("expect_first_role") {
            assert_eq!(
                picked.first().unwrap().role.wire(),
                first_role.as_str().unwrap(),
                "{}",
                case["name"]
            );
        }
    }
}

#[test]
fn example_shapes_round_trip_exactly() {
    let doc = fixture("conversation-cases.json");
    let message: Message =
        serde_json::from_value(doc["example"]["message"].clone()).expect("message");
    assert_eq!(
        serde_json::to_value(&message).unwrap(),
        doc["example"]["message"]
    );
    let conversation: Conversation =
        serde_json::from_value(doc["example"]["conversation"].clone()).expect("conversation");
    assert_eq!(
        serde_json::to_value(&conversation).unwrap(),
        doc["example"]["conversation"]
    );
    let unknown = json!({"id":"m","role":"user","text":"x","created_at":1,"status":"pending","failure":null,"extra":1});
    assert!(
        serde_json::from_value::<Message>(unknown).is_err(),
        "deny_unknown_fields"
    );
}

#[test]
fn openai_request_cases() {
    for case in list(&fixture("openai-wire-cases.json"), "request_cases") {
        let messages: Vec<Message> = list(case, "messages")
            .iter()
            .map(|m| {
                message(
                    "i",
                    role(text(m, "role")),
                    status(text(m, "status")),
                    text(m, "text").to_owned(),
                )
            })
            .collect();
        let refs: Vec<&Message> = messages.iter().collect();
        let request = build_chat_request(text(case, "model"), text(case, "system"), &refs);
        assert_eq!(
            serde_json::to_value(&request).unwrap(),
            case["expect"],
            "{}",
            case["name"]
        );
    }
}

#[test]
fn openai_response_status_retry_and_detail_cases() {
    let doc = fixture("openai-wire-cases.json");
    for case in list(&doc, "response_cases") {
        let result = parse_chat_response(text(case, "body"));
        match (
            result,
            case["expect"].get("ok"),
            case["expect"].get("error"),
        ) {
            (Ok(got), Some(ok), None) => assert_eq!(got, ok.as_str().unwrap(), "{}", case["name"]),
            (Err(error), None, Some(name)) => {
                assert_eq!(error.wire(), name.as_str().unwrap(), "{}", case["name"])
            }
            (other, ..) => panic!("{} : résultat inattendu {other:?}", case["name"]),
        }
    }
    for case in list(&doc, "status_cases") {
        let kind = classify_status(case["status"].as_u64().unwrap() as u16);
        assert_eq!(kind.wire(), text(case, "kind"), "{}", case["status"]);
    }
    for case in list(&doc, "retry_after_cases") {
        let expected = case["expect"].as_u64();
        assert_eq!(
            parse_retry_after(text(case, "value")),
            expected,
            "{}",
            case["value"]
        );
    }
    for case in list(&doc, "error_detail_cases") {
        assert_eq!(
            parse_error_detail(text(case, "body")).as_deref(),
            case["expect"].as_str(),
            "{}",
            case["body"]
        );
    }
    assert_eq!(
        doc["detail_max_chars"].as_u64().unwrap() as usize,
        MAX_DETAIL_CHARS
    );
    assert_eq!(WireError::ALL.len(), 3);
}
