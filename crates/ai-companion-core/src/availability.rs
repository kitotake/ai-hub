//! Disponibilités de l'utilisateur : jours, horaires préférés, périodes d'indisponibilité, heures
//! silencieuses et autorisations de notifications.
//!
//! Règle centrale du cahier des charges : ces réglages **encadrent** les appels demandés et les rappels
//! autorisés ; ils ne donnent **jamais** à l'IA le droit d'appeler spontanément (voir [`crate::call`]).
//!
//! Priorité quand plusieurs raisons s'appliquent en même temps (ordre de déclaration de [`Reason`]) :
//! période d'indisponibilité, heures silencieuses, jour non disponible, hors horaires préférés.

use crate::time::{LocalMoment, TimeOfDay, Weekday};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::iter::once;

wire_enum! {
    /// Pourquoi l'utilisateur n'est pas disponible à un instant donné.
    /// L'ordre de déclaration est l'ordre de priorité.
    pub enum Reason {
        UnavailablePeriod => "unavailable_period",
        QuietHours => "quiet_hours",
        DayNotAvailable => "day_not_available",
        OutsidePreferredWindows => "outside_preferred_windows",
    }
}

wire_enum! {
    /// Type de notification que l'utilisateur peut autoriser.
    /// Il n'existe volontairement aucun type « appel » : une notification n'est jamais un appel.
    pub enum NotificationKind {
        Reminder => "reminder",
        Encouragement => "encouragement",
    }
}

wire_enum! {
    /// Raison pour laquelle une configuration de disponibilités est refusée.
    pub enum AvailabilityError {
        TooManyWindows => "too_many_windows",
        TooManyPeriods => "too_many_periods",
        WindowOrder => "window_order",
        PeriodOrder => "period_order",
        QuietHoursEmpty => "quiet_hours_empty",
    }
}

/// Plage horaire préférée, de `start` (inclus) à `end` (exclu) le même jour : `start < end`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TimeWindow {
    pub start: TimeOfDay,
    pub end: TimeOfDay,
}

/// Heures silencieuses, de `start` (inclus) à `end` (exclu). La plage peut passer minuit
/// (`23:00` → `07:00`) ; `start == end` est refusé, car ambigu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QuietHours {
    pub start: TimeOfDay,
    pub end: TimeOfDay,
}

impl QuietHours {
    pub fn contains(self, time: TimeOfDay) -> bool {
        if self.start < self.end {
            (self.start..self.end).contains(&time)
        } else {
            // Plage passant minuit : silencieux partout sauf dans [end, start[.
            !(self.end..self.start).contains(&time)
        }
    }
}

/// Période d'indisponibilité, de `from` (inclus) à `to` (exclu) : `from < to`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UnavailablePeriod {
    pub from: LocalMoment,
    pub to: LocalMoment,
}

/// Ce que l'utilisateur autorise comme notifications. Tout est refusé par défaut.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NotificationPrefs {
    pub reminders: bool,
    pub encouragements: bool,
}

impl NotificationPrefs {
    pub fn authorizes(self, kind: NotificationKind) -> bool {
        match kind {
            NotificationKind::Reminder => self.reminders,
            NotificationKind::Encouragement => self.encouragements,
        }
    }
}

/// Décision prise au moment où un appel est demandé ou proposé.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CallGate {
    /// Dans la disponibilité déclarée : la demande suit son cours.
    Open,
    /// Hors disponibilité : une confirmation explicite supplémentaire est nécessaire.
    NeedsOverride(Reason),
}

impl CallGate {
    /// `open` ou `needs_override:<raison>`.
    pub fn wire(self) -> String {
        match self {
            CallGate::Open => "open".to_owned(),
            CallGate::NeedsOverride(reason) => format!("needs_override:{}", reason.wire()),
        }
    }

