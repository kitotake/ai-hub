package dev.aihub.android.core.companion

import org.json.JSONArray
import org.json.JSONObject

/** Pourquoi l'utilisateur n'est pas disponible. L'ordre de déclaration est l'ordre de priorité. */
enum class Reason(val wire: String) {
    UNAVAILABLE_PERIOD("unavailable_period"),
    QUIET_HOURS("quiet_hours"),
    DAY_NOT_AVAILABLE("day_not_available"),
    OUTSIDE_PREFERRED_WINDOWS("outside_preferred_windows");

    companion object {
        fun fromWire(value: String): Reason? = entries.firstOrNull { it.wire == value }
    }
}

/** Notifications que l'utilisateur peut autoriser. Il n'existe volontairement aucun type « appel ». */
enum class NotificationKind(val wire: String) {
    REMINDER("reminder"),
    ENCOURAGEMENT("encouragement");

    companion object {
        fun fromWire(value: String): NotificationKind? = entries.firstOrNull { it.wire == value }
    }
}

/** Pourquoi une configuration de disponibilités est refusée. */
enum class AvailabilityError(val wire: String) {
    TOO_MANY_WINDOWS("too_many_windows"),
    TOO_MANY_PERIODS("too_many_periods"),
    WINDOW_ORDER("window_order"),
    PERIOD_ORDER("period_order"),
    QUIET_HOURS_EMPTY("quiet_hours_empty");

    companion object {
        fun fromWire(value: String): AvailabilityError? = entries.firstOrNull { it.wire == value }
    }
}

/** Plage horaire préférée : de [start] (inclus) à [end] (exclu) le même jour. */
data class TimeWindow(val start: TimeOfDay, val end: TimeOfDay)

/** Heures silencieuses : peuvent passer minuit (`23:00` → `07:00`) ; `start == end` est refusé. */
data class QuietHours(val start: TimeOfDay, val end: TimeOfDay) {
    fun contains(time: TimeOfDay): Boolean =
        if (start < end) time >= start && time < end
        else !(time >= end && time < start) // plage passant minuit : silencieux sauf dans [end, start[
}

/** Période d'indisponibilité : de [from] (inclus) à [to] (exclu). */
data class UnavailablePeriod(val from: LocalMoment, val to: LocalMoment)

/** Notifications autorisées par l'utilisateur. Tout est refusé par défaut. */
data class NotificationPrefs(val reminders: Boolean = false, val encouragements: Boolean = false) {
    fun authorizes(kind: NotificationKind): Boolean = when (kind) {
        NotificationKind.REMINDER -> reminders
        NotificationKind.ENCOURAGEMENT -> encouragements
    }
}

/** Décision de disponibilité au moment où un appel est demandé ou proposé. */
sealed class CallGate {
    /** Dans la disponibilité déclarée : la demande suit son cours. */
    data object Open : CallGate()

    /** Hors disponibilité : une confirmation explicite supplémentaire est nécessaire. */
    data class NeedsOverride(val reason: Reason) : CallGate()

    /** `open` ou `needs_override:<raison>`. */
    fun wire(): String = when (this) {
        Open -> "open"
        is NeedsOverride -> "needs_override:${reason.wire}"
    }

    companion object {
        fun fromWire(value: String): CallGate? {
            val colon = value.indexOf(':')
            if (colon < 0) return if (value == "open") Open else null
            if (value.substring(0, colon) != "needs_override") return null
            return Reason.fromWire(value.substring(colon + 1))?.let { NeedsOverride(it) }
        }

        /** Toutes les décisions possibles (tests exhaustifs). */
        fun all(): List<CallGate> = listOf(Open) + Reason.entries.map { NeedsOverride(it) }
    }
}

/** Pourquoi une notification ne peut pas partir maintenant. */
sealed class NotifyDenied {
    /** L'utilisateur n'a pas autorisé ce type de notification. */
    data object NotAuthorized : NotifyDenied()

    /** Autorisée, mais pas à cet instant. */
    data class Blocked(val reason: Reason) : NotifyDenied()

    fun wire(): String = when (this) {
        NotAuthorized -> "not_authorized"
        is Blocked -> reason.wire
    }
}

/**
 * Réglages de disponibilité. Ils **encadrent** les appels demandés et les rappels autorisés ; ils ne
 * donnent jamais à l'IA le droit d'appeler spontanément (voir [CallMachine]).
 *
 * Miroir de `ai-companion-core::availability`. Appeler [validate] après [decode].
 */
