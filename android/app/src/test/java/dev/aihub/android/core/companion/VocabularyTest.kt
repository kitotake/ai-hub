package dev.aihub.android.core.companion

import org.junit.Assert.assertEquals
import org.junit.Test

/** Les noms JSON et les limites viennent de `contract/companion/vocabulary.json`, pas de ce code. */
class VocabularyTest {
    private val vocabulary = ContractFixtures.json("vocabulary.json")

    private val mirrored: Map<String, List<String>> = mapOf(
        "weekday" to Weekday.entries.map { it.wire },
        "reason" to Reason.entries.map { it.wire },
        "notification_kind" to NotificationKind.entries.map { it.wire },
        "availability_error" to AvailabilityError.entries.map { it.wire },
        "user_event" to UserEvent.entries.map { it.wire },
        "assistant_event" to AssistantEvent.entries.map { it.wire },
        "system_event" to SystemEvent.entries.map { it.wire },
        "end_reason" to EndReason.entries.map { it.wire },
        "relationship" to Relationship.entries.map { it.wire },
        "age_status" to AgeStatus.entries.map { it.wire },
        "affection_level" to AffectionLevel.entries.map { it.wire },
        "trait" to Trait.entries.map { it.wire },
        "speaking_style" to SpeakingStyle.entries.map { it.wire },
        "reply_length" to ReplyLength.entries.map { it.wire },
        "profile_error" to ProfileError.entries.map { it.wire },
    )

    /** Pas encore reprises côté Android : la mémoire et la voix arrivent avec leur écran. */
    private val notMirroredYet = setOf(
        "memory_kind", "memory_error",
        "processing", "voice_quality", "input_mode", "speech_origin", "voice_error", "voice_block",
        "choice_basis", "voice_user_event", "voice_assistant_event", "voice_system_event",
        "voice_state", "voice_action",
    )

    @Test
    fun mirroredEnumerationsUseTheContractNamesInTheContractOrder() {
        for ((key, actual) in mirrored) {
            assertEquals(key, vocabulary.getJSONArray(key).strings(), actual)
        }
    }

    @Test
    fun everyContractEnumerationIsEitherMirroredOrExplicitlyPending() {
        val keys = vocabulary.keySet() - setOf("description", "limits")
        assertEquals(keys, mirrored.keys + notMirroredYet)
    }

    @Test
    fun wireNamesParseBackToTheSameValue() {
        for (value in Weekday.entries) assertEquals(value, Weekday.fromWire(value.wire))
        for (value in Reason.entries) assertEquals(value, Reason.fromWire(value.wire))
        for (value in NotificationKind.entries) assertEquals(value, NotificationKind.fromWire(value.wire))
        for (value in AvailabilityError.entries) assertEquals(value, AvailabilityError.fromWire(value.wire))
        for (value in UserEvent.entries) assertEquals(value, UserEvent.fromWire(value.wire))
        for (value in AssistantEvent.entries) assertEquals(value, AssistantEvent.fromWire(value.wire))
        for (value in SystemEvent.entries) assertEquals(value, SystemEvent.fromWire(value.wire))
        for (value in EndReason.entries) assertEquals(value, EndReason.fromWire(value.wire))
        for (value in Relationship.entries) assertEquals(value, Relationship.fromWire(value.wire))
        for (value in AgeStatus.entries) assertEquals(value, AgeStatus.fromWire(value.wire))
        for (value in AffectionLevel.entries) assertEquals(value, AffectionLevel.fromWire(value.wire))
        for (value in Trait.entries) assertEquals(value, Trait.fromWire(value.wire))
        for (value in SpeakingStyle.entries) assertEquals(value, SpeakingStyle.fromWire(value.wire))
        for (value in ReplyLength.entries) assertEquals(value, ReplyLength.fromWire(value.wire))
        for (value in ProfileError.entries) assertEquals(value, ProfileError.fromWire(value.wire))
        assertEquals(null, Weekday.fromWire("monday"))
        assertEquals(null, Relationship.fromWire("Friend"))
    }

    @Test
    fun sharedLimitsMatchTheContract() {
        val limits = vocabulary.getJSONObject("limits")
        val mine = mapOf(
            "name_chars" to CompanionLimits.NAME_CHARS,
            "backstory_chars" to CompanionLimits.BACKSTORY_CHARS,
            "traits" to CompanionLimits.TRAITS,
            "nicknames" to CompanionLimits.NICKNAMES,
            "nickname_chars" to CompanionLimits.NICKNAME_CHARS,
            "interests" to CompanionLimits.INTERESTS,
            "interest_chars" to CompanionLimits.INTEREST_CHARS,
            "availability_windows" to Availability.MAX_WINDOWS,
            "availability_periods" to Availability.MAX_PERIODS,
        )
        for ((key, value) in mine) assertEquals(key, limits.getInt(key), value)
        // La mémoire et la voix ne sont pas encore reprises : leurs limites restent à reprendre avec elles.
        val pending = setOf(
            "memory_items", "memory_text_chars",
            "voice_rate_min_percent", "voice_rate_max_percent", "voice_pitch_min_percent",
            "voice_pitch_max_percent", "voice_volume_min_percent", "voice_volume_max_percent",
            "voice_id_chars", "voice_notice_version", "voice_silence_timeout_secs",
            "voice_utterance_limit_secs", "voice_idle_timeout_secs", "speech_chunk_chars", "speech_max_chars",
        )
        assertEquals(limits.keySet(), mine.keys + pending)
    }
}
