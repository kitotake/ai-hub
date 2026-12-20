//! Machine à états de la conversation vocale — là où la règle « l'assistante ne parle ni n'écoute jamais de
//! sa propre initiative » devient une propriété du code, et non une simple consigne.
//!
//! Une conversation vocale est une suite de tours : l'utilisateur parle, la plateforme transcrit, le texte part
//! à l'assistante, sa réponse est lue à voix haute. Le noyau ne touche ni au micro ni au haut-parleur : il rend
//! l'état suivant et la liste des [`VoiceAction`] que la plateforme doit exécuter.
//!
//! Principe : le **micro ne s'ouvre** ([`VoiceAction::StartCapture`]) que sur un événement de l'**utilisateur**,
//! ou, en mode mains libres que l'utilisateur a choisi, juste après qu'une réponse qu'il a demandée a fini d'être
//! lue. L'assistante n'a qu'un événement, [`VoiceAssistantEvent::ReplyReady`], et il n'a d'effet que pendant
//! que le tour de l'utilisateur est en attente de réponse : une réponse tardive (tour annulé) ou non sollicitée
//! n'est **jamais** lue. Le système ne fait que rapporter ce que le moteur de parole a fait.
//!
//! ```text
//! Off          --user.start_voice (démarrage permis)---------> Ready                  (appuyer pour parler)
//!                                                              Listening + start_capture (mains libres)
//! Ready        --user.start_listening------------------------> Listening   + start_capture
//! Ready        --user.end_voice | system.idle_timeout--------> Off         + end_session
//! Listening    --user.stop_listening | system.utterance_limit-> Transcribing + finish_capture
//! Listening    --system.transcript_ready---------------------> Thinking     + finish_capture, send_transcript
//! Listening    --user.interrupt | system.transcript_empty |
//!                system.silence_timeout | system.permission_denied |
//!                system.engine_failed--------------------------> Ready        + abort_capture
//! Listening    --user.end_voice------------------------------> Off         + abort_capture, end_session
//! Transcribing --system.transcript_ready-----------------------> Thinking     + send_transcript
//! Transcribing --user.interrupt | system.transcript_empty |
//!                system.engine_failed--------------------------> Ready
//! Transcribing --user.end_voice--------------------------------> Off         + end_session
//! Thinking     --assistant.reply_ready-----------------------> Speaking    + speak
//! Thinking     --user.interrupt | system.engine_failed-------> Ready
//! Thinking     --user.end_voice------------------------------> Off         + end_session
//! Speaking     --system.speech_finished----------------------> Ready                  (appuyer pour parler)
//!                                                              Listening + start_capture (mains libres)
//! Speaking     --user.interrupt | system.engine_failed-------> Ready        + stop_speaking
//! Speaking     --user.start_listening------------------------> Listening   + stop_speaking, start_capture
//! Speaking     --user.end_voice------------------------------> Off         + stop_speaking, end_session
//! ```
//!
//! Tout le reste est ignoré. Aucune reprise automatique : après une panne du moteur, l'utilisateur reprend la
//! main (état `Ready`) ; même en mains libres, un silence referme le micro, et une conversation laissée de côté
//! se ferme toute seule.
//!
//! Les tests de ce module vérifient, sur **toutes** les combinaisons état × événement × mode × permission, que
//! le micro n'est ouvert que dans l'état `Listening`, que la parole n'est lancée que par une réponse attendue,
//! et que rien ne démarre sans l'utilisateur. Le même tableau (`contract/companion/voice-transitions.json`) est
//! rejoué par les autres langages.

use crate::voice::InputMode;
use serde::Serialize;

/// Sans parole détectée pendant ce délai, le micro se referme.
pub const SILENCE_TIMEOUT_SECS: u32 = 8;
/// Durée maximale d'une prise de parole : au-delà, on envoie ce qui a été dit.
pub const UTTERANCE_LIMIT_SECS: u32 = 60;
/// Une conversation vocale ouverte mais laissée sans activité pendant ce délai se ferme.
pub const IDLE_TIMEOUT_SECS: u32 = 300;

