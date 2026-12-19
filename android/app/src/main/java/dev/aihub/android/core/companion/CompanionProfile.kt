package dev.aihub.android.core.companion

import org.json.JSONArray
import org.json.JSONObject

/** Type de relation souhaité. Affectueuse et romantique sont réservées aux adultes. */
enum class Relationship(val wire: String) {
    FRIEND("friend"),
    CONFIDANT("confidant"),
    AFFECTIONATE("affectionate"),
    ROMANTIC("romantic"),
    NEUTRAL("neutral");

    /** « Compagne » et « compagnon » désignent un partenaire en français : par prudence, fermées aux mineurs. */
    val requiresAdult: Boolean get() = this == AFFECTIONATE || this == ROMANTIC

    companion object {
        fun fromWire(value: String): Relationship? = entries.firstOrNull { it.wire == value }

        /** Relations ouvertes à un utilisateur selon son âge connu. */
        fun allowedFor(age: AgeStatus): List<Relationship> =
            entries.filter { age == AgeStatus.ADULT || !it.requiresAdult }
    }
}

/**
 * Ce que la plateforme sait de l'âge de l'utilisateur. `UNKNOWN` est traité comme « non adulte » (échec
 * fermé). Comment on établit qu'un utilisateur est adulte reste une décision de produit à prendre.
 */
enum class AgeStatus(val wire: String) {
    UNKNOWN("unknown"),
    MINOR("minor"),
    ADULT("adult");

    companion object {
        fun fromWire(value: String): AgeStatus? = entries.firstOrNull { it.wire == value }
    }
}

/** Niveau d'affection ; l'ordre de déclaration est l'ordre croissant. */
enum class AffectionLevel(val wire: String) {
    LOW("low"),
    MEDIUM("medium"),
    HIGH("high");

    companion object {
        fun fromWire(value: String): AffectionLevel? = entries.firstOrNull { it.wire == value }

        /** « Élevé » est réservé aux adultes. */
        fun capFor(age: AgeStatus): AffectionLevel = if (age == AgeStatus.ADULT) HIGH else MEDIUM
    }
}

/** Traits de caractère proposés : liste fermée, volontairement sans jalousie ni possessivité. */
enum class Trait(val wire: String) {
    CHEERFUL("cheerful"),
    CALM("calm"),
    PLAYFUL("playful"),
    THOUGHTFUL("thoughtful"),
    CURIOUS("curious"),
    ENCOURAGING("encouraging"),
    GENTLE("gentle"),
    WITTY("witty"),
    SERIOUS("serious");

    companion object {
        fun fromWire(value: String): Trait? = entries.firstOrNull { it.wire == value }
    }
}

enum class SpeakingStyle(val wire: String) {
    CASUAL("casual"),
    WARM("warm"),
    FORMAL("formal");

    companion object {
        fun fromWire(value: String): SpeakingStyle? = entries.firstOrNull { it.wire == value }
    }
}

enum class ReplyLength(val wire: String) {
    SHORT("short"),
    MEDIUM("medium"),
    LONG("long");

    companion object {
        fun fromWire(value: String): ReplyLength? = entries.firstOrNull { it.wire == value }
    }
}

/** Pourquoi un profil est refusé (ordre des vérifications : voir [CompanionProfile.normalize]). */
enum class ProfileError(val wire: String) {
    INVALID_NAME("invalid_name"),
    BACKSTORY_TOO_LONG("backstory_too_long"),
    TOO_MANY_TRAITS("too_many_traits"),
    DUPLICATE_TRAIT("duplicate_trait"),
    TOO_MANY_NICKNAMES("too_many_nicknames"),
    INVALID_NICKNAME("invalid_nickname"),
    TOO_MANY_INTERESTS("too_many_interests"),
    INVALID_INTEREST("invalid_interest"),
    REQUIRES_ADULT("requires_adult"),
    AFFECTION_TOO_HIGH("affection_too_high");

    companion object {
        fun fromWire(value: String): ProfileError? = entries.firstOrNull { it.wire == value }
    }
}

/** Limites partagées avec le Rust et le TypeScript (`contract/companion/vocabulary.json`, clé `limits`). */
object CompanionLimits {
    const val NAME_CHARS = 40
    const val BACKSTORY_CHARS = 300
    const val TRAITS = 4
    const val NICKNAMES = 5
    const val NICKNAME_CHARS = 30
    const val INTERESTS = 10
    const val INTEREST_CHARS = 40
}

/** Préférences de conversation. */
data class ConversationPrefs(val replyLength: ReplyLength, val useEmoji: Boolean)

/** Résultat de [CompanionProfile.normalize]. */
sealed class Normalized {
    data class Ok(val profile: CompanionProfile) : Normalized()

    data class Refused(val error: ProfileError) : Normalized()
}

/**
 * Profil du compagnon tel que saisi par l'utilisateur. Miroir de `ai-companion-core::profile`.
 * Appeler [normalize] avant tout usage : il nettoie les textes et applique les protections liées à l'âge.
 */
