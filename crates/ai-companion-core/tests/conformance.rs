//! Rejoue les fichiers de `contract/companion/` contre l'implémentation Rust.
//!
//! Ces fichiers sont le contrat commun à Rust, Kotlin (`android/…/core/companion`) et TypeScript
//! (`src/companion`). Rust est l'implémentation de référence ; les valeurs attendues ont été vérifiées par
//! une implémentation Python indépendante lors de leur création. Si un test échoue après un changement de
//! comportement voulu, mettre à jour le fichier **et** les deux autres langages.

use ai_companion_core::availability::{
    Availability, AvailabilityError, CallGate, NotificationKind, NotifyDenied, Reason,
};
use ai_companion_core::call::{
    step, Action, AssistantEvent, CallState, EndReason, Event, SystemEvent, UserEvent,
};
use ai_companion_core::memory::{MemoryError, MemoryKind, MemoryState, MemoryStore};
use ai_companion_core::profile::{
    self, AffectionLevel, AgeStatus, CompanionProfile, ProfileError, Relationship, ReplyLength,
    SpeakingStyle, Trait,
};
use ai_companion_core::text::clean_text;
use ai_companion_core::time::{LocalMoment, Weekday};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;

fn fixture(name: &str) -> Value {
    let path = format!(
        "{}/../../contract/companion/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    let raw = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path} : {e}"));
    serde_json::from_str(&raw).unwrap_or_else(|e| panic!("{path} : {e}"))
}

fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value[key]
        .as_str()
        .unwrap_or_else(|| panic!("« {key} » absent ou non textuel dans {value}"))
}

fn list<'a>(value: &'a Value, key: &str) -> &'a Vec<Value> {
    value[key]
        .as_array()
        .unwrap_or_else(|| panic!("« {key} » absent ou non liste"))
}

#[test]
fn vocabulary_matches_the_rust_enums() {
    let vocabulary = fixture("vocabulary.json");
    let mut checked: BTreeSet<&str> = BTreeSet::from(["description", "limits"]);

    macro_rules! same_names {
        ($($key:literal => $ty:ty),+ $(,)?) => {$(
            let expected: Vec<&str> = list(&vocabulary, $key)
                .iter()
                .map(|v| v.as_str().expect("nom textuel"))
                .collect();
            let actual: Vec<&str> = <$ty>::ALL.iter().map(|v| v.wire()).collect();
            assert_eq!(actual, expected, "vocabulary.{}", $key);
            checked.insert($key);
        )+};
    }

    same_names! {
        "weekday" => Weekday,
        "reason" => Reason,
        "notification_kind" => NotificationKind,
        "availability_error" => AvailabilityError,
        "user_event" => UserEvent,
        "assistant_event" => AssistantEvent,
        "system_event" => SystemEvent,
        "end_reason" => EndReason,
        "relationship" => Relationship,
        "age_status" => AgeStatus,
        "affection_level" => AffectionLevel,
        "trait" => Trait,
        "speaking_style" => SpeakingStyle,
        "reply_length" => ReplyLength,
        "profile_error" => ProfileError,
        "memory_kind" => MemoryKind,
        "memory_error" => MemoryError,
    }

    let present: BTreeSet<&str> = vocabulary
        .as_object()
        .expect("objet")
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(
        present, checked,
        "une énumération du vocabulaire n'est pas vérifiée"
    );
}

#[test]
fn shared_limits_match_the_constants() {
    let limits = &fixture("vocabulary.json")["limits"];
    let expected: BTreeMap<&str, usize> = BTreeMap::from([
        ("name_chars", profile::MAX_NAME_CHARS),
        ("backstory_chars", profile::MAX_BACKSTORY_CHARS),
        ("traits", profile::MAX_TRAITS),
        ("nicknames", profile::MAX_NICKNAMES),
        ("nickname_chars", profile::MAX_NICKNAME_CHARS),
        ("interests", profile::MAX_INTERESTS),
        ("interest_chars", profile::MAX_INTEREST_CHARS),
        ("availability_windows", Availability::MAX_WINDOWS),
        ("availability_periods", Availability::MAX_PERIODS),
        ("memory_items", MemoryStore::MAX_ITEMS),
        ("memory_text_chars", MemoryStore::MAX_TEXT_CHARS),
    ]);
    let present: BTreeSet<&str> = limits
        .as_object()
        .expect("objet")
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(present, expected.keys().copied().collect());
    for (key, value) in expected {
        assert_eq!(limits[key].as_u64(), Some(value as u64), "limits.{key}");
    }
}

#[test]
fn text_cleaning_cases() {
    let doc = fixture("text-cases.json");
    let cases = list(&doc, "cases");
    assert!(cases.len() >= 20);
    for case in cases {
        let input = text(case, "input");
        assert_eq!(clean_text(input), text(case, "output"), "{input:?}");
    }
}