wire_enum! {
    /// Ce que fait l'utilisateur.
    pub enum VoiceUserEvent {
        /// Ouvre la conversation vocale.
        StartVoice => "start_voice",
        /// Appuie pour parler (ou touche le micro).
        StartListening => "start_listening",
        /// Relâche, ou touche à nouveau : il a fini de parler, on envoie.
        StopListening => "stop_listening",
        /// Coupe ce qui se passe : écoute, attente de réponse ou parole. Il reprend la main.
        Interrupt => "interrupt",
        /// Quitte la conversation vocale.
        EndVoice => "end_voice",
    }
}

wire_enum! {
    /// Ce que peut faire l'assistante : avoir une réponse prête. Elle ne lance ni n'écoute jamais.
    pub enum VoiceAssistantEvent {
        ReplyReady => "reply_ready",
    }
}

wire_enum! {
    /// Signaux techniques : ils décrivent ce que le moteur de parole a fait et ne démarrent jamais le micro
    /// (hors mains libres, voir plus haut).
    pub enum VoiceSystemEvent {
        /// La transcription finale est disponible.
        TranscriptReady => "transcript_ready",
        /// Le moteur s'est arrêté sans rien reconnaître.
        TranscriptEmpty => "transcript_empty",
        /// La lecture à voix haute est terminée.
        SpeechFinished => "speech_finished",
        /// Aucune parole pendant [`SILENCE_TIMEOUT_SECS`].
        SilenceTimeout => "silence_timeout",
        /// La prise de parole atteint [`UTTERANCE_LIMIT_SECS`].
        UtteranceLimit => "utterance_limit",
        /// Aucune activité pendant [`IDLE_TIMEOUT_SECS`].
        IdleTimeout => "idle_timeout",
        /// Le système a refusé l'accès au micro.
        PermissionDenied => "permission_denied",
        /// Le moteur de reconnaissance ou de lecture, ou la demande de réponse, a échoué.
        EngineFailed => "engine_failed",
    }
}

wire_enum! {
    /// État de la conversation vocale.
    pub enum VoiceState {
        /// Aucune conversation vocale.
        Off => "off",
        /// Ouverte, personne ne parle : le micro est fermé.
        Ready => "ready",
        /// Le micro est ouvert. C'est le seul état où il l'est.
        Listening => "listening",
        /// Le micro est fermé, on attend la transcription finale.
        Transcribing => "transcribing",
        /// Le texte est parti, on attend la réponse de l'assistante.
        Thinking => "thinking",
        /// La réponse est lue à voix haute.
        Speaking => "speaking",
    }
}

wire_enum! {
    /// Ce que la plateforme doit faire à la suite d'une transition.
    pub enum VoiceAction {
        /// Ouvrir le micro et lancer la reconnaissance. Jamais sans l'utilisateur.
        StartCapture => "start_capture",
        /// Fermer le micro et **garder** ce qui a été reconnu.
        FinishCapture => "finish_capture",
        /// Fermer le micro et **jeter** ce qui a été reconnu.
        AbortCapture => "abort_capture",
        /// Envoyer la transcription à l'assistante.
        SendTranscript => "send_transcript",
        /// Lire la réponse à voix haute.
        Speak => "speak",
        /// Couper la lecture en cours.
        StopSpeaking => "stop_speaking",
        /// Fermer la session : micro, lecture et moteurs libérés.
        EndSession => "end_session",
    }
}

/// Un événement, avec son origine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum VoiceEvent {
    User(VoiceUserEvent),
    Assistant(VoiceAssistantEvent),
    System(VoiceSystemEvent),
}

