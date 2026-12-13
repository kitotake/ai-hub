package dev.aihub.android.ui

import android.content.Context
import android.graphics.Color
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.view.Gravity
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup
import android.widget.TextView
import android.widget.Toast
import dev.aihub.android.core.CommandException

object Ui {
    const val MATCH = ViewGroup.LayoutParams.MATCH_PARENT
    const val WRAP = ViewGroup.LayoutParams.WRAP_CONTENT

    // Identité « AI Hub Mobile » : noir OLED, surfaces anthracite chaud, orange cuivré, cyan, jaune d'avertissement.
    val BG: Int = Color.parseColor("#000000")
    val SURFACE: Int = Color.parseColor("#11100F")
    val SURFACE_HIGH: Int = Color.parseColor("#1C1A18")
    val TEXT: Int = Color.parseColor("#F5F1EC")
    val MUTED: Int = Color.parseColor("#9B948C")

    /** Orange cuivré : actions principales (texte blanc dessus à 5,2:1, forme du bouton contre [BG] à 4,1:1). */
    val ORANGE: Int = Color.parseColor("#C2410C")

    /** Orange clair : anneaux et textes sur fond sombre (9,3:1 sur [BG]). */
    val ORANGE_LIGHT: Int = Color.parseColor("#FB923C")
    val CYAN: Int = Color.parseColor("#22D3EE")
    val AMBER: Int = Color.parseColor("#FFC53D")
    val ACCENT: Int = ORANGE
    val DANGER: Int = Color.parseColor("#7A2B2E")
    val WARNING: Int = Color.parseColor("#6B5320")

    /** Rouge des boutons « Fermer » : texte blanc dessus à 5,6:1, forme du bouton contre [BG] à 3,7:1. */
    val CLOSE_RED: Int = Color.parseColor("#C62828")

    fun dp(context: Context, value: Int): Int = (value * context.resources.displayMetrics.density + 0.5f).toInt()

    fun hueColor(hue: Int): Int = Color.HSVToColor(floatArrayOf(hue.toFloat(), 0.55f, 0.62f))

    fun rounded(color: Int, radiusPx: Float): GradientDrawable {
        val drawable = GradientDrawable()
        drawable.setColor(color)
        drawable.setCornerRadius(radiusPx)
        return drawable
    }

    fun circle(color: Int): GradientDrawable {
        val drawable = GradientDrawable()
        drawable.setShape(GradientDrawable.OVAL)
        drawable.setColor(color)
        return drawable
    }

    fun text(context: Context, value: String, sizeSp: Float, color: Int, bold: Boolean = false): TextView {
        val view = TextView(context)
        view.text = value
        view.textSize = sizeSp
        view.setTextColor(color)
        if (bold) view.setTypeface(view.typeface, Typeface.BOLD)
        return view
    }

    fun button(context: Context, label: String, onClick: () -> Unit): TextView {
        val view = text(context, label, 14f, TEXT, bold = true)
        view.gravity = Gravity.CENTER
        view.setPadding(dp(context, 14), dp(context, 12), dp(context, 14), dp(context, 12))
        view.background = rounded(SURFACE_HIGH, dp(context, 10).toFloat())
        view.setOnClickListener { onClick() }
        pressFeedback(view)
        return view
    }

    /** Action principale : orange cuivré, texte blanc. */
    fun primaryButton(context: Context, label: String, onClick: () -> Unit): TextView {
        val view = button(context, label, onClick)
        view.setTextColor(Color.WHITE)
        view.background = rounded(ORANGE, dp(context, 10).toFloat())
        return view
    }

    /** Léger effet d'appui. L'écouteur ne consomme jamais l'événement : le clic et l'accessibilité restent intacts. */
    fun pressFeedback(view: View) {
        view.setOnTouchListener { v, event ->
            when (event.actionMasked) {
                MotionEvent.ACTION_DOWN -> v.animate().scaleX(PRESSED_SCALE).scaleY(PRESSED_SCALE).setDuration(80).start()
                MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> v.animate().scaleX(1f).scaleY(1f).setDuration(120).start()
            }
            false
        }
    }

    private const val PRESSED_SCALE = 0.95f

    /** Bouton « Fermer » : même gabarit que [button], en rouge plein avec texte blanc pour qu'on le repère tout de suite. */
    fun closeButton(context: Context, label: String, onClick: () -> Unit): TextView {
        val view = button(context, label, onClick)
        view.setTextColor(Color.WHITE)
        view.background = rounded(CLOSE_RED, dp(context, 10).toFloat())
        return view
    }

    fun toast(context: Context, message: String) {
        Toast.makeText(context, message, Toast.LENGTH_LONG).show()
    }

    /** Exécute une commande du moteur ; une erreur de validation devient un message, jamais un plantage. */
    fun guard(context: Context, action: () -> Unit) {
        try {
            action()
        } catch (e: CommandException) {
            toast(context, e.message ?: "Action impossible.")
        }
    }
}
