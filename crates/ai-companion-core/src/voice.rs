//! Voix du compagnon : le choix de la voix, les réglages, et ce qu'il faut pour qu'une conversation vocale
//! puisse démarrer (cahier des charges, phase 4).
//!
//! Le noyau ne parle ni n'écoute. La plateforme (Web Speech dans l'interface, `TextToSpeech` et
//! `SpeechRecognizer` sous Android) annonce ce qu'elle sait faire ([`VoiceCapabilities`]), exécute ce que le
//! noyau décide et rapporte ce qui s'est passé. Quatre protections sont codées ici plutôt que laissées à
//! l'interface :
//!
//! * **le traitement en ligne est refusé par défaut.** Tant que l'utilisateur ne l'a pas accepté
//!   ([`VoiceSettings::allow_cloud`]), aucune voix « en ligne » n'est proposée ni choisie, et une
//!   reconnaissance vocale en ligne est refusée : le texte à lire, ou l'audio du micro, quitterait l'appareil ;
//! * **l'information d'abord.** Aucune conversation vocale ne démarre avant que l'utilisateur ait lu
//!   l'information de la version courante ([`NOTICE_VERSION`]) : il parle à une IA, la voix est synthétique, et
//!   voici où sa voix est traitée. Si ce texte change sur le fond, la version change et l'information est
//!   redemandée ;
//! * **jamais deux sessions audio à la fois** : pendant un appel, la conversation vocale est refusée ;
//! * **la parole n'est jamais spontanée** : [`may_read_aloud`] ne lit que la réponse à un message de
//!   l'utilisateur, jamais un rappel ni un message que l'assistante aurait écrit de son propre chef. Pour la
//!   conversation vocale elle-même, voir [`crate::voice_session`].
//!
//! L'audio n'est jamais conservé : il n'existe ni réglage ni champ pour cela.
//!
//! La voix ne dit rien de la relation : elle n'ouvre aucune option réservée aux adultes. Le noyau ne connaît pas
//! l'âge apparent d'une voix ; une plateforme qui le sait (catalogue d'un fournisseur) doit écarter elle-même les
//! voix d'enfant de la liste qu'elle annonce.

use serde::{Deserialize, Serialize};

wire_enum! {
    /// Où la parole est traitée.
    pub enum Processing {
        /// Sur l'appareil : ni le texte ni l'audio ne partent vers un service en ligne.
        OnDevice => "on_device",
        /// Par un service en ligne : le texte à lire, ou l'audio du micro, quitte l'appareil.
        Cloud => "cloud",
    }
}

wire_enum! {
    /// Qualité annoncée d'une voix (l'ordre de déclaration est l'ordre croissant).
    pub enum VoiceQuality {
        Standard => "standard",
        Enhanced => "enhanced",
    }
}

wire_enum! {
    /// Comment l'utilisateur prend la parole.
    pub enum InputMode {
        /// Il appuie pour parler, puis relâche (ou touche à nouveau) pour envoyer. Réglage par défaut.
        PushToTalk => "push_to_talk",
        /// Le micro se rouvre après chaque réponse parlée, tant que la conversation vocale est ouverte.
        HandsFree => "hands_free",
    }
}

wire_enum! {
    /// D'où vient un texte que la plateforme s'apprête à lire à voix haute.
    pub enum SpeechOrigin {
        /// Réponse à un message que l'utilisateur vient d'envoyer.
        ReplyToUser => "reply_to_user",
        /// Rappel ou encouragement programmé.
        Notification => "notification",
        /// Message de l'assistante sans message préalable de l'utilisateur.
        Unprompted => "unprompted",
    }
}

wire_enum! {
    /// Pourquoi des réglages de voix sont refusés. Ordre des vérifications : identifiant, vitesse, hauteur,
    /// volume.
    pub enum VoiceError {
        InvalidVoiceId => "invalid_voice_id",
        RateOutOfRange => "rate_out_of_range",
        PitchOutOfRange => "pitch_out_of_range",
        VolumeOutOfRange => "volume_out_of_range",
    }
}

