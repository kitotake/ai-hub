package dev.aihub.android.ui

import android.content.Context
import android.view.MotionEvent
import android.view.View
import dev.aihub.android.core.SwipeRule

/**
 * Écouteur de balayage vertical : doigt vers le haut = instance suivante, vers le bas = instance précédente.
 * Il s'attache à des zones dédiées (rail latéral, titre de la barre du haut), jamais à la page : les pages de chat
 * défilent en interne, et un balayage capté sur la page entrerait en conflit avec ce défilement.
 */
class VerticalSwipe(context: Context, private val onSwipe: (direction: Int) -> Unit) : View.OnTouchListener {
    private val thresholdPx = Ui.dp(context, 48).toFloat()
    private var downX = 0f
    private var downY = 0f

    override fun onTouch(view: View, event: MotionEvent): Boolean {
        when (event.actionMasked) {
            MotionEvent.ACTION_DOWN -> {
                downX = event.x
                downY = event.y
            }
            MotionEvent.ACTION_UP -> {
                val direction = SwipeRule.direction(event.x - downX, event.y - downY, thresholdPx)
                if (direction != 0) onSwipe(direction) else view.performClick()
            }
        }
        return true
    }
}
