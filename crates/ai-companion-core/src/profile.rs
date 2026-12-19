//! Profil du compagnon : type de relation et personnalisation (cahier des charges, §2).
//!
//! Deux protections sont codées ici plutôt que laissées à l'interface :
//!
//! * les relations **affectueuse** et **romantique** sont réservées aux adultes. « Compagne » et « compagnon »
//!   désignent un partenaire en français : par prudence les deux sont fermées aux mineurs ;
//! * l'âge est un **état fourni par la plateforme** ([`AgeStatus`]). Tant qu'il est `unknown`, il est traité
//!   comme « non adulte » (échec fermé). *Comment* on établit qu'un utilisateur est adulte reste une décision
//!   de produit à prendre : le noyau ne fait que refuser tant qu'elle n'est pas prise.
//!
//! Les personnalités passent par une liste fermée de traits (aucun trait de jalousie, de possessivité ou de
//! manipulation), conformément à « prévention de la dépendance affective ».

use crate::text::{char_count, clean_text};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

wire_enum! {
    /// Type de relation souhaité.
    pub enum Relationship {
        Friend => "friend",
        Confidant => "confidant",
        Affectionate => "affectionate",
        Romantic => "romantic",
        Neutral => "neutral",
    }
}

wire_enum! {
    /// Ce que la plateforme sait de l'âge de l'utilisateur.
    pub enum AgeStatus {
        Unknown => "unknown",
        Minor => "minor",
        Adult => "adult",
    }
}

wire_enum! {
    /// Niveau d'affection, du plus réservé au plus tendre (l'ordre de déclaration est l'ordre croissant).
    pub enum AffectionLevel {
        Low => "low",
        Medium => "medium",
        High => "high",
    }
}

wire_enum! {
    /// Traits de caractère proposés. Liste fermée, volontairement sans jalousie ni possessivité.
    pub enum Trait {
        Cheerful => "cheerful",
        Calm => "calm",
        Playful => "playful",
        Thoughtful => "thoughtful",
        Curious => "curious",
        Encouraging => "encouraging",
        Gentle => "gentle",
        Witty => "witty",
        Serious => "serious",
    }
}

wire_enum! {
    /// Manière de s'exprimer.
    pub enum SpeakingStyle {
        Casual => "casual",
        Warm => "warm",
        Formal => "formal",
    }
}

wire_enum! {
    /// Longueur souhaitée des réponses.
    pub enum ReplyLength {
        Short => "short",
        Medium => "medium",
        Long => "long",
    }
}

wire_enum! {
    /// Pourquoi un profil est refusé. Ordre des vérifications : nom, histoire, traits, surnoms, centres
    /// d'intérêt, relation, plafond d'affection.
    pub enum ProfileError {
        InvalidName => "invalid_name",
        BackstoryTooLong => "backstory_too_long",
        TooManyTraits => "too_many_traits",
        DuplicateTrait => "duplicate_trait",
        TooManyNicknames => "too_many_nicknames",
        InvalidNickname => "invalid_nickname",
        TooManyInterests => "too_many_interests",
        InvalidInterest => "invalid_interest",
        RequiresAdult => "requires_adult",
        AffectionTooHigh => "affection_too_high",
    }
}

impl Relationship {
    /// Affectueuse et romantique sont réservées aux adultes.
    pub fn requires_adult(self) -> bool {
        matches!(self, Relationship::Affectionate | Relationship::Romantic)
    }

    /// Relations ouvertes à un utilisateur selon son âge connu.
    pub fn allowed_for(age: AgeStatus) -> Vec<Relationship> {
        Relationship::ALL
            .iter()
            .copied()
            .filter(|r| age == AgeStatus::Adult || !r.requires_adult())
            .collect()
    }
}

impl AffectionLevel {
    /// Niveau maximal : « élevé » est réservé aux adultes (un ami très attaché reste un risque de dépendance
    /// pour un mineur).
    pub fn cap_for(age: AgeStatus) -> AffectionLevel {
        if age == AgeStatus::Adult {
            AffectionLevel::High
        } else {
            AffectionLevel::Medium
        }
    }
}

pub const MAX_NAME_CHARS: usize = 40;
pub const MAX_BACKSTORY_CHARS: usize = 300;
pub const MAX_TRAITS: usize = 4;
pub const MAX_NICKNAMES: usize = 5;
pub const MAX_NICKNAME_CHARS: usize = 30;
pub const MAX_INTERESTS: usize = 10;
pub const MAX_INTEREST_CHARS: usize = 40;

