package dev.aihub.android.core

import kotlin.math.abs

/** Décide si un geste est un balayage vertical net. Logique pure (les pixels sont fournis par l'écran). */
object SwipeRule {
    /** +1 : instance suivante (doigt vers le haut) ; -1 : instance précédente (doigt vers le bas) ; 0 : geste ignoré. */
    fun direction(dx: Float, dy: Float, thresholdPx: Float): Int {
        val vertical = abs(dy)
        if (vertical < thresholdPx || vertical <= DOMINANCE * abs(dx)) return 0
        return if (dy < 0f) 1 else -1
    }

    private const val DOMINANCE = 1.5f
}
