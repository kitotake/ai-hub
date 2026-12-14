package dev.aihub.android.ui

import android.content.Context
import android.text.TextUtils
import android.view.Gravity
import android.view.View
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.PopupMenu
import android.widget.TextView

/**
 * Barre du haut : ☰ (menu AI Hub), logo compact, instance active, « + » épinglé (toujours visible) et menu ⋮.
 * Recharger, accueil, navigateur, lien collé, gestion de l'instance et adresse e-mail du téléphone sont regroupés dans le menu ⋮.
 * Le titre sert aussi de zone de balayage vertical (instance suivante / précédente).
 */
class TopBar(private val context: Context, private val actions: ScreenActions, swipe: SwipeSurface.Listener) {
    val view = LinearLayout(context)
    private val title = Ui.text(context, "AI Hub", 16f, Ui.TEXT, bold = true)
    private val subtitle = Ui.text(context, "", 12f, Ui.MUTED)
    private val overflow = iconButton("⋮", "Plus d'actions") { showMenu() }
    private var hasActive = false

    init {
        view.orientation = LinearLayout.HORIZONTAL
        view.gravity = Gravity.CENTER_VERTICAL
        view.setBackgroundColor(Ui.BG)
        view.setPadding(Ui.dp(context, 4), 0, Ui.dp(context, 4), 0)

        view.addView(iconButton("☰", "Menu AI Hub") { actions.onOpenHub() })

        val logo = LogoView(context)
        val logoParams = LinearLayout.LayoutParams(Ui.dp(context, 24), Ui.dp(context, 24))
        logoParams.setMargins(Ui.dp(context, 2), 0, Ui.dp(context, 6), 0)
        view.addView(logo, logoParams)

        title.maxLines = 1
        title.ellipsize = TextUtils.TruncateAt.END
        subtitle.maxLines = 1
        subtitle.ellipsize = TextUtils.TruncateAt.END
        val texts = LinearLayout(context)
        texts.orientation = LinearLayout.VERTICAL
        texts.gravity = Gravity.CENTER_VERTICAL
        texts.addView(title)
        texts.addView(subtitle)
        val zone = SwipeSurface(context, 1, swipe)
        zone.addView(texts, FrameLayout.LayoutParams(Ui.MATCH, Ui.MATCH))
        view.addView(zone, LinearLayout.LayoutParams(0, Ui.MATCH, 1f))

        view.addView(addButton())
        view.addView(overflow)
    }

    fun render(titleText: String, subtitleText: String, hasActiveInstance: Boolean) {
        title.text = titleText
        subtitle.text = subtitleText
        hasActive = hasActiveInstance
    }

    private fun showMenu() {
        val popup = PopupMenu(context, overflow, Gravity.END)
        val menu = popup.menu
        if (hasActive) {
            menu.add(0, ID_RELOAD, 0, "Actualiser la page")
            menu.add(0, ID_HOME, 1, "Accueil du fournisseur")
            menu.add(0, ID_BROWSER, 2, "Ouvrir dans le navigateur")
            menu.add(0, ID_LINK, 3, "Coller un lien…")
            menu.add(0, ID_MANAGE, 4, "Gérer cette instance…")
            menu.add(0, ID_EMAIL, 5, "Adresse e-mail du téléphone…")
        }
        menu.add(0, ID_ADD, 6, "Ajouter une instance")
        menu.add(0, ID_HUB, 7, "Menu AI Hub")
        popup.setOnMenuItemClickListener { item ->
            when (item.itemId) {
                ID_RELOAD -> actions.onReloadActive()
                ID_HOME -> actions.onHomeActive()
                ID_BROWSER -> actions.onOpenExternalActive()
                ID_LINK -> actions.onPasteLinkActive()
                ID_MANAGE -> actions.onManageActive()
                ID_EMAIL -> actions.onPickEmail()
                ID_ADD -> actions.onAdd()
                ID_HUB -> actions.onOpenHub()
            }
            true
        }
        popup.show()
    }

    private fun addButton(): View {
        val button = Ui.text(context, "+", 24f, Ui.WHITE, bold = true)
        button.gravity = Gravity.CENTER
        button.contentDescription = "Ajouter une instance"
        button.background = Ui.circle(Ui.ORANGE)
        button.setOnClickListener { actions.onAdd() }
        Ui.pressFeedback(button)
        val params = LinearLayout.LayoutParams(Ui.dp(context, 44), Ui.dp(context, 44))
        params.setMargins(Ui.dp(context, 2), 0, Ui.dp(context, 2), 0)
        button.layoutParams = params
        return button
    }

    private fun iconButton(glyph: String, description: String, onClick: () -> Unit): TextView {
        val button = Ui.text(context, glyph, 22f, Ui.TEXT)
        button.gravity = Gravity.CENTER
        button.contentDescription = description
        button.setOnClickListener { onClick() }
        Ui.pressFeedback(button)
        button.layoutParams = LinearLayout.LayoutParams(Ui.dp(context, 48), Ui.dp(context, 48))
        return button
    }

    private companion object {
        const val ID_RELOAD = 1
        const val ID_HOME = 2
        const val ID_BROWSER = 3
        const val ID_LINK = 4
        const val ID_MANAGE = 5
        const val ID_EMAIL = 6
        const val ID_ADD = 7
        const val ID_HUB = 8
    }
}
