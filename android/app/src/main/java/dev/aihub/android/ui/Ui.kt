package dev.aihub.android.ui

import android.content.Context
import android.graphics.Color
import android.graphics.Typeface
import android.graphics.drawable.Drawable
import android.graphics.drawable.GradientDrawable
import android.graphics.drawable.StateListDrawable
import android.view.Gravity
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup
import android.widget.EditText
import android.widget.LinearLayout
import android.widget.TextView
import android.widget.Toast
import dev.aihub.android.core.CommandException
import dev.aihub.android.core.ThemePalette

/**
 * Système de thème « OLED black × burnt orange × dark copper ». Les couleurs viennent toutes de [ThemePalette] : aucune valeur
 * hexadécimale ailleurs dans l'interface. Les composants (boutons, carte, champ) sont définis ici une fois pour toutes.
 */
object Ui {
    const val MATCH = ViewGroup.LayoutParams.MATCH_PARENT
    const val WRAP = ViewGroup.LayoutParams.WRAP_CONTENT

    val BG: Int = ThemePalette.BG
    val SURFACE: Int = ThemePalette.BG_ALT
    val CARD: Int = ThemePalette.CARD
    val SURFACE_HIGH: Int = ThemePalette.ELEVATED
    val TEXT: Int = ThemePalette.TEXT
    val MUTED: Int = ThemePalette.TEXT_MUTED
    val BORDER: Int = ThemePalette.BORDER

    /** Orange brûlé : accent principal (actions importantes). */
    val ORANGE: Int = ThemePalette.BURNT

    /** Cuivre : détails décoratifs, séparations, bordures des boutons secondaires. */
    val COPPER: Int = ThemePalette.COPPER

    /** Ambre : éléments secondaires et états actifs (instance active, focus, titres de section). */
    val AMBER: Int = ThemePalette.AMBER
    val SUCCESS: Int = ThemePalette.SUCCESS
    val ERROR: Int = ThemePalette.ERROR
    val WHITE: Int = ThemePalette.WHITE
    val ACCENT: Int = ORANGE
    val DANGER: Int = ThemePalette.ERROR_CONTAINER
    val WARNING: Int = ThemePalette.WARNING_CONTAINER

    /** Rouge des boutons « Fermer » : plus profond que [ERROR] pour que le texte blanc reste lisible (5,6:1). */
    val CLOSE_RED: Int = ThemePalette.CLOSE_RED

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

    /** Fond de carte : surface sombre, coins arrondis, bordure discrète. */
    fun cardBackground(context: Context, fill: Int = CARD, stroke: Int = BORDER): GradientDrawable {
        val drawable = rounded(fill, dp(context, 14).toFloat())
        drawable.setStroke(dp(context, 1), stroke)
        return drawable
    }

    /** Carte verticale prête à recevoir du contenu. */
    fun card(context: Context): LinearLayout {
        val view = LinearLayout(context)
        view.orientation = LinearLayout.VERTICAL
        view.background = cardBackground(context)
        view.setPadding(dp(context, 12), dp(context, 12), dp(context, 12), dp(context, 12))
        return view
    }

    fun text(context: Context, value: String, sizeSp: Float, color: Int, bold: Boolean = false): TextView {
        val view = TextView(context)
        view.text = value
        view.textSize = sizeSp
        view.setTextColor(color)
        if (bold) view.setTypeface(view.typeface, Typeface.BOLD)
        return view
    }

    private fun buttonBase(context: Context, label: String, textColor: Int): TextView {
        val view = text(context, label, 14f, textColor, bold = true)
        view.gravity = Gravity.CENTER
        view.minHeight = dp(context, 44)
        view.setPadding(dp(context, 14), dp(context, 12), dp(context, 14), dp(context, 12))
        return view
    }

    private fun pressable(normal: Drawable, pressed: Drawable): StateListDrawable {
        val states = StateListDrawable()
        states.addState(intArrayOf(android.R.attr.state_pressed), pressed)
        states.addState(intArrayOf(), normal)
        return states
    }

    /** Bouton secondaire : surface sombre, bordure cuivre discrète, texte blanc cassé. */
    fun button(context: Context, label: String, onClick: () -> Unit): TextView {
        val view = buttonBase(context, label, TEXT)
        val radius = dp(context, 10).toFloat()
        val normal = rounded(CARD, radius)
        normal.setStroke(dp(context, 1), COPPER)
        val pressed = rounded(SURFACE_HIGH, radius)
        pressed.setStroke(dp(context, 1), COPPER)
        view.background = pressable(normal, pressed)
        view.setOnClickListener { onClick() }
        pressFeedback(view)
        return view
    }

    /** Bouton principal : orange brûlé, texte blanc, légèrement assombri quand on appuie. */
    fun primaryButton(context: Context, label: String, onClick: () -> Unit): TextView {
        val view = buttonBase(context, label, WHITE)
        val radius = dp(context, 10).toFloat()
        view.background = pressable(rounded(ORANGE, radius), rounded(ThemePalette.darken(ORANGE, PRESSED_DARKEN), radius))
        view.setOnClickListener { onClick() }
        pressFeedback(view)
        return view
    }

    /** Bouton destructif : le rouge est réservé aux actions sensibles. */
    fun destructiveButton(context: Context, label: String, onClick: () -> Unit): TextView {
        val view = buttonBase(context, label, ERROR)
        val radius = dp(context, 10).toFloat()
        val normal = rounded(CARD, radius)
        normal.setStroke(dp(context, 1), ERROR)
        val pressed = rounded(DANGER, radius)
        pressed.setStroke(dp(context, 1), ERROR)
        view.background = pressable(normal, pressed)
        view.setOnClickListener { onClick() }
        pressFeedback(view)
        return view
    }

    /** Bouton « Fermer » : rouge plein avec texte blanc pour qu'on le repère tout de suite. */
    fun closeButton(context: Context, label: String, onClick: () -> Unit): TextView {
        val view = buttonBase(context, label, WHITE)
        val radius = dp(context, 10).toFloat()
        view.background = pressable(rounded(CLOSE_RED, radius), rounded(ThemePalette.darken(CLOSE_RED, PRESSED_DARKEN), radius))
        view.setOnClickListener { onClick() }
        pressFeedback(view)
        return view
    }

    /** Champ de saisie : fond secondaire, texte blanc cassé, bordure discrète qui passe à l'ambre quand il a le focus. */
    fun styleInput(context: Context, input: EditText) {
        input.setTextColor(TEXT)
        input.setHintTextColor(MUTED)
        val radius = dp(context, 10).toFloat()
        val idle = rounded(SURFACE, radius)
        idle.setStroke(dp(context, 1), BORDER)
        val focused = rounded(SURFACE, radius)
        focused.setStroke(dp(context, 2), AMBER)
        val states = StateListDrawable()
        states.addState(intArrayOf(android.R.attr.state_focused), focused)
        states.addState(intArrayOf(), idle)
        input.background = states
        input.setPadding(dp(context, 12), dp(context, 10), dp(context, 12), dp(context, 10))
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
    private const val PRESSED_DARKEN = 0.85f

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
