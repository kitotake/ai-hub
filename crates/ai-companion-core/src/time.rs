//! Dates et heures « murales » de l'utilisateur, sans fuseau horaire ni horloge système.
//!
//! La plateforme convertit l'instant courant en heure locale de l'utilisateur et le passe au noyau sous la
//! forme d'un [`LocalMoment`] : le noyau reste déterministe et se teste sans simuler d'horloge.
//! Formats JSON : `AAAA-MM-JJ`, `HH:MM`, `AAAA-MM-JJTHH:MM` (chiffres ASCII uniquement).

use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt;

wire_enum! {
    /// Jour de la semaine, du lundi au dimanche.
    pub enum Weekday {
        Mon => "mon",
        Tue => "tue",
        Wed => "wed",
        Thu => "thu",
        Fri => "fri",
        Sat => "sat",
        Sun => "sun",
    }
}

/// Années acceptées : de quoi couvrir toute période d'indisponibilité réaliste, avec un format à 4 chiffres.
pub const MIN_YEAR: i32 = 2000;
pub const MAX_YEAR: i32 = 2999;

fn is_leap_year(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

fn days_in_month(year: i32, month: u8) -> u8 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        _ if is_leap_year(year) => 29,
        _ => 28,
    }
}

/// Exactement `len` chiffres ASCII (ni signe, ni espace, ni chiffres d'un autre alphabet).
fn digits(text: &str, len: usize) -> Option<u32> {
    if text.len() == len && text.bytes().all(|b| b.is_ascii_digit()) {
        text.parse().ok()
    } else {
        None
    }
}

/// Date calendaire valide (calendrier grégorien), ordonnée chronologiquement.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Date {
    year: i32,
    month: u8,
    day: u8,
}

impl Date {
    /// `None` si la date n'existe pas (30 février, mois 13, année hors plage…).
    pub fn new(year: i32, month: u8, day: u8) -> Option<Date> {
        let valid = (MIN_YEAR..=MAX_YEAR).contains(&year)
            && (1..=12).contains(&month)
            && (1..=days_in_month(year, month)).contains(&day);
        valid.then_some(Date { year, month, day })
    }

    pub fn year(self) -> i32 {
        self.year
    }

    pub fn month(self) -> u8 {
        self.month
    }

    pub fn day(self) -> u8 {
        self.day
    }

    /// Jour de la semaine (algorithme de Sakamoto, calendrier grégorien).
    pub fn weekday(self) -> Weekday {
        const OFFSETS: [i32; 12] = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
        let y = self.year - i32::from(self.month < 3);
        let offset = OFFSETS[usize::from(self.month) - 1];
        let sunday_first =
            (y + y / 4 - y / 100 + y / 400 + offset + i32::from(self.day)).rem_euclid(7);
        match sunday_first {
            0 => Weekday::Sun,
            1 => Weekday::Mon,
            2 => Weekday::Tue,
            3 => Weekday::Wed,
            4 => Weekday::Thu,
            5 => Weekday::Fri,
            _ => Weekday::Sat,
        }
    }

    /// `AAAA-MM-JJ` strict.
    pub fn parse(text: &str) -> Option<Date> {
        let year = digits(text.get(0..4)?, 4)?;
        let month = digits(text.get(5..7)?, 2)?;
        let day = digits(text.get(8..10)?, 2)?;
        if text.len() != 10 || text.get(4..5)? != "-" || text.get(7..8)? != "-" {
            return None;
        }
        Date::new(
            i32::try_from(year).ok()?,
            u8::try_from(month).ok()?,
            u8::try_from(day).ok()?,
        )
    }
}

impl fmt::Display for Date {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

/// Heure du jour, à la minute, de `00:00` à `23:59`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TimeOfDay(u16);

impl TimeOfDay {
    /// `None` à partir de 1440 minutes (la journée suivante).
    pub fn from_minutes(minutes: u16) -> Option<TimeOfDay> {
        (minutes < 1440).then_some(TimeOfDay(minutes))
    }

    /// Minutes écoulées depuis minuit.
    pub fn minutes(self) -> u16 {
        self.0
    }

    /// `HH:MM` strict (`24:00` et `7:05` sont refusés).
    pub fn parse(text: &str) -> Option<TimeOfDay> {
        let hours = digits(text.get(0..2)?, 2)?;
        let minutes = digits(text.get(3..5)?, 2)?;
        if text.len() != 5 || text.get(2..3)? != ":" || hours > 23 || minutes > 59 {
            return None;
        }
        TimeOfDay::from_minutes(u16::try_from(hours * 60 + minutes).ok()?)
    }
}

impl fmt::Display for TimeOfDay {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:02}:{:02}", self.0 / 60, self.0 % 60)
    }
}

/// Un instant local : une date et une heure murales. L'ordre est chronologique.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LocalMoment {
    pub date: Date,
    pub time: TimeOfDay,
}

impl LocalMoment {
    /// `AAAA-MM-JJTHH:MM` strict.
    pub fn parse(text: &str) -> Option<LocalMoment> {
        if text.len() != 16 || text.get(10..11)? != "T" {
            return None;
        }
        Some(LocalMoment {
            date: Date::parse(text.get(0..10)?)?,
            time: TimeOfDay::parse(text.get(11..16)?)?,
        })
    }
}

impl fmt::Display for LocalMoment {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}T{}", self.date, self.time)
    }
}