/// Préférences de conversation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConversationPrefs {
    pub reply_length: ReplyLength,
    pub use_emoji: bool,
}

/// Profil du compagnon, tel que saisi par l'utilisateur. Appeler [`CompanionProfile::normalize`] avant tout
/// usage : il nettoie les textes et applique les protections liées à l'âge.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CompanionProfile {
    /// Prénom du compagnon.
    pub name: String,
    /// Identité fictive, en quelques phrases.
    pub backstory: Option<String>,
    pub relationship: Relationship,
    pub traits: Vec<Trait>,
    pub affection: AffectionLevel,
    pub style: SpeakingStyle,
    /// Surnoms que le compagnon donne à l'utilisateur.
    pub nicknames: Vec<String>,
    pub interests: Vec<String>,
    pub conversation: ConversationPrefs,
}

/// Texte nettoyé de 1 à `max_chars` caractères, sinon `None`.
fn bounded(raw: &str, max_chars: usize) -> Option<String> {
    let text = clean_text(raw);
    (1..=max_chars).contains(&char_count(&text)).then_some(text)
}

fn bounded_list(items: &[String], max_chars: usize) -> Option<Vec<String>> {
    items.iter().map(|item| bounded(item, max_chars)).collect()
}

impl CompanionProfile {
    /// Nettoie le profil et vérifie qu'il est permis pour cet âge. Un profil déjà normalisé reste inchangé.
    pub fn normalize(mut self, age: AgeStatus) -> Result<CompanionProfile, ProfileError> {
        self.name = bounded(&self.name, MAX_NAME_CHARS).ok_or(ProfileError::InvalidName)?;

        self.backstory = match self.backstory.as_deref().map(clean_text) {
            Some(text) if char_count(&text) > MAX_BACKSTORY_CHARS => {
                return Err(ProfileError::BackstoryTooLong)
            }
            Some(text) if !text.is_empty() => Some(text),
            _ => None,
        };

        if self.traits.len() > MAX_TRAITS {
            return Err(ProfileError::TooManyTraits);
        }
        let distinct: BTreeSet<Trait> = self.traits.iter().copied().collect();
        if distinct.len() != self.traits.len() {
            return Err(ProfileError::DuplicateTrait);
        }

        if self.nicknames.len() > MAX_NICKNAMES {
            return Err(ProfileError::TooManyNicknames);
        }
        self.nicknames = bounded_list(&self.nicknames, MAX_NICKNAME_CHARS)
            .ok_or(ProfileError::InvalidNickname)?;

        if self.interests.len() > MAX_INTERESTS {
            return Err(ProfileError::TooManyInterests);
        }
        self.interests = bounded_list(&self.interests, MAX_INTEREST_CHARS)
            .ok_or(ProfileError::InvalidInterest)?;

        if self.relationship.requires_adult() && age != AgeStatus::Adult {
            return Err(ProfileError::RequiresAdult);
        }
        if self.affection > AffectionLevel::cap_for(age) {
            return Err(ProfileError::AffectionTooHigh);
        }
        Ok(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> CompanionProfile {
        CompanionProfile {
            name: "Léa".to_owned(),
            backstory: None,
            relationship: Relationship::Friend,
            traits: vec![Trait::Cheerful, Trait::Curious],
            affection: AffectionLevel::Medium,
            style: SpeakingStyle::Casual,
            nicknames: vec!["Mon chat".to_owned()],
            interests: vec!["cinéma".to_owned(), "randonnée".to_owned()],
            conversation: ConversationPrefs {
                reply_length: ReplyLength::Medium,
                use_emoji: true,
            },
        }
    }

    #[test]
    fn a_clean_profile_is_unchanged_for_every_age() {
        for age in AgeStatus::ALL {
            assert_eq!(sample().normalize(*age), Ok(sample()));
        }
    }

    #[test]
    fn texts_are_cleaned() {
        let mut profile = sample();
        profile.name = "  Léa\u{200B}   Martin ".to_owned();
        profile.backstory = Some("  \u{200B} ".to_owned());
        profile.nicknames = vec!["  Mon\tchat ".to_owned()];
        let normalized = profile.normalize(AgeStatus::Adult).unwrap();
        assert_eq!(normalized.name, "Léa Martin");
        assert_eq!(normalized.backstory, None);
        assert_eq!(normalized.nicknames, ["Mon chat"]);
    }

    #[test]
    fn affectionate_and_romantic_relationships_are_for_adults_only() {
        for relationship in [Relationship::Affectionate, Relationship::Romantic] {
            let mut profile = sample();
            profile.relationship = relationship;
            for age in [AgeStatus::Minor, AgeStatus::Unknown] {
                assert_eq!(
                    profile.clone().normalize(age),
                    Err(ProfileError::RequiresAdult)
                );
            }
            assert!(profile.normalize(AgeStatus::Adult).is_ok());
        }
        for age in [AgeStatus::Minor, AgeStatus::Unknown] {
            assert_eq!(
                Relationship::allowed_for(age),
                [
                    Relationship::Friend,
                    Relationship::Confidant,
                    Relationship::Neutral
                ]
            );
        }
        assert_eq!(Relationship::allowed_for(AgeStatus::Adult).len(), 5);
    }

    #[test]
    fn high_affection_is_for_adults_only() {
        let mut profile = sample();
        profile.affection = AffectionLevel::High;
        for age in [AgeStatus::Minor, AgeStatus::Unknown] {
            assert_eq!(
                profile.clone().normalize(age),
                Err(ProfileError::AffectionTooHigh)
            );
        }
        assert!(profile.normalize(AgeStatus::Adult).is_ok());
    }

    #[test]
    fn the_age_gate_comes_before_the_affection_cap() {
        let mut profile = sample();
        profile.relationship = Relationship::Romantic;
        profile.affection = AffectionLevel::High;
        assert_eq!(
            profile.normalize(AgeStatus::Minor),
            Err(ProfileError::RequiresAdult)
        );
    }

    #[test]
    fn limits_are_enforced_at_their_boundaries() {
        let with = |f: &dyn Fn(&mut CompanionProfile)| {
            let mut p = sample();
            f(&mut p);
            p.normalize(AgeStatus::Adult)
        };
        assert!(with(&|p| p.name = "é".repeat(MAX_NAME_CHARS)).is_ok());
        assert_eq!(
            with(&|p| p.name = "é".repeat(MAX_NAME_CHARS + 1)),
            Err(ProfileError::InvalidName)
        );
        assert_eq!(
            with(&|p| p.name = " \u{200B} ".to_owned()),
            Err(ProfileError::InvalidName)
        );
        assert!(with(&|p| p.backstory = Some("x".repeat(MAX_BACKSTORY_CHARS))).is_ok());
        assert_eq!(
            with(&|p| p.backstory = Some("x".repeat(MAX_BACKSTORY_CHARS + 1))),
            Err(ProfileError::BackstoryTooLong)
        );
        assert_eq!(
            with(&|p| p.traits = Trait::ALL[..5].to_vec()),
            Err(ProfileError::TooManyTraits)
        );
        assert_eq!(
            with(&|p| p.traits = vec![Trait::Calm, Trait::Calm]),
            Err(ProfileError::DuplicateTrait)
        );
        assert_eq!(
            with(&|p| p.nicknames = vec!["a".to_owned(); 6]),
            Err(ProfileError::TooManyNicknames)
        );
        assert_eq!(
            with(&|p| p.nicknames = vec!["x".repeat(MAX_NICKNAME_CHARS + 1)]),
            Err(ProfileError::InvalidNickname)
        );
        assert_eq!(
            with(&|p| p.nicknames = vec!["   ".to_owned()]),
            Err(ProfileError::InvalidNickname)
        );
        assert_eq!(
            with(&|p| p.interests = vec!["a".to_owned(); 11]),
            Err(ProfileError::TooManyInterests)
        );
        assert_eq!(
            with(&|p| p.interests = vec!["x".repeat(MAX_INTEREST_CHARS + 1)]),
            Err(ProfileError::InvalidInterest)
        );
    }

    #[test]
    fn no_trait_encourages_possessiveness_or_manipulation() {
        for t in Trait::ALL {
            let name = t.wire();
            for banned in ["jealous", "possessive", "clingy", "manipulative", "guilt"] {
                assert!(!name.contains(banned), "{name}");
            }
        }
    }
}