#[test]
fn availability_decisions() {
    let doc = fixture("availability-cases.json");
    let mut by_name: BTreeMap<String, Availability> = BTreeMap::new();
    for (name, value) in doc["availabilities"].as_object().expect("objet") {
        let availability: Availability =
            serde_json::from_value(value.clone()).unwrap_or_else(|e| panic!("{name} : {e}"));
        assert_eq!(availability.validate(), Ok(()), "{name}");
        assert_eq!(
            &serde_json::to_value(&availability).unwrap(),
            value,
            "{name} : la relecture écrite diffère du fichier"
        );
        by_name.insert(name.clone(), availability);
    }

    let label = |result: Result<(), NotifyDenied>| match result {
        Ok(()) => "allowed".to_owned(),
        Err(denied) => denied.wire().to_owned(),
    };
    let cases = list(&doc, "cases");
    assert!(cases.len() >= 40);
    for case in cases {
        let availability = &by_name[text(case, "availability")];
        let now = LocalMoment::parse(text(case, "now")).expect("instant valide");
        let context = format!("{} @ {now}", text(case, "availability"));
        assert_eq!(
            availability.call_gate(now).wire(),
            text(case, "call_gate"),
            "{context}"
        );
        assert_eq!(
            label(availability.may_notify(NotificationKind::Reminder, now)),
            text(case, "reminder"),
            "{context}"
        );
        assert_eq!(
            label(availability.may_notify(NotificationKind::Encouragement, now)),
            text(case, "encouragement"),
            "{context}"
        );
    }
}

#[test]
fn invalid_availabilities_are_refused() {
    let doc = fixture("availability-invalid.json");
    let cases = list(&doc, "cases");
    assert!(cases.len() >= 15);
    for case in cases {
        let name = text(case, "name");
        match serde_json::from_value::<Availability>(case["input"].clone()) {
            Err(_) => {}
            Ok(availability) => assert!(
                availability.validate().is_err(),
                "{name} devrait être refusé"
            ),
        }
    }
}

#[test]
fn call_transitions_table() {
    let doc = fixture("call-transitions.json");
    let states = [
        "idle",
        "proposed",
        "needs_override:quiet_hours",
        "connecting",
        "in_call",
    ];
    let mut covered: BTreeSet<(String, String, String)> = BTreeSet::new();

    for row in list(&doc, "rows") {
        let state = CallState::from_wire(text(row, "state")).expect("état connu");
        let event = Event::from_wire(text(row, "event")).expect("événement connu");
        let gates = match text(row, "gate") {
            "any" => CallGate::all(),
            other => vec![CallGate::from_wire(other).expect("décision connue")],
        };
        for gate in gates {
            let key = (state.wire(), event.wire(), gate.wire());
            assert!(covered.insert(key.clone()), "ligne en double : {key:?}");

            let result = step(state, event, gate);
            match text(row, "outcome") {
                "ignored" => assert_eq!(result, None, "{key:?}"),
                "moved" => {
                    let moved = result.unwrap_or_else(|| panic!("{key:?} devrait bouger"));
                    assert_eq!(moved.next.wire(), text(row, "next"), "{key:?}");
                    assert_eq!(moved.action.wire(), text(row, "action"), "{key:?}");
                    assert_eq!(Action::from_wire(text(row, "action")), Some(moved.action));
                }
                other => panic!("outcome inconnu : {other}"),
            }
        }
    }

    // Le tableau est complet : aucune combinaison n'est laissée au hasard.
    let mut everything = BTreeSet::new();
    for state in states {
        for event in Event::all() {
            for gate in CallGate::all() {
                everything.insert((state.to_owned(), event.wire(), gate.wire()));
            }
        }
    }
    assert_eq!(covered, everything);
}

#[test]
fn profile_cases() {
    let doc = fixture("profiles.json");

    for (age, relationships) in doc["allowed_relationships"].as_object().expect("objet") {
        let age = AgeStatus::from_wire(age).expect("âge connu");
        let expected: Vec<&str> = relationships
            .as_array()
            .expect("liste")
            .iter()
            .map(|v| v.as_str().expect("texte"))
            .collect();
        let actual: Vec<&str> = Relationship::allowed_for(age)
            .into_iter()
            .map(|r| r.wire())
            .collect();
        assert_eq!(actual, expected, "{age:?}");
    }
    for (age, level) in doc["affection_cap"].as_object().expect("objet") {
        let age = AgeStatus::from_wire(age).expect("âge connu");
        assert_eq!(AffectionLevel::cap_for(age).wire(), level.as_str().unwrap());
    }

    let cases = list(&doc, "cases");
    assert!(cases.len() >= 50);
    for case in cases {
        let name = text(case, "name");
        let age = AgeStatus::from_wire(text(case, "age")).expect("âge connu");
        let expect = &case["expect"];

        let outcome: Result<Value, String> =
            match serde_json::from_value::<CompanionProfile>(case["input"].clone()) {
                Err(_) => Err("decode".to_owned()),
                Ok(profile) => match profile.normalize(age) {
                    Ok(normalized) => Ok(serde_json::to_value(&normalized).unwrap()),
                    Err(error) => Err(error.wire().to_owned()),
                },
            };
        match (outcome, expect.get("ok"), expect.get("error")) {
            (Ok(actual), Some(wanted), None) => assert_eq!(&actual, wanted, "{name}"),
            (Err(actual), None, Some(wanted)) => {
                assert_eq!(actual, wanted.as_str().unwrap(), "{name}");
            }
            (outcome, _, _) => panic!("{name} : résultat inattendu {outcome:?}"),
        }
    }
}

#[test]
fn memory_states_survive_a_read_validate_write_cycle() {
    let doc = fixture("memory-state.json");
    for (name, value) in doc["states"].as_object().expect("objet") {
        let state: MemoryState =
            serde_json::from_value(value.clone()).unwrap_or_else(|e| panic!("{name} : {e}"));
        let store = MemoryStore::from_state(state).unwrap_or_else(|e| panic!("{name} : {e:?}"));
        assert_eq!(
            &serde_json::to_value(store.to_state()).unwrap(),
            value,
            "{name}"
        );
    }
}