data class CompanionProfile(
    /** Prénom du compagnon. */
    val name: String,
    /** Identité fictive, en quelques phrases. */
    val backstory: String?,
    val relationship: Relationship,
    val traits: List<Trait>,
    val affection: AffectionLevel,
    val style: SpeakingStyle,
    /** Surnoms que le compagnon donne à l'utilisateur. */
    val nicknames: List<String>,
    val interests: List<String>,
    val conversation: ConversationPrefs,
) {
    /**
     * Nettoie le profil et vérifie qu'il est permis pour cet âge. Ordre des vérifications : nom, histoire,
     * traits, surnoms, centres d'intérêt, relation, plafond d'affection.
     */
    fun normalize(age: AgeStatus): Normalized {
        val cleanName = CompanionText.bounded(name, CompanionLimits.NAME_CHARS)
            ?: return Normalized.Refused(ProfileError.INVALID_NAME)

        val cleanedBackstory = backstory?.let { CompanionText.clean(it) }
        if (cleanedBackstory != null && CompanionText.length(cleanedBackstory) > CompanionLimits.BACKSTORY_CHARS) {
            return Normalized.Refused(ProfileError.BACKSTORY_TOO_LONG)
        }
        val newBackstory = cleanedBackstory?.takeIf { it.isNotEmpty() }

        if (traits.size > CompanionLimits.TRAITS) return Normalized.Refused(ProfileError.TOO_MANY_TRAITS)
        if (traits.toSet().size != traits.size) return Normalized.Refused(ProfileError.DUPLICATE_TRAIT)

        if (nicknames.size > CompanionLimits.NICKNAMES) return Normalized.Refused(ProfileError.TOO_MANY_NICKNAMES)
        val cleanNicknames = nicknames.map {
            CompanionText.bounded(it, CompanionLimits.NICKNAME_CHARS)
                ?: return Normalized.Refused(ProfileError.INVALID_NICKNAME)
        }

        if (interests.size > CompanionLimits.INTERESTS) return Normalized.Refused(ProfileError.TOO_MANY_INTERESTS)
        val cleanInterests = interests.map {
            CompanionText.bounded(it, CompanionLimits.INTEREST_CHARS)
                ?: return Normalized.Refused(ProfileError.INVALID_INTEREST)
        }

        if (relationship.requiresAdult && age != AgeStatus.ADULT) return Normalized.Refused(ProfileError.REQUIRES_ADULT)
        if (affection > AffectionLevel.capFor(age)) return Normalized.Refused(ProfileError.AFFECTION_TOO_HIGH)

        return Normalized.Ok(
            copy(name = cleanName, backstory = newBackstory, nicknames = cleanNicknames, interests = cleanInterests),
        )
    }

    fun encode(): JSONObject = JSONObject()
        .put("name", name)
        .put("backstory", backstory ?: JSONObject.NULL)
        .put("relationship", relationship.wire)
        .put("traits", JSONArray(traits.map { it.wire }))
        .put("affection", affection.wire)
        .put("style", style.wire)
        .put("nicknames", JSONArray(nicknames))
        .put("interests", JSONArray(interests))
        .put(
            "conversation",
            JSONObject().put("reply_length", conversation.replyLength.wire).put("use_emoji", conversation.useEmoji),
        )

    companion object {
        /** Lecture stricte : tout écart au contrat lève [CompanionDecodeException]. */
        fun decode(json: JSONObject): CompanionProfile {
            Strict.keys(
                json,
                required = setOf(
                    "name", "relationship", "traits", "affection", "style", "nicknames", "interests", "conversation",
                ),
                optional = setOf("backstory"),
                where = "profile",
            )
            val conversationJson = Strict.obj(json.opt("conversation"), "conversation")
            Strict.keys(conversationJson, setOf("reply_length", "use_emoji"), emptySet(), "conversation")
            return CompanionProfile(
                name = Strict.text(json.opt("name"), "name"),
                backstory = Strict.nullableText(json, "backstory", "profile"),
                relationship = Strict.named(
                    Strict.text(json.opt("relationship"), "relationship"), { Relationship.fromWire(it) }, "relationship",
                ),
                traits = Strict.texts(Strict.array(json.opt("traits"), "traits"), "traits")
                    .map { Strict.named(it, { value -> Trait.fromWire(value) }, "traits") },
                affection = Strict.named(
                    Strict.text(json.opt("affection"), "affection"), { AffectionLevel.fromWire(it) }, "affection",
                ),
                style = Strict.named(Strict.text(json.opt("style"), "style"), { SpeakingStyle.fromWire(it) }, "style"),
                nicknames = Strict.texts(Strict.array(json.opt("nicknames"), "nicknames"), "nicknames"),
                interests = Strict.texts(Strict.array(json.opt("interests"), "interests"), "interests"),
                conversation = ConversationPrefs(
                    replyLength = Strict.named(
                        Strict.text(conversationJson.opt("reply_length"), "conversation.reply_length"),
                        { ReplyLength.fromWire(it) },
                        "conversation.reply_length",
                    ),
                    useEmoji = Strict.bool(conversationJson.opt("use_emoji"), "conversation.use_emoji"),
                ),
            )
        }
    }
}
