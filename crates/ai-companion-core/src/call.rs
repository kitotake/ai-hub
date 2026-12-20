//! Machine à états des appels — là où la règle obligatoire « l'assistante ne doit jamais initier
//! spontanément un appel » devient une propriété du code, et non une simple consigne.
//!
//! Principe : un appel ne démarre ([`Action::Dial`]) que sur un événement de l'**utilisateur**
//! ([`Event::User`]). L'assistante n'a qu'un seul événement, [`AssistantEvent::ProposeCall`], qui crée une
//! proposition en attente d'une réponse ; le système ne peut qu'annoncer l'état de la connexion.
//!
//! ```text
//! Idle          --user.request_call (disponible)-------------> Connecting  + Dial
//! Idle          --user.request_call (hors disponibilité)-----> NeedsOverride
//! Idle          --assistant.propose_call (disponible)--------> Proposed
//! Proposed      --user.request_call (disponible)-------------> Connecting  + Dial
//! Proposed      --user.request_call (hors disponibilité)-----> NeedsOverride
//! Proposed      --user.decline | system.prompt_expired-------> Idle
//! NeedsOverride --user.confirm_override----------------------> Connecting  + Dial
//! NeedsOverride --user.decline | system.prompt_expired-------> Idle
//! Connecting    --system.connected---------------------------> InCall
//! Connecting    --user.hang_up | system.connection_lost------> Idle        + Teardown
//! InCall        --user.hang_up | system.connection_lost------> Idle        + Teardown
//! ```
//!
//! Tout le reste est ignoré.
//!
//! Les tests de ce module vérifient, pour **toutes** les combinaisons état × événement × décision de
//! disponibilité, qu'aucune transition ne lance d'appel sans événement de l'utilisateur. Le même tableau de
//! transitions (`contract/companion/call-transitions.json`) est rejoué par l'implémentation Kotlin.

use crate::availability::{CallGate, Reason};

wire_enum! {
    /// Ce que fait l'utilisateur.
    pub enum UserEvent {
        /// Demande un appel, ou accepte une proposition de l'assistante.
        RequestCall => "request_call",
        /// Confirme qu'il veut appeler malgré ses heures silencieuses ou son indisponibilité.
        ConfirmOverride => "confirm_override",
        /// Refuse une proposition ou renonce après l'avertissement de disponibilité.
        Decline => "decline",
        /// Raccroche, ou annule un appel en cours de connexion.
        HangUp => "hang_up",
    }
}

wire_enum! {
    /// Ce que peut faire l'assistante : proposer, jamais lancer.
    pub enum AssistantEvent {
        ProposeCall => "propose_call",
    }
}

wire_enum! {
    /// Signaux techniques. Ils décrivent l'état de la connexion et ne démarrent jamais d'appel.
    pub enum SystemEvent {
        Connected => "connected",
        ConnectionLost => "connection_lost",
        /// La proposition ou l'avertissement est resté sans réponse trop longtemps.
        PromptExpired => "prompt_expired",
    }
}

wire_enum! {
    /// Pourquoi une session d'appel est fermée.
    pub enum EndReason {
        HungUp => "hung_up",
        Cancelled => "cancelled",
        ConnectionFailed => "connection_failed",
        ConnectionLost => "connection_lost",
    }
}

/// Un événement, avec son origine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Event {
    User(UserEvent),
    Assistant(AssistantEvent),
    System(SystemEvent),
}

impl Event {
    /// Tous les événements (utile aux tests exhaustifs).
    pub fn all() -> Vec<Event> {
        UserEvent::ALL
            .iter()
            .map(|e| Event::User(*e))
            .chain(AssistantEvent::ALL.iter().map(|e| Event::Assistant(*e)))
            .chain(SystemEvent::ALL.iter().map(|e| Event::System(*e)))
            .collect()
    }

