package dev.aihub.android.core

import kotlin.math.abs

/** Ce qu'un événement tactile change dans le suivi d'un balayage. */
sealed class SwipeEvent {
    object None : SwipeEvent()

    /** Le geste est un balayage vertical net : la zone doit prendre la main (la page reçoit alors un ACTION_CANCEL). */
    object StartDrag : SwipeEvent()

    /** Le doigt bouge : `dy` sert au retour visuel. */
    data class Dragging(val dy: Float) : SwipeEvent()

    /** Fin du geste : +1 instance suivante, -1 précédente, 0 geste insuffisant ou annulé. */
    data class Ended(val direction: Int) : SwipeEvent()
}

/**
 * Machine à états d'un balayage vertical, indépendante d'Android (testée sur JVM).
 * [requiredPointers] : nombre de doigts du geste. 1 pour une barre ou un rail ; 2 pour balayer la page sans gêner son
 * défilement (un doigt fait défiler la page, deux doigts qui montent ou descendent ensemble changent d'instance).
 * Les coordonnées fournies sont celles du centre des doigts : un pincement (doigts qui s'écartent) ne bouge pas ce centre.
 */
class SwipeTracker(
    private val requiredPointers: Int,
    private val slopPx: Float,
    private val thresholdPx: Float
) {
    private enum class Phase { IDLE, ARMED, DRAGGING, REJECTED }

    private var phase = Phase.IDLE
    private var startX = 0f
    private var startY = 0f
    private var dx = 0f
    private var dy = 0f

    val currentDy: Float get() = dy
    val isTracking: Boolean get() = phase == Phase.ARMED || phase == Phase.DRAGGING

    fun onDown(pointers: Int, x: Float, y: Float): SwipeEvent {
        if (phase == Phase.DRAGGING) return finish(rejectAfter = true)
        phase = when {
            pointers == requiredPointers -> Phase.ARMED
            pointers < requiredPointers -> Phase.IDLE
            else -> Phase.REJECTED
        }
        startX = x
        startY = y
        dx = 0f
        dy = 0f
        return SwipeEvent.None
    }

    /** `pointers` est le nombre de doigts encore posés ; il change quand un doigt se lève (ACTION_POINTER_UP). */
    fun onMove(pointers: Int, x: Float, y: Float): SwipeEvent {
        when (phase) {
            Phase.ARMED -> {
                if (pointers != requiredPointers) {
                    phase = Phase.IDLE
                    return SwipeEvent.None
                }
                dx = x - startX
                dy = y - startY
                val horizontal = abs(dx)
                val vertical = abs(dy)
                if (vertical >= slopPx && vertical > DOMINANCE * horizontal) {
                    phase = Phase.DRAGGING
                    return SwipeEvent.StartDrag
                }
                if (horizontal >= slopPx && horizontal >= vertical) phase = Phase.REJECTED
                return SwipeEvent.None
            }
            Phase.DRAGGING -> {
                if (pointers != requiredPointers) return finish(rejectAfter = true)
                dx = x - startX
                dy = y - startY
                return SwipeEvent.Dragging(dy)
            }
            else -> return SwipeEvent.None
        }
    }

    fun onUp(): SwipeEvent = if (phase == Phase.DRAGGING) finish(rejectAfter = false) else reset()

    fun onCancel(): SwipeEvent {
        val wasDragging = phase == Phase.DRAGGING
        reset()
        return if (wasDragging) SwipeEvent.Ended(0) else SwipeEvent.None
    }

    private fun finish(rejectAfter: Boolean): SwipeEvent {
        val direction = SwipeRule.direction(dx, dy, thresholdPx)
        reset()
        if (rejectAfter) phase = Phase.REJECTED
        return SwipeEvent.Ended(direction)
    }

    private fun reset(): SwipeEvent {
        phase = Phase.IDLE
        dx = 0f
        dy = 0f
        return SwipeEvent.None
    }

    private companion object {
        const val DOMINANCE = 1.5f
    }
}