wire_enum! {
    /// Ce qui empêche de démarrer une conversation vocale. Ordre des vérifications : information, appel,
    /// synthèse vocale, reconnaissance vocale, traitement en ligne, voix.
    pub enum VoiceBlock {
        /// L'utilisateur n'a pas lu l'information de la version courante.
        NoticeNotAcknowledged => "notice_not_acknowledged",
        /// Un appel est en cours ou en connexion.
        CallInProgress => "call_in_progress",
        /// L'appareil ne sait pas lire à voix haute.
        NoSpeechOutput => "no_speech_output",
        /// L'appareil ne sait pas reconnaître la parole.
        NoSpeechInput => "no_speech_input",
        /// La reconnaissance vocale passe par un service en ligne que l'utilisateur n'a pas accepté.
        CloudNotAllowed => "cloud_not_allowed",
        /// Aucune voix utilisable pour la langue de la conversation.
        NoVoice => "no_voice",
    }
}

wire_enum! {
    /// Pourquoi cette voix a été retenue.
    pub enum ChoiceBasis {
        /// La voix enregistrée par l'utilisateur.
        Saved => "saved",
        /// Aucune voix enregistrée : la meilleure pour la langue.
        Automatic => "automatic",
        /// La voix enregistrée n'est plus utilisable (désinstallée, ou en ligne et non acceptée) : remplacée.
        Fallback => "fallback",
    }
}

pub const MIN_RATE_PERCENT: u16 = 50;
pub const MAX_RATE_PERCENT: u16 = 200;
pub const MIN_PITCH_PERCENT: u16 = 50;
pub const MAX_PITCH_PERCENT: u16 = 150;
pub const MIN_VOLUME_PERCENT: u16 = 10;
pub const MAX_VOLUME_PERCENT: u16 = 100;
pub const MAX_VOICE_ID_CHARS: usize = 200;

/// Version de l'information donnée avant la première conversation vocale. À incrémenter quand son contenu
/// change sur le fond (nouvel endroit de traitement, nouvelle conservation…) : elle est alors redemandée.
pub const NOTICE_VERSION: u8 = 1;

/// Réglages de voix d'un compagnon, tels que saisis par l'utilisateur. Appeler [`VoiceSettings::normalize`]
/// avant de les enregistrer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VoiceSettings {
    /// Identifiant de la voix choisie, tel que la plateforme le donne. `None` : choix automatique.
    pub voice_id: Option<String>,
    /// Vitesse de parole, en pour cent de la vitesse normale.
    pub rate_percent: u16,
    /// Hauteur de la voix, en pour cent.
    pub pitch_percent: u16,
    /// Volume, en pour cent du volume de l'appareil.
    pub volume_percent: u16,
    pub input_mode: InputMode,
    /// Lire à voix haute les réponses dans la conversation écrite (en conversation vocale, elles le sont
    /// toujours).
    pub read_replies_aloud: bool,
    /// Accepte qu'un service en ligne traite l'audio du micro ou le texte à lire.
    pub allow_cloud: bool,
    /// Version de l'information lue par l'utilisateur (`0` : jamais lue).
    pub acknowledged_notice: u8,
}

impl Default for VoiceSettings {
    /// Le plus prudent : voix automatique, parole normale, appuyer pour parler, rien lu à voix haute,
    /// aucun service en ligne, information non lue.
    fn default() -> Self {
        VoiceSettings {
            voice_id: None,
            rate_percent: 100,
            pitch_percent: 100,
            volume_percent: 100,
            input_mode: InputMode::PushToTalk,
            read_replies_aloud: false,
            allow_cloud: false,
            acknowledged_notice: 0,
        }
    }
}

impl VoiceSettings {
    /// Vérifie les réglages. Le texte de l'identifiant n'est pas modifié : il doit rester identique à celui de
    /// la plateforme pour la retrouver.
    pub fn normalize(self) -> Result<VoiceSettings, VoiceError> {
        if let Some(id) = &self.voice_id {
            let blank = id.trim().is_empty();
            let too_long = id.chars().count() > MAX_VOICE_ID_CHARS;
            if blank || too_long || id.chars().any(char::is_control) {
                return Err(VoiceError::InvalidVoiceId);
            }
        }
        if !(MIN_RATE_PERCENT..=MAX_RATE_PERCENT).contains(&self.rate_percent) {
            return Err(VoiceError::RateOutOfRange);
        }
        if !(MIN_PITCH_PERCENT..=MAX_PITCH_PERCENT).contains(&self.pitch_percent) {
            return Err(VoiceError::PitchOutOfRange);
        }
        if !(MIN_VOLUME_PERCENT..=MAX_VOLUME_PERCENT).contains(&self.volume_percent) {
            return Err(VoiceError::VolumeOutOfRange);
        }
        Ok(self)
    }