impl VoiceEvent {
    /// Tous les événements (utile aux tests exhaustifs).
    pub fn all() -> Vec<VoiceEvent> {
        VoiceUserEvent::ALL
            .iter()
            .map(|e| VoiceEvent::User(*e))
            .chain(
                VoiceAssistantEvent::ALL
                    .iter()
                    .map(|e| VoiceEvent::Assistant(*e)),
            )
            .chain(VoiceSystemEvent::ALL.iter().map(|e| VoiceEvent::System(*e)))
            .collect()
    }

    /// `<origine>.<nom>`, par exemple `user.start_listening`.
    pub fn wire(self) -> String {
        match self {
            VoiceEvent::User(e) => format!("user.{}", e.wire()),
            VoiceEvent::Assistant(e) => format!("assistant.{}", e.wire()),
            VoiceEvent::System(e) => format!("system.{}", e.wire()),
        }
    }

    pub fn from_wire(value: &str) -> Option<VoiceEvent> {
        match value.split_once('.')? {
            ("user", name) => VoiceUserEvent::from_wire(name).map(VoiceEvent::User),
            ("assistant", name) => VoiceAssistantEvent::from_wire(name).map(VoiceEvent::Assistant),
            ("system", name) => VoiceSystemEvent::from_wire(name).map(VoiceEvent::System),
            _ => None,
        }
    }

    pub fn is_user(self) -> bool {
        matches!(self, VoiceEvent::User(_))
    }
}

/// Résultat d'une transition acceptée.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Transition {
    pub next: VoiceState,
    pub actions: &'static [VoiceAction],
}

impl Transition {
    fn to(next: VoiceState) -> Transition {
        Transition { next, actions: &[] }
    }

    fn with(next: VoiceState, actions: &'static [VoiceAction]) -> Transition {
        Transition { next, actions }
    }

    /// Noms JSON des actions, dans l'ordre d'exécution.
    pub fn action_names(&self) -> Vec<&'static str> {
        self.actions.iter().map(|a| a.wire()).collect()
    }
}