/// Sérialise en chaîne via `Display`, désérialise via `parse` (erreur serde si le format n'est pas respecté).
macro_rules! string_serde {
    ($ty:ty, $expected:literal) => {
        impl Serialize for $ty {
            fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.collect_str(self)
            }
        }

        impl<'de> Deserialize<'de> for $ty {
            fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                let raw = String::deserialize(deserializer)?;
                <$ty>::parse(&raw)
                    .ok_or_else(|| D::Error::custom(concat!("format attendu : ", $expected)))
            }
        }
    };
}

string_serde!(Date, "AAAA-MM-JJ");
string_serde!(TimeOfDay, "HH:MM");
string_serde!(LocalMoment, "AAAA-MM-JJTHH:MM");

#[cfg(test)]
mod tests {
    use super::*;

    fn date(year: i32, month: u8, day: u8) -> Date {
        Date::new(year, month, day).expect("date valide")
    }

    fn next_day(d: Date) -> Date {
        let (y, m, day) = (d.year(), d.month(), d.day());
        if day < days_in_month(y, m) {
            date(y, m, day + 1)
        } else if m < 12 {
            date(y, m + 1, 1)
        } else {
            date(y + 1, 1, 1)
        }
    }

    fn weekday_index(w: Weekday) -> usize {
        Weekday::ALL.iter().position(|x| *x == w).unwrap()
    }

    #[test]
    fn known_weekdays() {
        assert_eq!(date(2026, 12, 18).weekday(), Weekday::Fri);
        assert_eq!(date(2000, 1, 1).weekday(), Weekday::Sat);
        assert_eq!(date(2024, 2, 29).weekday(), Weekday::Thu);
        assert_eq!(date(2028, 2, 29).weekday(), Weekday::Tue);
        assert_eq!(date(2027, 1, 1).weekday(), Weekday::Fri);
    }

    #[test]
    fn weekday_advances_by_one_each_day_across_leap_years_and_centuries() {
        let mut current = date(2000, 1, 1);
        let start = weekday_index(Weekday::Sat);
        for n in 0..120_000_usize {
            assert_eq!(
                weekday_index(current.weekday()),
                (start + n) % 7,
                "écart au jour {n} ({current})"
            );
            current = next_day(current);
        }
    }

    #[test]
    fn rejects_dates_that_do_not_exist() {
        assert!(Date::new(2026, 2, 29).is_none());
        assert!(Date::new(2028, 2, 30).is_none());
        assert!(Date::new(2026, 13, 1).is_none());
        assert!(Date::new(2026, 0, 1).is_none());
        assert!(Date::new(2026, 4, 31).is_none());
        assert!(Date::new(1999, 12, 31).is_none());
        assert!(Date::new(3000, 1, 1).is_none());
        assert!(Date::new(2100, 2, 29).is_none());
        assert!(Date::new(2400, 2, 29).is_some());
    }

    #[test]
    fn parses_strictly() {
        assert_eq!(Date::parse("2026-12-18"), Some(date(2026, 12, 18)));
        for bad in [
            "2026-1-01",
            "2026/12/18",
            "2026-12-18 ",
            "2026-02-30",
            "26-12-18",
            "+026-12-18",
            "2026-12-1é",
            "",
        ] {
            assert_eq!(Date::parse(bad), None, "{bad:?}");
        }
        assert_eq!(TimeOfDay::parse("00:00").map(TimeOfDay::minutes), Some(0));
        assert_eq!(
            TimeOfDay::parse("23:59").map(TimeOfDay::minutes),
            Some(1439)
        );
        for bad in [
            "24:00",
            "7:05",
            "07:5",
            "07-05",
            "07:60",
            "٠٧:٠٥",
            "07:05 ",
            "",
        ] {
            assert_eq!(TimeOfDay::parse(bad), None, "{bad:?}");
        }
        assert!(LocalMoment::parse("2026-12-18T19:30").is_some());
        for bad in [
            "2026-12-18 19:30",
            "2026-12-18T24:00",
            "2026-12-18T19:30:00",
            "2026-12-18t19:30",
        ] {
            assert_eq!(LocalMoment::parse(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn moments_are_ordered_chronologically() {
        let a = LocalMoment::parse("2026-12-31T23:59").unwrap();
        let b = LocalMoment::parse("2027-01-01T00:00").unwrap();
        let c = LocalMoment::parse("2027-01-01T00:01").unwrap();
        assert!(a < b && b < c);
    }

    #[test]
    fn serde_round_trip_uses_the_string_formats() {
        let moment = LocalMoment::parse("2026-12-18T09:05").unwrap();
        let json = serde_json::to_string(&moment).unwrap();
        assert_eq!(json, "\"2026-12-18T09:05\"");
        assert_eq!(serde_json::from_str::<LocalMoment>(&json).unwrap(), moment);
        assert!(serde_json::from_str::<Date>("\"2026-02-30\"").is_err());
        assert!(serde_json::from_str::<TimeOfDay>("930").is_err());
    }

    #[test]
    fn weekday_vocabulary_is_monday_first() {
        let names: Vec<&str> = Weekday::ALL.iter().map(|w| w.wire()).collect();
        assert_eq!(names, ["mon", "tue", "wed", "thu", "fri", "sat", "sun"]);
        assert_eq!(Weekday::from_wire("sun"), Some(Weekday::Sun));
        assert_eq!(Weekday::from_wire("monday"), None);
    }
}
