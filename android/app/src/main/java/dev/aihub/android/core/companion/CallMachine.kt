package dev.aihub.android.core.companion

/** Ce que fait l'utilisateur. */
enum class UserEvent(val wire: String) {
    /** Demande un appel, ou accepte une proposition de l'assistante. */
    REQUEST_CALL("request_call"),

    /** Confirme qu'il veut appeler malgré ses heures silencieuses ou son indisponibilité. */
    CONFIRM_OVERRIDE("confirm_override"),

    /** Refuse une proposition ou renonce après l'avertissement de disponibilité. */
    DECLINE("decline"),

    /** Raccroche, ou annule un appel en cours de connexion. */
    HANG_UP("hang_up");

    companion object {
        fun fromWire(value: String): UserEvent? = entries.firstOrNull { it.wire == value }
    }
}

/** Ce que peut faire l'assistante : proposer, jamais lancer. */
enum class AssistantEvent(val wire: String) {
    PROPOSE_CALL("propose_call");

    companion object {
        fun fromWire(value: String): AssistantEvent? = entries.firstOrNull { it.wire == value }
    }
}

/** Signaux techniques : ils décrivent la connexion et ne démarrent jamais d'appel. */
enum class SystemEvent(val wire: String) {
    CONNECTED("connected"),
    CONNECTION_LOST("connection_lost"),

    /** La proposition ou l'avertissement est resté sans réponse trop longtemps. */
    PROMPT_EXPIRED("prompt_expired");

    companion object {
        fun fromWire(value: String): SystemEvent? = entries.firstOrNull { it.wire == value }
    }
}

/** Pourquoi une session d'appel est fermée. */
enum class EndReason(val wire: String) {
    HUNG_UP("hung_up"),
    CANCELLED("cancelled"),
    CONNECTION_FAILED("connection_failed"),
    CONNECTION_LOST("connection_lost");

    companion object {
        fun fromWire(value: String): EndReason? = entries.firstOrNull { it.wire == value }
    }
}

/** Un événement, avec son origine. */
sealed class CallEvent {
    data class FromUser(val event: UserEvent) : CallEvent()
    data class FromAssistant(val event: AssistantEvent) : CallEvent()
    data class FromSystem(val event: SystemEvent) : CallEvent()

    val isFromUser: Boolean get() = this is FromUser

    /** `<origine>.<nom>`, par exemple `user.request_call`. */
    fun wire(): String = when (this) {
        is FromUser -> "user.${event.wire}"
        is FromAssistant -> "assistant.${event.wire}"
        is FromSystem -> "system.${event.wire}"
    }

    companion object {
        fun fromWire(value: String): CallEvent? {
            val dot = value.indexOf('.')
            if (dot < 0) return null
            val name = value.substring(dot + 1)
            return when (value.substring(0, dot)) {
                "user" -> UserEvent.fromWire(name)?.let { FromUser(it) }
                "assistant" -> AssistantEvent.fromWire(name)?.let { FromAssistant(it) }
                "system" -> SystemEvent.fromWire(name)?.let { FromSystem(it) }
                else -> null
            }
        }

        /** Tous les événements (tests exhaustifs). */
        fun all(): List<CallEvent> =
            UserEvent.entries.map { FromUser(it) } +
                AssistantEvent.entries.map { FromAssistant(it) } +
                SystemEvent.entries.map { FromSystem(it) }
    }
}

/** État d'un appel. */
sealed class CallState {
    /** Aucun appel, aucune proposition. */
    data object Idle : CallState()

    /** L'assistante a proposé un appel ; on attend la réponse de l'utilisateur. */
    data object Proposed : CallState()

    /** L'utilisateur veut appeler hors de sa disponibilité ; on attend sa confirmation explicite. */
    data class NeedsOverride(val reason: Reason) : CallState()

    /** L'utilisateur a demandé l'appel, la connexion s'établit. */
    data object Connecting : CallState()

    data object InCall : CallState()

    /** `idle`, `proposed`, `needs_override:<raison>`, `connecting` ou `in_call`. */
    fun wire(): String = when (this) {
        Idle -> "idle"
        Proposed -> "proposed"
        is NeedsOverride -> "needs_override:${reason.wire}"
        Connecting -> "connecting"
        InCall -> "in_call"
    }

    companion object {
        fun fromWire(value: String): CallState? {
            val colon = value.indexOf(':')
            if (colon < 0) {
                return when (value) {
                    "idle" -> Idle
                    "proposed" -> Proposed
                    "connecting" -> Connecting
                    "in_call" -> InCall
                    else -> null
                }
            }
            if (value.substring(0, colon) != "needs_override") return null
            return Reason.fromWire(value.substring(colon + 1))?.let { NeedsOverride(it) }
        }

        /** Tous les états (`NeedsOverride` avec chacune des raisons). */
        fun all(): List<CallState> =
            listOf(Idle, Proposed) + Reason.entries.map { NeedsOverride(it) } + listOf(Connecting, InCall)
    }
}