/// Applique un événement. `None` : l'événement est ignoré et l'état ne change pas (signal tardif, doublon,
/// réponse non attendue…). C'est le comportement par défaut : tout ce qui n'est pas explicitement permis
/// ci-dessous est ignoré.
///
/// * `mode` : le mode de parole choisi par l'utilisateur ([`VoiceSettings::input_mode`](crate::voice::VoiceSettings));
/// * `may_start` : le démarrage est permis ([`readiness`](crate::voice::readiness) est `Ok`). Il ne compte que
///   pour `user.start_voice` depuis `Off`.
pub fn step(
    state: VoiceState,
    event: VoiceEvent,
    mode: InputMode,
    may_start: bool,
) -> Option<Transition> {
    use VoiceAction::{
        AbortCapture, EndSession, FinishCapture, SendTranscript, Speak, StartCapture, StopSpeaking,
    };
    use VoiceAssistantEvent::ReplyReady;
    use VoiceState::{Listening, Off, Ready, Speaking, Thinking, Transcribing};
    use VoiceSystemEvent::{
        EngineFailed, IdleTimeout, PermissionDenied, SilenceTimeout, SpeechFinished,
        TranscriptEmpty, TranscriptReady, UtteranceLimit,
    };
    use VoiceUserEvent::{EndVoice, Interrupt, StartListening, StartVoice, StopListening};
    use {VoiceEvent::Assistant, VoiceEvent::System, VoiceEvent::User};

    // Après une lecture terminée, ou à l'ouverture : on attend l'utilisateur, ou, en mains libres, on lui
    // redonne le micro.
    let open_turn = |mode: InputMode| match mode {
        InputMode::PushToTalk => Transition::to(Ready),
        InputMode::HandsFree => Transition::with(Listening, &[StartCapture]),
    };

    match (state, event) {
        // Ouverture : une action de l'utilisateur, et seulement si tout est en ordre.
        (Off, User(StartVoice)) if may_start => Some(open_turn(mode)),

        (Ready, User(StartListening)) => Some(Transition::with(Listening, &[StartCapture])),
        (Ready, User(EndVoice) | System(IdleTimeout)) => Some(Transition::with(Off, &[EndSession])),

        // Le micro est ouvert : toute sortie de cet état le referme.
        (Listening, User(StopListening) | System(UtteranceLimit)) => {
            Some(Transition::with(Transcribing, &[FinishCapture]))
        }
        (Listening, System(TranscriptReady)) => {
            Some(Transition::with(Thinking, &[FinishCapture, SendTranscript]))
        }
        (
            Listening,
            User(Interrupt)
            | System(TranscriptEmpty | SilenceTimeout | PermissionDenied | EngineFailed),
        ) => Some(Transition::with(Ready, &[AbortCapture])),
        (Listening, User(EndVoice)) => Some(Transition::with(Off, &[AbortCapture, EndSession])),

        // Le micro est fermé, on attend la transcription finale.
        (Transcribing, System(TranscriptReady)) => {
            Some(Transition::with(Thinking, &[SendTranscript]))
        }
        (Transcribing, User(Interrupt) | System(TranscriptEmpty | EngineFailed)) => {
            Some(Transition::to(Ready))
        }
        (Transcribing, User(EndVoice)) => Some(Transition::with(Off, &[EndSession])),

        // Le seul endroit où une parole démarre : la réponse au tour que l'utilisateur vient de jouer.
        (Thinking, Assistant(ReplyReady)) => Some(Transition::with(Speaking, &[Speak])),
        (Thinking, User(Interrupt) | System(EngineFailed)) => Some(Transition::to(Ready)),
        (Thinking, User(EndVoice)) => Some(Transition::with(Off, &[EndSession])),

        (Speaking, System(SpeechFinished)) => Some(open_turn(mode)),
        (Speaking, User(Interrupt) | System(EngineFailed)) => {
            Some(Transition::with(Ready, &[StopSpeaking]))
        }
        // Couper la parole en appuyant pour répondre.
        (Speaking, User(StartListening)) => {
            Some(Transition::with(Listening, &[StopSpeaking, StartCapture]))
        }
        (Speaking, User(EndVoice)) => Some(Transition::with(Off, &[StopSpeaking, EndSession])),

        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    const MODES: [InputMode; 2] = [InputMode::PushToTalk, InputMode::HandsFree];

    fn contexts() -> Vec<(VoiceState, VoiceEvent, InputMode, bool)> {
        let mut all = Vec::new();
        for state in VoiceState::ALL {
            for event in VoiceEvent::all() {
                for mode in MODES {
                    for may_start in [true, false] {
                        all.push((*state, event, mode, may_start));
                    }
                }
            }
        }
        all
    }

    fn user(e: VoiceUserEvent) -> VoiceEvent {
        VoiceEvent::User(e)
    }
    fn system(e: VoiceSystemEvent) -> VoiceEvent {
        VoiceEvent::System(e)
    }
    const REPLY: VoiceEvent = VoiceEvent::Assistant(VoiceAssistantEvent::ReplyReady);

    /// `(état, actions)` après un événement ; l'état ne change pas si l'événement est ignoré.
    fn run(
        state: VoiceState,
        event: VoiceEvent,
        mode: InputMode,
    ) -> (VoiceState, Vec<&'static str>) {
        match step(state, event, mode, true) {
            Some(t) => (t.next, t.action_names()),
            None => (state, vec![]),
        }
    }

    /// Les propriétés de sécurité, vérifiées sur les 6 états × 14 événements × 2 modes × 2 permissions.
    #[test]
    fn invariants_hold_for_every_state_event_mode_and_permission() {
        let mut checked = 0;
        for (state, event, mode, may_start) in contexts() {
            checked += 1;
            let Some(t) = step(state, event, mode, may_start) else {
                continue;
            };
            let at = format!("{state:?} {event:?} {mode:?} may_start={may_start}");
            let has = |a: VoiceAction| t.actions.contains(&a);

            // 0. Une transition change l'état : rester sur place, c'est « ignoré ».
            assert_ne!(t.next, state, "{at}");

            // 1. Le micro est ouvert si et seulement si l'état est « Listening ».
            let mic_before = state == VoiceState::Listening;
            let mic_after =
                (mic_before && !has(VoiceAction::FinishCapture) && !has(VoiceAction::AbortCapture))
                    || has(VoiceAction::StartCapture);
            assert_eq!(mic_after, t.next == VoiceState::Listening, "{at}");
            assert!(!(has(VoiceAction::StartCapture) && mic_before), "{at}");

            // 2. Même chose pour la parole (qui s'arrête d'elle-même sur « speech_finished »).
            let speaker_before = state == VoiceState::Speaking;
            let ended_by_itself = event == system(VoiceSystemEvent::SpeechFinished);
            let speaker_after =
                (speaker_before && !has(VoiceAction::StopSpeaking) && !ended_by_itself)
                    || has(VoiceAction::Speak);
            assert_eq!(speaker_after, t.next == VoiceState::Speaking, "{at}");

            // 3. Le micro ne s'ouvre que sur l'utilisateur, ou en mains libres après une lecture terminée.
            if has(VoiceAction::StartCapture) {
                let hands_free_turn = state == VoiceState::Speaking
                    && event == system(VoiceSystemEvent::SpeechFinished)
                    && mode == InputMode::HandsFree;
                assert!(event.is_user() || hands_free_turn, "{at}");
            }
            // 4. La parole ne démarre que sur la réponse attendue.
            if has(VoiceAction::Speak) {
                assert_eq!(state, VoiceState::Thinking, "{at}");
                assert_eq!(event, REPLY, "{at}");
            }
            // 5. Une réponse de l'assistante n'a d'effet que pendant l'attente de réponse.
            if matches!(event, VoiceEvent::Assistant(_)) {
                assert_eq!(state, VoiceState::Thinking, "{at}");
                assert_eq!(t.next, VoiceState::Speaking, "{at}");
            }
            // 6. Une transcription n'est envoyée qu'en entrant dans « Thinking », et inversement.
            assert_eq!(
                has(VoiceAction::SendTranscript),
                t.next == VoiceState::Thinking,
                "{at}"
            );
            if has(VoiceAction::SendTranscript) {
                assert_eq!(event, system(VoiceSystemEvent::TranscriptReady), "{at}");
            }
            // 7. On sort de « Off » par l'ouverture voulue et permise, et on y entre en fermant la session.
            if state == VoiceState::Off {
                assert_eq!(event, user(VoiceUserEvent::StartVoice), "{at}");
                assert!(may_start, "{at}");
            }
            assert_eq!(
                has(VoiceAction::EndSession),
                t.next == VoiceState::Off,
                "{at}"
            );
            // 8. Quitter la conversation ou la laisser expirer coupe tout.
            if event == user(VoiceUserEvent::EndVoice) {
                assert_eq!(t.next, VoiceState::Off, "{at}");
            }
        }
        assert_eq!(checked, 6 * 14 * 2 * 2);
    }

    /// Le mode et la permission n'ont d'effet qu'aux deux endroits prévus.
    #[test]
    fn mode_and_permission_matter_only_where_documented() {
        for (state, event, mode, may_start) in contexts() {
            let here = step(state, event, mode, may_start);
            let other_mode = if mode == InputMode::PushToTalk {
                InputMode::HandsFree
            } else {
                InputMode::PushToTalk
            };
            if !(matches!(
                (state, event),
                (
                    VoiceState::Off,
                    VoiceEvent::User(VoiceUserEvent::StartVoice)
                ) | (
                    VoiceState::Speaking,
                    VoiceEvent::System(VoiceSystemEvent::SpeechFinished)
                )
            )) {
                assert_eq!(here, step(state, event, other_mode, may_start));
            }
            if !(state == VoiceState::Off && event == user(VoiceUserEvent::StartVoice)) {
                assert_eq!(here, step(state, event, mode, !may_start));
            }
        }
    }

    #[test]
    fn at_rest_nothing_but_the_user_can_get_anywhere() {
        let non_user: Vec<VoiceEvent> = VoiceEvent::all()
            .into_iter()
            .filter(|e| !e.is_user())
            .collect();
        for mode in MODES {
            for (start, allowed) in [
                (VoiceState::Off, vec![VoiceState::Off]),
                (VoiceState::Ready, vec![VoiceState::Ready, VoiceState::Off]),
            ] {
                let mut reached = BTreeSet::from([start]);
                let mut frontier = vec![start];
                while let Some(state) = frontier.pop() {
                    for event in &non_user {
                        let (next, _) = run(state, *event, mode);
                        if reached.insert(next) {
                            frontier.push(next);
                        }
                    }
                }
                assert_eq!(reached, allowed.into_iter().collect(), "{start:?} {mode:?}");
            }
        }
    }

    #[test]
    fn every_state_is_reachable_from_off() {
        let mut reached = BTreeSet::from([VoiceState::Off]);
        let mut frontier = vec![VoiceState::Off];
        while let Some(state) = frontier.pop() {
            for event in VoiceEvent::all() {
                for mode in MODES {
                    let (next, _) = run(state, event, mode);
                    if reached.insert(next) {
                        frontier.push(next);
                    }
                }
            }
        }
        assert_eq!(reached, VoiceState::ALL.iter().copied().collect());
    }

    #[test]
    fn a_reply_is_spoken_only_while_the_users_turn_awaits_it() {
        for state in VoiceState::ALL {
            let spoken = step(*state, REPLY, InputMode::PushToTalk, true).is_some();
            assert_eq!(spoken, *state == VoiceState::Thinking, "{state:?}");
        }
    }

    #[test]
    fn push_to_talk_turn_from_start_to_finish() {
        let m = InputMode::PushToTalk;
        let mut state = VoiceState::Off;
        let mut play = |event: VoiceEvent, expect: VoiceState, actions: &[&str]| {
            let (next, done) = run(state, event, m);
            assert_eq!((next, done), (expect, actions.to_vec()), "{event:?}");
            state = next;
        };
        play(user(VoiceUserEvent::StartVoice), VoiceState::Ready, &[]);
        play(
            user(VoiceUserEvent::StartListening),
            VoiceState::Listening,
            &["start_capture"],
        );
        play(
            user(VoiceUserEvent::StopListening),
            VoiceState::Transcribing,
            &["finish_capture"],
        );
        play(
            system(VoiceSystemEvent::TranscriptReady),
            VoiceState::Thinking,
            &["send_transcript"],
        );
        play(REPLY, VoiceState::Speaking, &["speak"]);
        play(
            system(VoiceSystemEvent::SpeechFinished),
            VoiceState::Ready,
            &[],
        );
        play(
            user(VoiceUserEvent::EndVoice),
            VoiceState::Off,
            &["end_session"],
        );
    }

    #[test]
    fn hands_free_reopens_the_microphone_after_each_reply_but_a_silence_closes_it() {
        let m = InputMode::HandsFree;
        assert_eq!(
            run(VoiceState::Off, user(VoiceUserEvent::StartVoice), m),
            (VoiceState::Listening, vec!["start_capture"])
        );
        assert_eq!(
            run(
                VoiceState::Listening,
                system(VoiceSystemEvent::TranscriptReady),
                m
            ),
            (
                VoiceState::Thinking,
                vec!["finish_capture", "send_transcript"]
            )
        );
        assert_eq!(
            run(
                VoiceState::Speaking,
                system(VoiceSystemEvent::SpeechFinished),
                m
            ),
            (VoiceState::Listening, vec!["start_capture"])
        );
        // Personne ne parle : le micro se referme et on attend l'utilisateur. Pas de boucle d'écoute.
        let (state, actions) = run(
            VoiceState::Listening,
            system(VoiceSystemEvent::SilenceTimeout),
            m,
        );
        assert_eq!((state, actions), (VoiceState::Ready, vec!["abort_capture"]));
        assert_eq!(
            run(state, system(VoiceSystemEvent::IdleTimeout), m),
            (VoiceState::Off, vec!["end_session"])
        );
        // Rien ne rouvre le micro depuis « Ready » sans l'utilisateur.
        for event in VoiceEvent::all().into_iter().filter(|e| !e.is_user()) {
            assert_ne!(run(state, event, m).0, VoiceState::Listening, "{event:?}");
        }
    }

    #[test]
    fn the_user_can_cut_the_companion_off_by_button_or_by_talking() {
        for mode in MODES {
            assert_eq!(
                run(VoiceState::Speaking, user(VoiceUserEvent::Interrupt), mode),
                (VoiceState::Ready, vec!["stop_speaking"])
            );
            assert_eq!(
                run(
                    VoiceState::Speaking,
                    user(VoiceUserEvent::StartListening),
                    mode
                ),
                (
                    VoiceState::Listening,
                    vec!["stop_speaking", "start_capture"]
                )
            );
        }
    }

    #[test]
    fn a_cancelled_turn_never_speaks_its_late_reply() {
        let m = InputMode::PushToTalk;
        let (state, _) = run(VoiceState::Thinking, user(VoiceUserEvent::Interrupt), m);
        assert_eq!(state, VoiceState::Ready);
        assert_eq!(run(state, REPLY, m), (VoiceState::Ready, vec![]));
        // Une transcription arrivée après l'annulation est ignorée de la même façon.
        assert_eq!(
            run(state, system(VoiceSystemEvent::TranscriptReady), m),
            (VoiceState::Ready, vec![])
        );
    }

    #[test]
    fn failures_hand_control_back_to_the_user_without_retrying() {
        for mode in MODES {
            for (state, actions) in [
                (VoiceState::Listening, vec!["abort_capture"]),
                (VoiceState::Transcribing, vec![]),
                (VoiceState::Thinking, vec![]),
                (VoiceState::Speaking, vec!["stop_speaking"]),
            ] {
                assert_eq!(
                    run(state, system(VoiceSystemEvent::EngineFailed), mode),
                    (VoiceState::Ready, actions),
                    "{state:?} {mode:?}"
                );
            }
        }
        assert_eq!(
            run(
                VoiceState::Listening,
                system(VoiceSystemEvent::PermissionDenied),
                InputMode::HandsFree
            ),
            (VoiceState::Ready, vec!["abort_capture"])
        );
    }

    #[test]
    fn the_conversation_does_not_open_while_something_is_in_the_way() {
        for mode in MODES {
            assert_eq!(
                step(
                    VoiceState::Off,
                    user(VoiceUserEvent::StartVoice),
                    mode,
                    false
                ),
                None
            );
        }
        // Une fois ouverte, la permission n'est plus consultée.
        assert!(step(
            VoiceState::Ready,
            user(VoiceUserEvent::StartListening),
            InputMode::PushToTalk,
            false
        )
        .is_some());
    }

    #[test]
    fn wire_names_round_trip() {
        for event in VoiceEvent::all() {
            assert_eq!(VoiceEvent::from_wire(&event.wire()), Some(event));
        }
        assert_eq!(VoiceEvent::from_wire("assistant.start_listening"), None);
        assert_eq!(VoiceEvent::from_wire("start_voice"), None);
        assert_eq!(VoiceEvent::from_wire("user."), None);
        for state in VoiceState::ALL {
            assert_eq!(VoiceState::from_wire(state.wire()), Some(*state));
        }
        for action in VoiceAction::ALL {
            assert_eq!(VoiceAction::from_wire(action.wire()), Some(*action));
        }
    }
}