data class Availability(
    /** Jours disponibles. Vide : jamais disponible. */
    val days: Set<Weekday>,
    /** Horaires préférés les jours disponibles. Vide : toute la journée. */
    val preferredWindows: List<TimeWindow>,
    val unavailable: List<UnavailablePeriod>,
    val quietHours: QuietHours?,
    val notifications: NotificationPrefs,
) {
    /** `null` si la configuration est cohérente. */
    fun validate(): AvailabilityError? = when {
        preferredWindows.size > MAX_WINDOWS -> AvailabilityError.TOO_MANY_WINDOWS
        unavailable.size > MAX_PERIODS -> AvailabilityError.TOO_MANY_PERIODS
        preferredWindows.any { it.start >= it.end } -> AvailabilityError.WINDOW_ORDER
        unavailable.any { it.from >= it.to } -> AvailabilityError.PERIOD_ORDER
        quietHours != null && quietHours.start == quietHours.end -> AvailabilityError.QUIET_HOURS_EMPTY
        else -> null
    }

    /** `null` si l'utilisateur est disponible à cet instant, sinon la raison prioritaire. */
    fun blockingReason(now: LocalMoment): Reason? {
        if (unavailable.any { now >= it.from && now < it.to }) return Reason.UNAVAILABLE_PERIOD
        if (quietHours?.contains(now.time) == true) return Reason.QUIET_HOURS
        if (now.date.weekday() !in days) return Reason.DAY_NOT_AVAILABLE
        val inAWindow = preferredWindows.any { now.time >= it.start && now.time < it.end }
        if (preferredWindows.isNotEmpty() && !inAWindow) return Reason.OUTSIDE_PREFERRED_WINDOWS
        return null
    }

    /** Décision pour un appel demandé (ou proposé) à cet instant. */
    fun callGate(now: LocalMoment): CallGate =
        blockingReason(now)?.let { CallGate.NeedsOverride(it) } ?: CallGate.Open

    /**
     * `null` si une notification de ce type peut partir : il faut l'autorisation de l'utilisateur **et**
     * qu'il soit disponible. Une notification n'ouvre jamais d'appel.
     */
    fun mayNotify(kind: NotificationKind, now: LocalMoment): NotifyDenied? {
        if (!notifications.authorizes(kind)) return NotifyDenied.NotAuthorized
        return blockingReason(now)?.let { NotifyDenied.Blocked(it) }
    }

    fun encode(): JSONObject = JSONObject()
        .put("days", JSONArray(days.sortedBy { it.ordinal }.map { it.wire }))
        .put("preferred_windows", JSONArray(preferredWindows.map { encodeRange(it.start, it.end, "start", "end") }))
        .put("unavailable", JSONArray(unavailable.map { encodeRange(it.from, it.to, "from", "to") }))
        .put("quiet_hours", quietHours?.let { encodeRange(it.start, it.end, "start", "end") } ?: JSONObject.NULL)
        .put(
            "notifications",
            JSONObject().put("reminders", notifications.reminders).put("encouragements", notifications.encouragements),
        )

    companion object {
        const val MAX_WINDOWS = 8
        const val MAX_PERIODS = 50

        /** Tous les jours, toute la journée, aucune période bloquée, aucune notification autorisée. */
        fun default(): Availability =
            Availability(Weekday.entries.toSet(), emptyList(), emptyList(), null, NotificationPrefs())

        private fun encodeRange(first: Any, second: Any, firstKey: String, secondKey: String): JSONObject =
            JSONObject().put(firstKey, first.toString()).put(secondKey, second.toString())

        private fun time(value: Any?, where: String): TimeOfDay =
            TimeOfDay.parse(Strict.text(value, where)) ?: throw CompanionDecodeException("$where : heure HH:MM attendue")

        private fun moment(value: Any?, where: String): LocalMoment =
            LocalMoment.parse(Strict.text(value, where))
                ?: throw CompanionDecodeException("$where : instant AAAA-MM-JJTHH:MM attendu")

        private fun objects(value: Any?, where: String): List<JSONObject> {
            val array = Strict.array(value, where)
            return (0 until array.length()).map { Strict.obj(array.opt(it), "$where[$it]") }
        }

        private fun range(json: JSONObject, first: String, second: String, where: String): Pair<Any?, Any?> {
            Strict.keys(json, setOf(first, second), emptySet(), where)
            return Pair(json.opt(first), json.opt(second))
        }

        /** Lecture stricte : tout écart au contrat lève [CompanionDecodeException]. */
        fun decode(json: JSONObject): Availability {
            Strict.keys(
                json,
                required = setOf("days", "preferred_windows", "unavailable", "notifications"),
                optional = setOf("quiet_hours"),
                where = "availability",
            )
            val days = Strict.texts(Strict.array(json.opt("days"), "days"), "days")
                .map { name -> Strict.named(name, { Weekday.fromWire(it) }, "days") }
                .toSet()
            val windows = objects(json.opt("preferred_windows"), "preferred_windows").map {
                val (start, end) = range(it, "start", "end", "preferred_windows")
                TimeWindow(time(start, "preferred_windows.start"), time(end, "preferred_windows.end"))
            }
            val periods = objects(json.opt("unavailable"), "unavailable").map {
                val (from, to) = range(it, "from", "to", "unavailable")
                UnavailablePeriod(moment(from, "unavailable.from"), moment(to, "unavailable.to"))
            }
            val quiet = json.opt("quiet_hours").let { value ->
                if (value == null || value == JSONObject.NULL) {
                    null
                } else {
                    val (start, end) = range(Strict.obj(value, "quiet_hours"), "start", "end", "quiet_hours")
                    QuietHours(time(start, "quiet_hours.start"), time(end, "quiet_hours.end"))
                }
            }
            val notificationsJson = Strict.obj(json.opt("notifications"), "notifications")
            Strict.keys(notificationsJson, setOf("reminders", "encouragements"), emptySet(), "notifications")
            val notifications = NotificationPrefs(
                reminders = Strict.bool(notificationsJson.opt("reminders"), "notifications.reminders"),
                encouragements = Strict.bool(notificationsJson.opt("encouragements"), "notifications.encouragements"),
            )
            return Availability(days, windows, periods, quiet, notifications)
        }
    }
}