    pub fn from_wire(value: &str) -> Option<CallGate> {
        match value.split_once(':') {
            None if value == "open" => Some(CallGate::Open),
            Some(("needs_override", reason)) => {
                Reason::from_wire(reason).map(CallGate::NeedsOverride)
            }
            _ => None,
        }
    }

    /// Toutes les décisions possibles (utile aux tests exhaustifs).
    pub fn all() -> Vec<CallGate> {
        once(CallGate::Open)
            .chain(Reason::ALL.iter().map(|r| CallGate::NeedsOverride(*r)))
            .collect()
    }
}

/// Pourquoi une notification ne peut pas partir maintenant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NotifyDenied {
    /// L'utilisateur n'a pas autorisé ce type de notification.
    NotAuthorized,
    /// Autorisée, mais pas à cet instant.
    Blocked(Reason),
}

impl NotifyDenied {
    pub fn wire(self) -> &'static str {
        match self {
            NotifyDenied::NotAuthorized => "not_authorized",
            NotifyDenied::Blocked(reason) => reason.wire(),
        }
    }
}

/// Réglages de disponibilité. Appeler [`Availability::validate`] après toute désérialisation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Availability {
    /// Jours disponibles. Vide : jamais disponible.
    pub days: BTreeSet<Weekday>,
    /// Horaires préférés les jours disponibles. Vide : toute la journée.
    pub preferred_windows: Vec<TimeWindow>,
    pub unavailable: Vec<UnavailablePeriod>,
    pub quiet_hours: Option<QuietHours>,
    pub notifications: NotificationPrefs,
}

impl Default for Availability {
    /// Tous les jours, toute la journée, aucune période bloquée, aucune notification autorisée.
    fn default() -> Self {
        Availability {
            days: Weekday::ALL.iter().copied().collect(),
            preferred_windows: Vec::new(),
            unavailable: Vec::new(),
            quiet_hours: None,
            notifications: NotificationPrefs::default(),
        }
    }
}

impl Availability {
    pub const MAX_WINDOWS: usize = 8;
    pub const MAX_PERIODS: usize = 50;

    pub fn validate(&self) -> Result<(), AvailabilityError> {
        if self.preferred_windows.len() > Self::MAX_WINDOWS {
            return Err(AvailabilityError::TooManyWindows);
        }
        if self.unavailable.len() > Self::MAX_PERIODS {
            return Err(AvailabilityError::TooManyPeriods);
        }
        if self.preferred_windows.iter().any(|w| w.start >= w.end) {
            return Err(AvailabilityError::WindowOrder);
        }
        if self.unavailable.iter().any(|p| p.from >= p.to) {
            return Err(AvailabilityError::PeriodOrder);
        }
        if self.quiet_hours.is_some_and(|q| q.start == q.end) {
            return Err(AvailabilityError::QuietHoursEmpty);
        }
        Ok(())
    }

    /// `None` si l'utilisateur est disponible à cet instant, sinon la raison prioritaire.
    pub fn blocking_reason(&self, now: LocalMoment) -> Option<Reason> {
        if self
            .unavailable
            .iter()
            .any(|p| (p.from..p.to).contains(&now))
        {
            return Some(Reason::UnavailablePeriod);
        }
        if self.quiet_hours.is_some_and(|q| q.contains(now.time)) {
            return Some(Reason::QuietHours);
        }
        if !self.days.contains(&now.date.weekday()) {
            return Some(Reason::DayNotAvailable);
        }
        let in_a_window = self
            .preferred_windows
            .iter()
            .any(|w| (w.start..w.end).contains(&now.time));
        if !self.preferred_windows.is_empty() && !in_a_window {
            return Some(Reason::OutsidePreferredWindows);
        }
        None
    }

    /// Décision pour un appel demandé (ou proposé) à cet instant.
    pub fn call_gate(&self, now: LocalMoment) -> CallGate {
        match self.blocking_reason(now) {
            None => CallGate::Open,
            Some(reason) => CallGate::NeedsOverride(reason),
        }
    }