    /// `<origine>.<nom>`, par exemple `user.request_call`.
    pub fn wire(self) -> String {
        match self {
            Event::User(e) => format!("user.{}", e.wire()),
            Event::Assistant(e) => format!("assistant.{}", e.wire()),
            Event::System(e) => format!("system.{}", e.wire()),
        }
    }

    pub fn from_wire(value: &str) -> Option<Event> {
        match value.split_once('.')? {
            ("user", name) => UserEvent::from_wire(name).map(Event::User),
            ("assistant", name) => AssistantEvent::from_wire(name).map(Event::Assistant),
            ("system", name) => SystemEvent::from_wire(name).map(Event::System),
            _ => None,
        }
    }

    pub fn is_user(self) -> bool {
        matches!(self, Event::User(_))
    }
}

/// État d'un appel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CallState {
    /// Aucun appel, aucune proposition.
    Idle,
    /// L'assistante a proposé un appel ; on attend la réponse de l'utilisateur.
    Proposed,
    /// L'utilisateur veut appeler hors de sa disponibilité ; on attend sa confirmation explicite.
    NeedsOverride(Reason),
    /// L'utilisateur a demandé l'appel, la connexion s'établit.
    Connecting,
    InCall,
}

impl CallState {
    /// `idle`, `proposed`, `needs_override:<raison>`, `connecting` ou `in_call`.
    pub fn wire(self) -> String {
        match self {
            CallState::Idle => "idle".to_owned(),
            CallState::Proposed => "proposed".to_owned(),
            CallState::NeedsOverride(reason) => format!("needs_override:{}", reason.wire()),
            CallState::Connecting => "connecting".to_owned(),
            CallState::InCall => "in_call".to_owned(),
        }
    }

    pub fn from_wire(value: &str) -> Option<CallState> {
        match value.split_once(':') {
            None => match value {
                "idle" => Some(CallState::Idle),
                "proposed" => Some(CallState::Proposed),
                "connecting" => Some(CallState::Connecting),
                "in_call" => Some(CallState::InCall),
                _ => None,
            },
            Some(("needs_override", reason)) => {
                Reason::from_wire(reason).map(CallState::NeedsOverride)
            }
            Some(_) => None,
        }
    }

    /// Tous les états (`NeedsOverride` avec chacune des raisons).
    pub fn all() -> Vec<CallState> {
        let mut states = vec![CallState::Idle, CallState::Proposed];
        states.extend(Reason::ALL.iter().map(|r| CallState::NeedsOverride(*r)));
        states.extend([CallState::Connecting, CallState::InCall]);
        states
    }
}

/// Ce que la plateforme doit faire à la suite d'une transition.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Action {
    Nothing,
    /// Ouvrir la session audio et lancer la connexion. Uniquement après un événement de l'utilisateur.
    Dial,
    /// Fermer la session audio.
    Teardown(EndReason),
}

impl Action {
    /// `none`, `dial` ou `teardown:<raison>`.
    pub fn wire(self) -> String {
        match self {
            Action::Nothing => "none".to_owned(),
            Action::Dial => "dial".to_owned(),
            Action::Teardown(reason) => format!("teardown:{}", reason.wire()),
        }
    }

    pub fn from_wire(value: &str) -> Option<Action> {
        match value.split_once(':') {
            None => match value {
                "none" => Some(Action::Nothing),
                "dial" => Some(Action::Dial),
                _ => None,
            },
            Some(("teardown", reason)) => EndReason::from_wire(reason).map(Action::Teardown),
            Some(_) => None,
        }
    }
}

/// Résultat d'une transition acceptée.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Transition {
    pub next: CallState,
    pub action: Action,
}

impl Transition {
    fn to(next: CallState) -> Transition {
        Transition {
            next,
            action: Action::Nothing,
        }
    }

    fn dial() -> Transition {
        Transition {
            next: CallState::Connecting,
            action: Action::Dial,
        }
    }