/** Ce que la plateforme doit faire à la suite d'une transition. */
sealed class CallAction {
    data object Nothing : CallAction()

    /** Ouvrir la session audio et lancer la connexion. Uniquement après un événement de l'utilisateur. */
    data object Dial : CallAction()

    /** Fermer la session audio. */
    data class Teardown(val reason: EndReason) : CallAction()

    /** `none`, `dial` ou `teardown:<raison>`. */
    fun wire(): String = when (this) {
        Nothing -> "none"
        Dial -> "dial"
        is Teardown -> "teardown:${reason.wire}"
    }

    companion object {
        fun fromWire(value: String): CallAction? {
            val colon = value.indexOf(':')
            if (colon < 0) {
                return when (value) {
                    "none" -> Nothing
                    "dial" -> Dial
                    else -> null
                }
            }
            if (value.substring(0, colon) != "teardown") return null
            return EndReason.fromWire(value.substring(colon + 1))?.let { Teardown(it) }
        }
    }
}

/** Résultat d'une transition acceptée. */
data class CallTransition(val next: CallState, val action: CallAction)

/**
 * Machine à états des appels : là où la règle obligatoire « l'assistante ne doit jamais initier
 * spontanément un appel » devient une propriété du code.
 *
 * Un appel ne démarre ([CallAction.Dial]) que sur un événement de l'**utilisateur**. L'assistante n'a
 * qu'un événement, [AssistantEvent.PROPOSE_CALL], qui crée une proposition en attente ; le système ne peut
 * qu'annoncer l'état de la connexion. Miroir de `ai-companion-core::call`, rejoué sur
 * `contract/companion/call-transitions.json`.
 */
object CallMachine {
    private fun to(next: CallState) = CallTransition(next, CallAction.Nothing)

    private fun dial() = CallTransition(CallState.Connecting, CallAction.Dial)

    private fun end(reason: EndReason) = CallTransition(CallState.Idle, CallAction.Teardown(reason))

    private val request = CallEvent.FromUser(UserEvent.REQUEST_CALL)
    private val confirm = CallEvent.FromUser(UserEvent.CONFIRM_OVERRIDE)
    private val decline = CallEvent.FromUser(UserEvent.DECLINE)
    private val hangUp = CallEvent.FromUser(UserEvent.HANG_UP)
    private val propose = CallEvent.FromAssistant(AssistantEvent.PROPOSE_CALL)
    private val connected = CallEvent.FromSystem(SystemEvent.CONNECTED)
    private val lost = CallEvent.FromSystem(SystemEvent.CONNECTION_LOST)
    private val expired = CallEvent.FromSystem(SystemEvent.PROMPT_EXPIRED)

    /**
     * Applique un événement. `null` : l'événement est ignoré et l'état ne change pas (signal tardif, doublon,
     * proposition hors disponibilité…). Tout ce qui n'est pas explicitement permis est ignoré.
     *
     * [gate] est la décision de disponibilité à l'instant de l'événement ([Availability.callGate]).
     */
    fun step(state: CallState, event: CallEvent, gate: CallGate): CallTransition? {
        val waiting = state == CallState.Idle || state == CallState.Proposed
        return when {
            // Les trois seuls endroits où un appel démarre, tous sur un événement de l'utilisateur.
            waiting && event == request -> when (gate) {
                CallGate.Open -> dial()
                is CallGate.NeedsOverride -> to(CallState.NeedsOverride(gate.reason))
            }
            state is CallState.NeedsOverride && event == confirm -> dial()

            // L'assistante peut proposer, une fois, et seulement pendant les disponibilités de l'utilisateur.
            state == CallState.Idle && event == propose && gate == CallGate.Open -> to(CallState.Proposed)

            // Refus et expiration défont une proposition ou un avertissement.
            (state == CallState.Proposed || state is CallState.NeedsOverride) &&
                (event == decline || event == expired) -> to(CallState.Idle)

            // Vie de la connexion. Aucune reconnexion automatique : après une coupure, il faut un nouvel appel.
            state == CallState.Connecting && event == connected -> to(CallState.InCall)
            state == CallState.Connecting && event == hangUp -> end(EndReason.CANCELLED)
            state == CallState.Connecting && event == lost -> end(EndReason.CONNECTION_FAILED)
            state == CallState.InCall && event == hangUp -> end(EndReason.HUNG_UP)
            state == CallState.InCall && event == lost -> end(EndReason.CONNECTION_LOST)

            else -> null
        }
    }
}