    /// L'utilisateur a lu l'information de la version courante.
    pub fn notice_current(&self) -> bool {
        self.acknowledged_notice == NOTICE_VERSION
    }
}

/// Une voix que la plateforme sait faire parler.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VoiceDescriptor {
    /// Identifiant donné par la plateforme (opaque, propre à l'appareil).
    pub id: String,
    /// Nom à afficher.
    pub name: String,
    /// Étiquette de langue : `fr-FR`, `fr_FR` et `FR-fr` désignent la même.
    pub language: String,
    pub processing: Processing,
    pub quality: VoiceQuality,
}

/// Ce que la plateforme sait faire, annoncé au noyau.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VoiceCapabilities {
    /// Sait lire un texte à voix haute.
    pub speech_output: bool,
    /// Sait reconnaître la parole, et où (`None` : ne sait pas).
    pub speech_input: Option<Processing>,
    pub voices: Vec<VoiceDescriptor>,
}

/// La voix retenue.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct VoiceChoice {
    pub voice_id: String,
    pub basis: ChoiceBasis,
}

/// `fr-FR`, `fr_FR` et ` FR-fr ` donnent `fr-fr` : minuscules ASCII et tiret, indépendamment de la plateforme.
fn normalize_language(tag: &str) -> String {
    tag.trim()
        .chars()
        .map(|c| {
            if c == '_' {
                '-'
            } else {
                c.to_ascii_lowercase()
            }
        })
        .collect()
}

/// 2 : même étiquette ; 1 : même langue principale (`fr-CA` et `fr-FR`) ; 0 : autre langue.
fn language_match(voice: &str, wanted: &str) -> u8 {
    let (voice, wanted) = (normalize_language(voice), normalize_language(wanted));
    if voice.is_empty() || wanted.is_empty() {
        return 0;
    }
    if voice == wanted {
        return 2;
    }
    let primary = |tag: &str| tag.split('-').next().unwrap_or_default().to_owned();
    u8::from(primary(&voice) == primary(&wanted))
}

/// Choisit la voix à utiliser pour `language`.
///
/// 1. la voix enregistrée, si la plateforme la propose encore et si elle est permise ;
/// 2. sinon la meilleure voix **permise** pour la langue : même étiquette avant même langue, voix de qualité
///    supérieure, voix sur l'appareil avant voix en ligne, puis ordre du nom et de l'identifiant (le résultat ne
///    dépend jamais de l'ordre dans lequel la plateforme liste ses voix) ;
/// 3. `None` si aucune voix permise ne parle la langue : mieux vaut le dire que lire du français avec un
///    accent anglais sans prévenir.
///
/// Une voix en ligne n'est « permise » que si l'utilisateur a accepté le traitement en ligne.
pub fn choose_voice(
    settings: &VoiceSettings,
    caps: &VoiceCapabilities,
    language: &str,
) -> Option<VoiceChoice> {
    let permitted =
        |voice: &&VoiceDescriptor| voice.processing == Processing::OnDevice || settings.allow_cloud;

    if let Some(saved) = &settings.voice_id {
        let found = caps
            .voices
            .iter()
            .find(|voice| &voice.id == saved)
            .filter(permitted);
        if let Some(voice) = found {
            return Some(VoiceChoice {
                voice_id: voice.id.clone(),
                basis: ChoiceBasis::Saved,
            });
        }
    }

    let best = caps
        .voices
        .iter()
        .filter(permitted)
        .filter_map(|voice| {
            let score = language_match(&voice.language, language);
            (score > 0).then_some((voice, score))
        })
        .min_by(|(a, score_a), (b, score_b)| {
            score_b
                .cmp(score_a)
                .then(b.quality.cmp(&a.quality))
                .then(a.processing.cmp(&b.processing))
                .then_with(|| a.name.cmp(&b.name))
                .then_with(|| a.id.cmp(&b.id))
        })
        .map(|(voice, _)| voice)?;

    Some(VoiceChoice {
        voice_id: best.id.clone(),
        basis: if settings.voice_id.is_some() {
            ChoiceBasis::Fallback
        } else {
            ChoiceBasis::Automatic
        },
    })
}