    /// Une notification de ce type peut-elle partir maintenant ? Il faut l'autorisation de l'utilisateur
    /// **et** qu'il soit disponible. Une notification n'ouvre jamais d'appel.
    pub fn may_notify(&self, kind: NotificationKind, now: LocalMoment) -> Result<(), NotifyDenied> {
        if !self.notifications.authorizes(kind) {
            return Err(NotifyDenied::NotAuthorized);
        }
        match self.blocking_reason(now) {
            None => Ok(()),
            Some(reason) => Err(NotifyDenied::Blocked(reason)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str) -> LocalMoment {
        LocalMoment::parse(text).expect("instant valide")
    }

    fn t(text: &str) -> TimeOfDay {
        TimeOfDay::parse(text).expect("heure valide")
    }

    fn window(start: &str, end: &str) -> TimeWindow {
        TimeWindow {
            start: t(start),
            end: t(end),
        }
    }

    fn quiet(start: &str, end: &str) -> QuietHours {
        QuietHours {
            start: t(start),
            end: t(end),
        }
    }

    fn period(from: &str, to: &str) -> UnavailablePeriod {
        UnavailablePeriod {
            from: at(from),
            to: at(to),
        }
    }

    #[test]
    fn default_is_open_all_week_and_authorizes_no_notification() {
        let availability = Availability::default();
        assert_eq!(availability.validate(), Ok(()));
        for instant in ["2026-12-18T10:00", "2026-12-20T03:00", "2026-12-21T23:59"] {
            assert_eq!(availability.call_gate(at(instant)), CallGate::Open);
        }
        assert_eq!(
            availability.may_notify(NotificationKind::Reminder, at("2026-12-18T10:00")),
            Err(NotifyDenied::NotAuthorized)
        );
    }

    #[test]
    fn windows_include_their_start_and_exclude_their_end() {
        let availability = Availability {
            preferred_windows: vec![window("18:00", "22:30")],
            ..Availability::default()
        };
        let gate = |instant: &str| availability.call_gate(at(instant));
        let outside = CallGate::NeedsOverride(Reason::OutsidePreferredWindows);
        assert_eq!(gate("2026-12-18T17:59"), outside);
        assert_eq!(gate("2026-12-18T18:00"), CallGate::Open);
        assert_eq!(gate("2026-12-18T22:29"), CallGate::Open);
        assert_eq!(gate("2026-12-18T22:30"), outside);
    }

    #[test]
    fn quiet_hours_may_cross_midnight() {
        let night = quiet("23:00", "07:00");
        assert!(night.contains(t("23:00")));
        assert!(night.contains(t("00:00")));
        assert!(night.contains(t("06:59")));
        assert!(!night.contains(t("07:00")));
        assert!(!night.contains(t("12:00")));
        assert!(!night.contains(t("22:59")));
    }

    #[test]
    fn quiet_hours_within_one_day() {
        let nap = quiet("13:00", "15:00");
        assert!(!nap.contains(t("12:59")));
        assert!(nap.contains(t("13:00")));
        assert!(nap.contains(t("14:59")));
        assert!(!nap.contains(t("15:00")));
    }

    #[test]
    fn unavailable_period_is_half_open() {
        let availability = Availability {
            unavailable: vec![period("2026-12-24T00:00", "2026-12-27T00:00")],
            ..Availability::default()
        };
        let reason = |instant: &str| availability.blocking_reason(at(instant));
        assert_eq!(reason("2026-12-23T23:59"), None);
        assert_eq!(reason("2026-12-24T00:00"), Some(Reason::UnavailablePeriod));
        assert_eq!(reason("2026-12-26T23:59"), Some(Reason::UnavailablePeriod));
        assert_eq!(reason("2026-12-27T00:00"), None);
    }

    #[test]
    fn reasons_follow_the_documented_priority() {
        // Samedi 2026-12-19 à 03:00 : dans une période bloquée, en heures silencieuses, jour non disponible
        // et hors horaires préférés — les quatre raisons s'appliquent.
        let mut availability = Availability {
            days: [Weekday::Mon].into_iter().collect(),
            preferred_windows: vec![window("18:00", "20:00")],
            unavailable: vec![period("2026-12-19T00:00", "2026-12-20T00:00")],
            quiet_hours: Some(quiet("23:00", "07:00")),
            notifications: NotificationPrefs::default(),
        };
        let now = at("2026-12-19T03:00");
        assert_eq!(
            availability.blocking_reason(now),
            Some(Reason::UnavailablePeriod)
        );
        availability.unavailable.clear();
        assert_eq!(availability.blocking_reason(now), Some(Reason::QuietHours));
        availability.quiet_hours = None;
        assert_eq!(
            availability.blocking_reason(now),
            Some(Reason::DayNotAvailable)
        );
        availability.days = Weekday::ALL.iter().copied().collect();
        assert_eq!(
            availability.blocking_reason(now),
            Some(Reason::OutsidePreferredWindows)
        );
        availability.preferred_windows.clear();
        assert_eq!(availability.blocking_reason(now), None);
    }

    #[test]
    fn no_available_day_means_never_available() {
        let availability = Availability {
            days: BTreeSet::new(),
            ..Availability::default()
        };
        assert_eq!(
            availability.call_gate(at("2026-12-18T10:00")),
            CallGate::NeedsOverride(Reason::DayNotAvailable)
        );
    }

    #[test]
    fn a_notification_needs_authorization_then_availability() {
        let availability = Availability {
            quiet_hours: Some(quiet("22:00", "07:00")),
            notifications: NotificationPrefs {
                reminders: true,
                encouragements: false,
            },
            ..Availability::default()
        };
        assert_eq!(
            availability.may_notify(NotificationKind::Reminder, at("2026-12-18T12:00")),
            Ok(())
        );
        assert_eq!(
            availability.may_notify(NotificationKind::Reminder, at("2026-12-18T23:00")),
            Err(NotifyDenied::Blocked(Reason::QuietHours))
        );
        assert_eq!(
            availability.may_notify(NotificationKind::Encouragement, at("2026-12-18T12:00")),
            Err(NotifyDenied::NotAuthorized)
        );
    }

    #[test]
    fn validation_refuses_inconsistent_settings() {
        let base = Availability::default();
        let with = |f: &dyn Fn(&mut Availability)| {
            let mut a = base.clone();
            f(&mut a);
            a.validate()
        };
        assert_eq!(
            with(&|a| a.preferred_windows = vec![window("18:00", "18:00")]),
            Err(AvailabilityError::WindowOrder)
        );
        assert_eq!(
            with(&|a| a.preferred_windows = vec![window("22:00", "07:00")]),
            Err(AvailabilityError::WindowOrder)
        );
        assert_eq!(
            with(&|a| a.unavailable = vec![period("2026-12-24T10:00", "2026-12-24T10:00")]),
            Err(AvailabilityError::PeriodOrder)
        );
        assert_eq!(
            with(&|a| a.quiet_hours = Some(quiet("22:00", "22:00"))),
            Err(AvailabilityError::QuietHoursEmpty)
        );
        assert_eq!(
            with(&|a| a.preferred_windows = vec![window("08:00", "09:00"); 9]),
            Err(AvailabilityError::TooManyWindows)
        );
        assert_eq!(
            with(&|a| a.unavailable = vec![period("2026-12-24T00:00", "2026-12-25T00:00"); 51]),
            Err(AvailabilityError::TooManyPeriods)
        );
    }

    #[test]
    fn gate_wire_round_trips() {
        for gate in CallGate::all() {
            assert_eq!(CallGate::from_wire(&gate.wire()), Some(gate));
        }
        assert_eq!(CallGate::from_wire("open:quiet_hours"), None);
        assert_eq!(CallGate::from_wire("needs_override"), None);
        assert_eq!(CallGate::from_wire("needs_override:nope"), None);
    }
}