    fn end(reason: EndReason) -> Transition {
        Transition {
            next: CallState::Idle,
            action: Action::Teardown(reason),
        }
    }
}

/// Applique un événement. `None` : l'événement est ignoré et l'état ne change pas (signal tardif, doublon,
/// proposition hors disponibilité…). C'est le comportement par défaut : tout ce qui n'est pas explicitement
/// permis ci-dessous est ignoré.
///
/// `gate` est la décision de disponibilité à l'instant de l'événement
/// ([`Availability::call_gate`](crate::availability::Availability::call_gate)).
pub fn step(state: CallState, event: Event, gate: CallGate) -> Option<Transition> {
    use CallState::{Connecting, Idle, InCall, NeedsOverride, Proposed};
    use Event::{Assistant, System, User};

    match (state, event) {
        // Les trois seuls endroits où un appel démarre, tous sur un événement de l'utilisateur.
        (Idle | Proposed, User(UserEvent::RequestCall)) => Some(match gate {
            CallGate::Open => Transition::dial(),
            CallGate::NeedsOverride(reason) => Transition::to(NeedsOverride(reason)),
        }),
        (NeedsOverride(_), User(UserEvent::ConfirmOverride)) => Some(Transition::dial()),

        // L'assistante peut proposer, une fois, et seulement pendant les disponibilités de l'utilisateur.
        (Idle, Assistant(AssistantEvent::ProposeCall)) if gate == CallGate::Open => {
            Some(Transition::to(Proposed))
        }

        // Refus et expiration défont une proposition ou un avertissement.
        (
            Proposed | NeedsOverride(_),
            User(UserEvent::Decline) | System(SystemEvent::PromptExpired),
        ) => Some(Transition::to(Idle)),

        // Vie de la connexion. Aucune reconnexion automatique : après une coupure, il faut un nouvel appel.
        (Connecting, System(SystemEvent::Connected)) => Some(Transition::to(InCall)),
        (Connecting, User(UserEvent::HangUp)) => Some(Transition::end(EndReason::Cancelled)),
        (Connecting, System(SystemEvent::ConnectionLost)) => {
            Some(Transition::end(EndReason::ConnectionFailed))
        }
        (InCall, User(UserEvent::HangUp)) => Some(Transition::end(EndReason::HungUp)),
        (InCall, System(SystemEvent::ConnectionLost)) => {
            Some(Transition::end(EndReason::ConnectionLost))
        }

        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    fn quiet() -> CallGate {
        CallGate::NeedsOverride(Reason::QuietHours)
    }

    fn run(state: CallState, event: Event, gate: CallGate) -> (CallState, Action) {
        match step(state, event, gate) {
            Some(t) => (t.next, t.action),
            None => (state, Action::Nothing),
        }
    }

    const REQUEST: Event = Event::User(UserEvent::RequestCall);
    const CONFIRM: Event = Event::User(UserEvent::ConfirmOverride);
    const DECLINE: Event = Event::User(UserEvent::Decline);
    const HANG_UP: Event = Event::User(UserEvent::HangUp);
    const PROPOSE: Event = Event::Assistant(AssistantEvent::ProposeCall);
    const CONNECTED: Event = Event::System(SystemEvent::Connected);
    const LOST: Event = Event::System(SystemEvent::ConnectionLost);
    const EXPIRED: Event = Event::System(SystemEvent::PromptExpired);

    /// La propriété centrale, vérifiée sur les 8 états × 8 événements × 5 décisions de disponibilité.
    #[test]
    fn invariants_hold_for_every_state_event_and_gate() {
        let mut checked = 0;
        for state in CallState::all() {
            for event in Event::all() {
                for gate in CallGate::all() {
                    checked += 1;
                    let Some(t) = step(state, event, gate) else {
                        continue;
                    };

                    // 1. Un appel ne démarre que sur un événement de l'utilisateur, depuis un état d'attente.
                    if t.action == Action::Dial {
                        assert!(event.is_user(), "{state:?} {event:?} {gate:?}");
                        assert!(
                            matches!(
                                state,
                                CallState::Idle | CallState::Proposed | CallState::NeedsOverride(_)
                            ),
                            "{state:?} {event:?} {gate:?}"
                        );
                    }
                    // 2. On n'entre dans « Connecting » que par un appel déclenché (et réciproquement).
                    assert_eq!(
                        t.next == CallState::Connecting,
                        t.action == Action::Dial,
                        "{state:?} {event:?} {gate:?}"
                    );
                    // 3. On n'entre dans « InCall » que depuis « Connecting », sur le signal de connexion.
                    if t.next == CallState::InCall {
                        assert_eq!(state, CallState::Connecting);
                        assert_eq!(event, CONNECTED);
                    }
                    // 4. L'assistante ne fait que proposer, depuis le repos et dans les disponibilités.
                    if matches!(event, Event::Assistant(_)) {
                        assert_eq!(state, CallState::Idle);
                        assert_eq!(gate, CallGate::Open);
                        assert_eq!(t.next, CallState::Proposed);
                        assert_eq!(t.action, Action::Nothing);
                    }
                    // 5. Un signal système ne démarre rien et ne contourne aucune confirmation.
                    if matches!(event, Event::System(_)) {
                        assert_ne!(t.action, Action::Dial);
                        assert!(!matches!(t.next, CallState::Connecting));
                    }
                    // 6. Hors disponibilité, la demande ne lance rien : elle réclame une confirmation.
                    if event == REQUEST {
                        match gate {
                            CallGate::Open => assert_eq!(t.action, Action::Dial),
                            CallGate::NeedsOverride(r) => {
                                assert_eq!(t.next, CallState::NeedsOverride(r));
                                assert_eq!(t.action, Action::Nothing);
                            }
                        }
                    }
                    // 7. La confirmation n'a d'effet que si elle répond à un avertissement.
                    if event == CONFIRM {
                        assert!(matches!(state, CallState::NeedsOverride(_)));
                    }
                }
            }
        }
        assert_eq!(checked, 8 * 8 * 5);
    }

    /// Depuis le repos, aucune suite d'événements de l'assistante ou du système n'atteint un appel.
    #[test]
    fn without_the_user_nothing_ever_gets_past_a_proposal() {
        let non_user: Vec<Event> = Event::all().into_iter().filter(|e| !e.is_user()).collect();
        let mut reached = BTreeSet::from([CallState::Idle.wire()]);
        let mut frontier = vec![CallState::Idle];
        while let Some(state) = frontier.pop() {
            for event in &non_user {
                for gate in CallGate::all() {
                    let (next, _) = run(state, *event, gate);
                    if reached.insert(next.wire()) {
                        frontier.push(next);
                    }
                }
            }
        }
        assert_eq!(
            reached,
            BTreeSet::from(["idle".to_owned(), "proposed".to_owned()])
        );
    }

    #[test]
    fn every_state_is_reachable_from_idle() {
        let mut reached = BTreeSet::from([CallState::Idle.wire()]);
        let mut frontier = vec![CallState::Idle];
        while let Some(state) = frontier.pop() {
            for event in Event::all() {
                for gate in CallGate::all() {
                    let (next, _) = run(state, event, gate);
                    if reached.insert(next.wire()) {
                        frontier.push(next);
                    }
                }
            }
        }
        let all: BTreeSet<String> = CallState::all().iter().map(|s| s.wire()).collect();
        assert_eq!(reached, all);
    }

    #[test]
    fn user_requests_a_call_and_hangs_up() {
        let gate = CallGate::Open;
        assert_eq!(
            run(CallState::Idle, REQUEST, gate),
            (CallState::Connecting, Action::Dial)
        );
        assert_eq!(
            run(CallState::Connecting, CONNECTED, gate),
            (CallState::InCall, Action::Nothing)
        );
        assert_eq!(
            run(CallState::InCall, HANG_UP, gate),
            (CallState::Idle, Action::Teardown(EndReason::HungUp))
        );
    }

    #[test]
    fn a_proposal_waits_for_the_user() {
        let gate = CallGate::Open;
        let (state, action) = run(CallState::Idle, PROPOSE, gate);
        assert_eq!((state, action), (CallState::Proposed, Action::Nothing));
        // Rien ne se passe tout seul : ni nouvelle proposition, ni signal système, ni raccrochage.
        for event in [PROPOSE, CONNECTED, LOST, HANG_UP, CONFIRM] {
            assert_eq!(
                run(state, event, gate),
                (CallState::Proposed, Action::Nothing)
            );
        }
        assert_eq!(
            run(state, REQUEST, gate),
            (CallState::Connecting, Action::Dial)
        );
        assert_eq!(
            run(state, DECLINE, gate),
            (CallState::Idle, Action::Nothing)
        );
        assert_eq!(
            run(state, EXPIRED, gate),
            (CallState::Idle, Action::Nothing)
        );
    }

    #[test]
    fn the_assistant_stays_quiet_outside_the_users_availability() {
        assert_eq!(
            run(CallState::Idle, PROPOSE, quiet()),
            (CallState::Idle, Action::Nothing)
        );
    }

    #[test]
    fn calling_outside_availability_needs_a_second_explicit_confirmation() {
        let (state, action) = run(CallState::Idle, REQUEST, quiet());
        assert_eq!(
            (state, action),
            (
                CallState::NeedsOverride(Reason::QuietHours),
                Action::Nothing
            )
        );
        assert_eq!(
            run(state, CONFIRM, quiet()),
            (CallState::Connecting, Action::Dial)
        );
        assert_eq!(
            run(state, DECLINE, quiet()),
            (CallState::Idle, Action::Nothing)
        );
        assert_eq!(
            run(state, EXPIRED, quiet()),
            (CallState::Idle, Action::Nothing)
        );
        // Redemander ne vaut pas confirmer.
        assert_eq!(
            run(state, REQUEST, CallGate::Open),
            (state, Action::Nothing)
        );
    }

    #[test]
    fn a_dropped_call_is_never_redialled_automatically() {
        let gate = CallGate::Open;
        let (state, action) = run(CallState::InCall, LOST, gate);
        assert_eq!(
            (state, action),
            (CallState::Idle, Action::Teardown(EndReason::ConnectionLost))
        );
        // Après la coupure, rien de ce qui peut arriver ensuite ne relance un appel.
        for event in [CONNECTED, LOST, EXPIRED, HANG_UP, DECLINE, CONFIRM] {
            assert_eq!(run(state, event, gate), (CallState::Idle, Action::Nothing));
        }
        assert_eq!(
            run(CallState::Connecting, LOST, gate),
            (
                CallState::Idle,
                Action::Teardown(EndReason::ConnectionFailed)
            )
        );
        assert_eq!(
            run(CallState::Connecting, HANG_UP, gate),
            (CallState::Idle, Action::Teardown(EndReason::Cancelled))
        );
    }

    #[test]
    fn wire_names_round_trip() {
        for state in CallState::all() {
            assert_eq!(CallState::from_wire(&state.wire()), Some(state));
        }
        for event in Event::all() {
            assert_eq!(Event::from_wire(&event.wire()), Some(event));
        }
        let actions = [Action::Nothing, Action::Dial]
            .into_iter()
            .chain(EndReason::ALL.iter().map(|r| Action::Teardown(*r)));
        for action in actions {
            assert_eq!(Action::from_wire(&action.wire()), Some(action));
        }
        assert_eq!(Event::from_wire("user.propose_call"), None);
        assert_eq!(Event::from_wire("request_call"), None);
        assert_eq!(CallState::from_wire("needs_override"), None);
        assert_eq!(Action::from_wire("teardown"), None);
    }
}
