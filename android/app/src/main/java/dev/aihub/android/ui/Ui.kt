package dev.aihub.android.ui

import android.content.Context
import android.graphics.Color
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.view.Gravity
import android.view.ViewGroup
import android.widget.TextView
import android.widget.Toast
import dev.aihub.android.core.CommandException

object Ui {
    const val MATCH = ViewGroup.LayoutParams.MATCH_PARENT
    const val WRAP = ViewGroup.LayoutParams.WRAP_CONTENT

    val BG: Int = Color.parseColor("#0F1115")
    val SURFACE: Int = Color.parseColor("#171A21")
    val SURFACE_HIGH: Int = Color.parseColor("#232938")
    val TEXT: Int = Color.parseColor("#E8EAF0")
    val MUTED: Int = Color.parseColor("#8A91A3")
    val ACCENT: Int = Color.parseColor("#7AA2FF")
    val DANGER: Int = Color.parseColor("#7A2B2E")
    val WARNING: Int = Color.parseColor("#6B5320")

    /** Rouge des boutons « Fermer » : texte blanc dessus à 5,6:1, forme du bouton contre [BG] à 3,4:1. */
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
        return view
    }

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