/// Une conversation vocale peut-elle démarrer ? `Err` : la première raison qui l'en empêche, dans l'ordre de
/// [`VoiceBlock`] (on règle un obstacle à la fois, l'information en premier parce qu'elle explique le reste).
///
/// `call_active` : un appel est en connexion ou en cours.
pub fn readiness(
    settings: &VoiceSettings,
    caps: &VoiceCapabilities,
    language: &str,
    call_active: bool,
) -> Result<(), VoiceBlock> {
    if !settings.notice_current() {
        return Err(VoiceBlock::NoticeNotAcknowledged);
    }
    if call_active {
        return Err(VoiceBlock::CallInProgress);
    }
    if !caps.speech_output {
        return Err(VoiceBlock::NoSpeechOutput);
    }
    match caps.speech_input {
        None => return Err(VoiceBlock::NoSpeechInput),
        Some(Processing::Cloud) if !settings.allow_cloud => {
            return Err(VoiceBlock::CloudNotAllowed)
        }
        Some(_) => {}
    }
    if choose_voice(settings, caps, language).is_none() {
        return Err(VoiceBlock::NoVoice);
    }
    Ok(())
}

/// Peut-on lire ce texte à voix haute **dans la conversation écrite** ? Seulement la réponse à un message de
/// l'utilisateur, si lui-même a demandé la lecture, a lu l'information, et qu'une voix est utilisable. Un rappel
/// ou un message spontané n'est jamais lu : l'assistante ne se met pas à parler toute seule.
pub fn may_read_aloud(
    settings: &VoiceSettings,
    caps: &VoiceCapabilities,
    language: &str,
    origin: SpeechOrigin,
) -> bool {
    origin == SpeechOrigin::ReplyToUser
        && settings.read_replies_aloud
        && settings.notice_current()
        && caps.speech_output
        && choose_voice(settings, caps, language).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn voice(id: &str, name: &str, language: &str, processing: Processing) -> VoiceDescriptor {
        VoiceDescriptor {
            id: id.to_owned(),
            name: name.to_owned(),
            language: language.to_owned(),
            processing,
            quality: VoiceQuality::Standard,
        }
    }

    fn enhanced(mut voice: VoiceDescriptor) -> VoiceDescriptor {
        voice.quality = VoiceQuality::Enhanced;
        voice
    }

    fn caps(voices: Vec<VoiceDescriptor>) -> VoiceCapabilities {
        VoiceCapabilities {
            speech_output: true,
            speech_input: Some(Processing::OnDevice),
            voices,
        }
    }

    fn acknowledged() -> VoiceSettings {
        VoiceSettings {
            acknowledged_notice: NOTICE_VERSION,
            ..VoiceSettings::default()
        }
    }

    fn pick(settings: &VoiceSettings, caps: &VoiceCapabilities) -> Option<(String, ChoiceBasis)> {
        choose_voice(settings, caps, "fr-FR").map(|c| (c.voice_id, c.basis))
    }

    #[test]
    fn defaults_are_the_most_prudent_and_valid() {
        let d = VoiceSettings::default();
        assert_eq!(d.clone().normalize(), Ok(d.clone()));
        assert_eq!(d.input_mode, InputMode::PushToTalk);
        assert!(!d.read_replies_aloud && !d.allow_cloud);
        assert!(!d.notice_current());
        assert_eq!(d.voice_id, None);
    }

    #[test]
    fn ranges_are_inclusive_and_checked_in_order() {
        let with = |f: fn(&mut VoiceSettings)| {
            let mut s = VoiceSettings::default();
            f(&mut s);
            s.normalize()
        };
        assert!(with(|s| s.rate_percent = MIN_RATE_PERCENT).is_ok());
        assert!(with(|s| s.rate_percent = MAX_RATE_PERCENT).is_ok());
        assert_eq!(
            with(|s| s.rate_percent = MIN_RATE_PERCENT - 1),
            Err(VoiceError::RateOutOfRange)
        );
        assert_eq!(
            with(|s| s.rate_percent = MAX_RATE_PERCENT + 1),
            Err(VoiceError::RateOutOfRange)
        );
        assert_eq!(
            with(|s| s.pitch_percent = MAX_PITCH_PERCENT + 1),
            Err(VoiceError::PitchOutOfRange)
        );
        assert_eq!(
            with(|s| s.volume_percent = 0),
            Err(VoiceError::VolumeOutOfRange)
        );
        assert_eq!(
            with(|s| s.volume_percent = MAX_VOLUME_PERCENT + 1),
            Err(VoiceError::VolumeOutOfRange)
        );
        // Ordre : l'identifiant d'abord, puis la vitesse, la hauteur, le volume.
        assert_eq!(
            with(|s| {
                s.voice_id = Some(String::new());
                s.rate_percent = 0;
            }),
            Err(VoiceError::InvalidVoiceId)
        );
        assert_eq!(
            with(|s| {
                s.rate_percent = 0;
                s.pitch_percent = 0;
            }),
            Err(VoiceError::RateOutOfRange)
        );
    }

    #[test]
    fn a_voice_id_must_be_usable_and_is_never_rewritten() {
        let id = |text: &str| {
            VoiceSettings {
                voice_id: Some(text.to_owned()),
                ..VoiceSettings::default()
            }
            .normalize()
        };
        // Les espaces d'un nom de voix sont conservés tels quels.
        let kept = id("Microsoft  Denise Online (Natural) - French").unwrap();
        assert_eq!(
            kept.voice_id.as_deref(),
            Some("Microsoft  Denise Online (Natural) - French")
        );
        assert_eq!(id(""), Err(VoiceError::InvalidVoiceId));
        assert_eq!(id("   "), Err(VoiceError::InvalidVoiceId));
        assert_eq!(id("a\nb"), Err(VoiceError::InvalidVoiceId));
        assert_eq!(id("a\u{0007}b"), Err(VoiceError::InvalidVoiceId));
        assert!(id(&"x".repeat(MAX_VOICE_ID_CHARS)).is_ok());
        assert_eq!(
            id(&"x".repeat(MAX_VOICE_ID_CHARS + 1)),
            Err(VoiceError::InvalidVoiceId)
        );
        // La longueur se compte en caractères, pas en octets.
        assert!(id(&"é".repeat(MAX_VOICE_ID_CHARS)).is_ok());
    }

    #[test]
    fn the_notice_counts_only_for_the_current_version() {
        let mut s = VoiceSettings::default();
        assert!(!s.notice_current());
        s.acknowledged_notice = NOTICE_VERSION;
        assert!(s.notice_current());
        s.acknowledged_notice = NOTICE_VERSION + 1;
        assert!(!s.notice_current());
        s.acknowledged_notice = NOTICE_VERSION - 1;
        assert!(!s.notice_current());
    }

    #[test]
    fn language_tags_compare_without_case_or_separator() {
        assert_eq!(language_match("fr-FR", "fr-FR"), 2);
        assert_eq!(language_match("fr_FR", "FR-fr"), 2);
        assert_eq!(language_match(" fr-CA", "fr-FR"), 1);
        assert_eq!(language_match("fr", "fr-FR"), 1);
        assert_eq!(language_match("en-US", "fr-FR"), 0);
        assert_eq!(language_match("", "fr-FR"), 0);
        assert_eq!(language_match("fr-FR", ""), 0);
        // « fr » ne doit pas correspondre à « fra-… » ni à « frr ».
        assert_eq!(language_match("fra-FR", "fr-FR"), 0);
    }

    #[test]
    fn the_best_voice_for_the_language_wins_and_the_listing_order_is_irrelevant() {
        let list = vec![
            voice("en", "Alice", "en-US", Processing::OnDevice),
            voice("ca", "Chloé", "fr-CA", Processing::OnDevice),
            voice("fr", "Denise", "fr-FR", Processing::OnDevice),
            enhanced(voice("fr2", "Zoé", "fr-FR", Processing::OnDevice)),
        ];
        let expected = Some(("fr2".to_owned(), ChoiceBasis::Automatic));
        assert_eq!(pick(&acknowledged(), &caps(list.clone())), expected);
        let mut reversed = list;
        reversed.reverse();
        assert_eq!(pick(&acknowledged(), &caps(reversed)), expected);
    }

    #[test]
    fn same_tag_beats_same_language_beats_quality() {
        let settings = acknowledged();
        let better_but_canadian = enhanced(voice("ca", "Chloé", "fr-CA", Processing::OnDevice));
        let exact = voice("fr", "Denise", "fr-FR", Processing::OnDevice);
        assert_eq!(
            pick(&settings, &caps(vec![better_but_canadian.clone(), exact])),
            Some(("fr".to_owned(), ChoiceBasis::Automatic))
        );
        assert_eq!(
            pick(&settings, &caps(vec![better_but_canadian])),
            Some(("ca".to_owned(), ChoiceBasis::Automatic))
        );
    }

    #[test]
    fn ties_are_broken_by_processing_then_name_then_id() {
        let settings = VoiceSettings {
            allow_cloud: true,
            ..acknowledged()
        };
        let on_device = voice("b", "Zed", "fr-FR", Processing::OnDevice);
        let cloud = voice("a", "Alma", "fr-FR", Processing::Cloud);
        assert_eq!(
            pick(&settings, &caps(vec![cloud, on_device])),
            Some(("b".to_owned(), ChoiceBasis::Automatic))
        );
        let by_name = vec![
            voice("2", "Bea", "fr-FR", Processing::OnDevice),
            voice("1", "Ana", "fr-FR", Processing::OnDevice),
        ];
        assert_eq!(
            pick(&settings, &caps(by_name)),
            Some(("1".to_owned(), ChoiceBasis::Automatic))
        );
        let by_id = vec![
            voice("y", "Ana", "fr-FR", Processing::OnDevice),
            voice("x", "Ana", "fr-FR", Processing::OnDevice),
        ];
        assert_eq!(
            pick(&settings, &caps(by_id)),
            Some(("x".to_owned(), ChoiceBasis::Automatic))
        );
    }

    #[test]
    fn online_voices_are_never_chosen_until_the_user_accepts_them() {
        let list = vec![
            enhanced(voice("net", "Aria", "fr-FR", Processing::Cloud)),
            voice("loc", "Denise", "fr-FR", Processing::OnDevice),
        ];
        let off = acknowledged();
        assert_eq!(
            pick(&off, &caps(list.clone())),
            Some(("loc".to_owned(), ChoiceBasis::Automatic))
        );
        let only_online = vec![list[0].clone()];
        assert_eq!(pick(&off, &caps(only_online.clone())), None);
        let on = VoiceSettings {
            allow_cloud: true,
            ..acknowledged()
        };
        assert_eq!(
            pick(&on, &caps(only_online)),
            Some(("net".to_owned(), ChoiceBasis::Automatic))
        );
    }

    #[test]
    fn the_saved_voice_wins_when_it_is_still_usable() {
        let list = vec![
            enhanced(voice("a", "Ana", "fr-FR", Processing::OnDevice)),
            voice("b", "Bea", "fr-FR", Processing::OnDevice),
            voice("en", "Alice", "en-US", Processing::OnDevice),
        ];
        let saved = |id: &str| VoiceSettings {
            voice_id: Some(id.to_owned()),
            ..acknowledged()
        };
        assert_eq!(
            pick(&saved("b"), &caps(list.clone())),
            Some(("b".to_owned(), ChoiceBasis::Saved))
        );
        // Un choix explicite est respecté même s'il ne parle pas la langue de la conversation.
        assert_eq!(
            pick(&saved("en"), &caps(list.clone())),
            Some(("en".to_owned(), ChoiceBasis::Saved))
        );
    }

    #[test]
    fn a_saved_voice_that_vanished_or_is_not_permitted_is_replaced_and_says_so() {
        let list = vec![
            voice("a", "Ana", "fr-FR", Processing::OnDevice),
            voice("net", "Aria", "fr-FR", Processing::Cloud),
        ];
        let saved = |id: &str, allow_cloud: bool| VoiceSettings {
            voice_id: Some(id.to_owned()),
            allow_cloud,
            ..acknowledged()
        };
        // Désinstallée.
        assert_eq!(
            pick(&saved("gone", false), &caps(list.clone())),
            Some(("a".to_owned(), ChoiceBasis::Fallback))
        );
        // En ligne, et le traitement en ligne a été retiré depuis.
        assert_eq!(
            pick(&saved("net", false), &caps(list.clone())),
            Some(("a".to_owned(), ChoiceBasis::Fallback))
        );
        assert_eq!(
            pick(&saved("net", true), &caps(list)),
            Some(("net".to_owned(), ChoiceBasis::Saved))
        );
    }

    #[test]
    fn no_voice_for_the_language_means_none() {
        let list = vec![voice("en", "Alice", "en-US", Processing::OnDevice)];
        assert_eq!(pick(&acknowledged(), &caps(list)), None);
        assert_eq!(pick(&acknowledged(), &caps(vec![])), None);
    }

    fn ready_caps() -> VoiceCapabilities {
        caps(vec![voice("fr", "Denise", "fr-FR", Processing::OnDevice)])
    }

    #[test]
    fn readiness_names_the_first_obstacle_in_a_fixed_order() {
        let settings = acknowledged();
        let all_good = ready_caps();
        assert_eq!(readiness(&settings, &all_good, "fr-FR", false), Ok(()));

        assert_eq!(
            readiness(&VoiceSettings::default(), &all_good, "fr-FR", true),
            Err(VoiceBlock::NoticeNotAcknowledged)
        );
        assert_eq!(
            readiness(&settings, &all_good, "fr-FR", true),
            Err(VoiceBlock::CallInProgress)
        );

        let mut no_output = ready_caps();
        no_output.speech_output = false;
        no_output.speech_input = None;
        assert_eq!(
            readiness(&settings, &no_output, "fr-FR", false),
            Err(VoiceBlock::NoSpeechOutput)
        );

        let mut no_input = ready_caps();
        no_input.speech_input = None;
        assert_eq!(
            readiness(&settings, &no_input, "fr-FR", false),
            Err(VoiceBlock::NoSpeechInput)
        );

        let mut cloud_input = ready_caps();
        cloud_input.speech_input = Some(Processing::Cloud);
        assert_eq!(
            readiness(&settings, &cloud_input, "fr-FR", false),
            Err(VoiceBlock::CloudNotAllowed)
        );
        let allowed = VoiceSettings {
            allow_cloud: true,
            ..acknowledged()
        };
        assert_eq!(readiness(&allowed, &cloud_input, "fr-FR", false), Ok(()));

        assert_eq!(
            readiness(&settings, &all_good, "ja-JP", false),
            Err(VoiceBlock::NoVoice)
        );
    }

    #[test]
    fn nothing_is_read_aloud_unless_it_answers_the_user_and_the_user_asked() {
        let asked = VoiceSettings {
            read_replies_aloud: true,
            ..acknowledged()
        };
        let caps = ready_caps();
        let allowed =
            |settings: &VoiceSettings, origin| may_read_aloud(settings, &caps, "fr-FR", origin);
        assert!(allowed(&asked, SpeechOrigin::ReplyToUser));
        for origin in [SpeechOrigin::Notification, SpeechOrigin::Unprompted] {
            assert!(!allowed(&asked, origin), "{origin:?}");
        }
        // Sans demande de l'utilisateur, sans information lue, ou sans voix : rien.
        assert!(!allowed(&acknowledged(), SpeechOrigin::ReplyToUser));
        let unread = VoiceSettings {
            read_replies_aloud: true,
            ..VoiceSettings::default()
        };
        assert!(!allowed(&unread, SpeechOrigin::ReplyToUser));
        assert!(!may_read_aloud(
            &asked,
            &VoiceCapabilities {
                speech_output: false,
                ..ready_caps()
            },
            "fr-FR",
            SpeechOrigin::ReplyToUser
        ));
        assert!(!may_read_aloud(
            &asked,
            &ready_caps(),
            "ja-JP",
            SpeechOrigin::ReplyToUser
        ));
    }

    #[test]
    fn settings_round_trip_and_unknown_fields_are_refused() {
        let json = r#"{"voice_id":null,"rate_percent":100,"pitch_percent":100,"volume_percent":100,
            "input_mode":"push_to_talk","read_replies_aloud":false,"allow_cloud":false,
            "acknowledged_notice":0}"#;
        let parsed: VoiceSettings = serde_json::from_str(json).unwrap();
        assert_eq!(parsed, VoiceSettings::default());
        assert_eq!(
            serde_json::to_value(&parsed).unwrap(),
            serde_json::from_str::<serde_json::Value>(json).unwrap()
        );
        let extra = json.replace("\"allow_cloud\"", "\"store_audio\":true,\"allow_cloud\"");
        assert!(serde_json::from_str::<VoiceSettings>(&extra).is_err());
    }

    #[test]
    fn wire_names_round_trip() {
        for v in Processing::ALL {
            assert_eq!(Processing::from_wire(v.wire()), Some(*v));
        }
        for v in VoiceBlock::ALL {
            assert_eq!(VoiceBlock::from_wire(v.wire()), Some(*v));
        }
        for v in ChoiceBasis::ALL {
            assert_eq!(ChoiceBasis::from_wire(v.wire()), Some(*v));
        }
        assert_eq!(InputMode::from_wire("pushToTalk"), None);
        assert_eq!(SpeechOrigin::from_wire("Unprompted"), None);
    }
}
