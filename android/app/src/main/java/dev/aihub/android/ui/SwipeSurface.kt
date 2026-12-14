package dev.aihub.android.ui

import android.content.Context
import android.view.MotionEvent
import android.view.ViewConfiguration
import android.widget.FrameLayout
import dev.aihub.android.core.SwipeEvent
import dev.aihub.android.core.SwipeTracker

/**
 * Zone qui change d'instance quand on la balaie verticalement, sans gêner ce qu'elle contient.
 * - `pointers = 1` pour une barre ou un rail : les pastilles continuent de défiler à l'horizontale ;
 * - `pointers = 2` pour la page : un doigt la fait défiler comme avant, deux doigts qui montent ou descendent ensemble
 *   changent d'instance (aucun conflit avec la lecture d'une conversation).
 * La zone ne prend la main qu'une fois le geste reconnu comme vertical : son contenu reçoit alors un ACTION_CANCEL.
 */
class SwipeSurface(context: Context, pointers: Int, private val listener: Listener) : FrameLayout(context) {
    interface Listener {
        /** Le doigt bouge : [dy] sert au retour visuel. */
        fun onDrag(dy: Float)

        /** Fin du geste : +1 instance suivante, -1 précédente, 0 geste insuffisant ou annulé. */
        fun onRelease(direction: Int)
    }

    // À deux doigts, on décide avant que la page ne commence à défiler : seuil de tolérance divisé par deux.
    private val slop = ViewConfiguration.get(context).scaledTouchSlop.toFloat() / (if (pointers > 1) 2f else 1f)
    private val tracker = SwipeTracker(pointers, slop, Ui.dp(context, 48).toFloat())

    override fun onInterceptTouchEvent(ev: MotionEvent): Boolean {
        return when (feed(ev)) {
            is SwipeEvent.StartDrag -> {
                listener.onDrag(tracker.currentDy)
                true
            }
            else -> false
        }
    }

    override fun onTouchEvent(ev: MotionEvent): Boolean {
        return when (val event = feed(ev)) {
            is SwipeEvent.StartDrag -> {
                listener.onDrag(tracker.currentDy)
                true
            }
            is SwipeEvent.Dragging -> {
                listener.onDrag(event.dy)
                true
            }
            is SwipeEvent.Ended -> {
                listener.onRelease(event.direction)
                true
            }
            else -> tracker.isTracking
        }
    }

    /**
     * La page demande de ne pas être interceptée dès qu'elle commence à défiler, ce qui nous empêcherait de voir arriver le
     * deuxième doigt. On ignore volontairement cette demande : le suivi ne retient que les gestes verticaux nets.
     */
    override fun requestDisallowInterceptTouchEvent(disallowIntercept: Boolean) {
    }

    private fun feed(ev: MotionEvent): SwipeEvent {
        val count = ev.pointerCount
        var sumX = 0f
        var sumY = 0f
        for (i in 0 until count) {
            sumX += ev.getX(i)
            sumY += ev.getY(i)
        }
        val x = sumX / count
        val y = sumY / count
        return when (ev.actionMasked) {
            MotionEvent.ACTION_DOWN, MotionEvent.ACTION_POINTER_DOWN -> tracker.onDown(count, x, y)
            MotionEvent.ACTION_MOVE -> tracker.onMove(count, x, y)
            MotionEvent.ACTION_POINTER_UP -> tracker.onMove(count - 1, x, y)
            MotionEvent.ACTION_UP -> tracker.onUp()
            MotionEvent.ACTION_CANCEL -> tracker.onCancel()
            else -> SwipeEvent.None
        }
    }
}
