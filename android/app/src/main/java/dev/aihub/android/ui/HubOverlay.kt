package dev.aihub.android.ui

import android.content.Context
import android.view.Gravity
import android.view.View
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.Switch
import dev.aihub.android.core.Account
import dev.aihub.android.core.HubPreferences
import dev.aihub.android.core.MAX_ACCOUNTS
import dev.aihub.android.core.MemoryPolicy
import dev.aihub.android.core.Providers
import dev.aihub.android.core.Snapshot

interface HubActions {
    fun onCloseHub()
    fun onAddInstance()
    fun onSelectInstance(id: String)
    fun onInstanceMenu(account: Account, index: Int, count: Int)
    fun onMemoryPolicy(current: MemoryPolicy)
    fun onOrphans()
    fun onOpenLab()
    fun onCopyDiagnostics()
    fun onQuitCompletely()
    fun onDismissNotice()
}

/** Panneau « Hub » (natif pour l'instant ; l'interface React d'AI Hub viendra le remplacer derrière les mêmes commandes). */
class HubOverlay(
    private val context: Context,
    private val actions: HubActions,
    private val prefs: HubPreferences
) {
    val view = FrameLayout(context)
    private val content = LinearLayout(context)

    init {
        view.setBackgroundColor(Ui.BG)
        view.isClickable = true
        view.visibility = View.GONE
        val scroll = ScrollView(context)
        content.orientation = LinearLayout.VERTICAL
        content.setPadding(Ui.dp(context, 16), Ui.dp(context, 12), Ui.dp(context, 16), Ui.dp(context, 24))
        scroll.addView(content, FrameLayout.LayoutParams(Ui.MATCH, Ui.WRAP))
        view.addView(scroll, FrameLayout.LayoutParams(Ui.MATCH, Ui.MATCH))
    }

    fun show() {
        view.animate().cancel()
        view.alpha = 0f
        view.visibility = View.VISIBLE
        view.animate().alpha(1f).setDuration(FADE_MS).start()
    }

    fun hide() {
        view.animate().cancel()
        view.animate().alpha(0f).setDuration(FADE_MS).withEndAction {
            view.visibility = View.GONE
            view.alpha = 1f
        }.start()
    }

    fun isShown(): Boolean = view.visibility == View.VISIBLE

    fun render(snapshot: Snapshot) {
        content.removeAllViews()
        content.addView(header())

        val notice = snapshot.notice
        if (notice != null) content.addView(banner(notice, Ui.SURFACE_HIGH, "OK") { actions.onDismissNotice() })
        if (!snapshot.isolationSupported) {
            content.addView(
                banner(
                    "Isolation des sessions indisponible : mettez à jour « Android System WebView » (MULTI_PROFILE absent).",
                    Ui.DANGER, null
                ) {}
            )
        }
        if (snapshot.degraded) {
            content.addView(
                banner("Mode dégradé : l'état était illisible. La purge de profils est désactivée.", Ui.WARNING, null) {}
            )
        }

        content.addView(section("GESTION DES INSTANCES (${snapshot.accounts.size}/$MAX_ACCOUNTS)"))
        snapshot.accounts.forEachIndexed { index, account ->
            content.addView(row(snapshot, account, index), spaced())
        }
        content.addView(Ui.primaryButton(context, "+  Ajouter une instance") { actions.onAddInstance() }, spaced())

        content.addView(section("PARAMÈTRES"))
        val settings = Ui.card(context)
        settings.addView(endOfListSwitch())
        settings.addView(
            Ui.text(
                context,
                "Désactivé : au bout de la liste, un balayage vers le haut revient à la première instance.",
                12f, Ui.MUTED
            )
        )
        content.addView(settings, spaced())

        content.addView(section("GESTION DE LA MÉMOIRE"))
        val memory = Ui.card(context)
        memory.addView(Ui.text(context, StatusText.policyLabel(snapshot.memoryPolicy), 14f, Ui.TEXT))
        memory.addView(Ui.button(context, "Modifier la politique mémoire") { actions.onMemoryPolicy(snapshot.memoryPolicy) }, spaced())
        content.addView(memory, spaced())

        content.addView(section("MAINTENANCE"))
        val maintenance = Ui.card(context)
        maintenance.addView(Ui.text(context, "Suppressions de profils en attente : ${snapshot.pendingDeletions}", 14f, Ui.TEXT))
        maintenance.addView(Ui.button(context, "Rechercher les profils orphelins") { actions.onOrphans() }, spaced())
        content.addView(maintenance, spaced())

        content.addView(section("LABORATOIRE D'ISOLATION"))
        content.addView(Ui.button(context, "Laboratoire d'isolation des profils") { actions.onOpenLab() }, spaced())

        content.addView(section("DIAGNOSTIC"))
        content.addView(Ui.button(context, "Copier le diagnostic") { actions.onCopyDiagnostics() }, spaced())

        content.addView(section("QUITTER"))
        content.addView(Ui.button(context, "Quitter complètement (finalise les suppressions)") { actions.onQuitCompletely() }, spaced())
    }

    private fun header(): View {
        val bar = LinearLayout(context)
        bar.orientation = LinearLayout.HORIZONTAL
        bar.gravity = Gravity.CENTER_VERTICAL
        bar.addView(LogoView(context), LinearLayout.LayoutParams(Ui.dp(context, 40), Ui.dp(context, 40)))
        val title = Ui.text(context, "AI Hub", 24f, Ui.TEXT, bold = true)
        title.setPadding(Ui.dp(context, 12), 0, 0, 0)
        bar.addView(title, LinearLayout.LayoutParams(0, Ui.WRAP, 1f))
        bar.addView(Ui.closeButton(context, "Fermer") { actions.onCloseHub() })
        return bar
    }

    private fun section(label: String): View {
        val view = Ui.text(context, label, 12f, Ui.AMBER, bold = true)
        view.letterSpacing = 0.08f
        view.setPadding(0, Ui.dp(context, 20), 0, Ui.dp(context, 8))
        return view
    }

    /** Case cochée = la fenêtre de fin de liste est proposée ; décochée = le balayage boucle sur la première instance. */
    private fun endOfListSwitch(): View {
        val toggle = Switch(context)
        toggle.text = "Proposer de créer une instance au bout de la liste"
        toggle.textSize = 14f
        toggle.setTextColor(Ui.TEXT)
        toggle.isChecked = !prefs.hideEndOfListDialog
        toggle.setOnCheckedChangeListener { _, checked -> prefs.hideEndOfListDialog = !checked }
        return toggle
    }

    private fun banner(message: String, color: Int, action: String?, onAction: () -> Unit): View {
        val box = LinearLayout(context)
        box.orientation = LinearLayout.HORIZONTAL
        box.gravity = Gravity.CENTER_VERTICAL
        box.setPadding(Ui.dp(context, 12), Ui.dp(context, 10), Ui.dp(context, 12), Ui.dp(context, 10))
        box.background = Ui.rounded(color, Ui.dp(context, 10).toFloat())
        box.addView(Ui.text(context, message, 13f, Ui.TEXT), LinearLayout.LayoutParams(0, Ui.WRAP, 1f))
        if (action != null) box.addView(Ui.button(context, action) { onAction() })
        val params = LinearLayout.LayoutParams(Ui.MATCH, Ui.WRAP)
        params.topMargin = Ui.dp(context, 12)
        box.layoutParams = params
        return box
    }

    private fun row(snapshot: Snapshot, account: Account, index: Int): View {
        val row = LinearLayout(context)
        row.orientation = LinearLayout.HORIZONTAL
        row.gravity = Gravity.CENTER_VERTICAL
        row.setPadding(Ui.dp(context, 12), Ui.dp(context, 10), Ui.dp(context, 4), Ui.dp(context, 10))
        val active = account.id == snapshot.activeId
        row.background = Ui.cardBackground(context, stroke = if (active) Ui.AMBER else Ui.BORDER)
        row.setOnClickListener { actions.onSelectInstance(account.id) }

        val avatar = Ui.text(context, (index + 1).toString(), 15f, Ui.WHITE, bold = true)
        avatar.gravity = Gravity.CENTER
        avatar.background = Ui.circle(Ui.hueColor(account.hue))
        row.addView(avatar, LinearLayout.LayoutParams(Ui.dp(context, 40), Ui.dp(context, 40)))

        val status = StatusText.describe(snapshot.statuses[account.id], account.id in snapshot.openIds)
        val texts = LinearLayout(context)
        texts.orientation = LinearLayout.VERTICAL
        texts.setPadding(Ui.dp(context, 12), 0, Ui.dp(context, 8), 0)
        texts.addView(Ui.text(context, account.name, 16f, Ui.TEXT, bold = true))
        texts.addView(Ui.text(context, Providers.byIdOrDefault(account.provider).name + " · " + status, 12f, Ui.MUTED))
        row.addView(texts, LinearLayout.LayoutParams(0, Ui.WRAP, 1f))

        val menu = Ui.text(context, "…", 24f, Ui.TEXT)
        menu.gravity = Gravity.CENTER
        menu.contentDescription = "Actions pour " + account.name
        menu.setOnClickListener { actions.onInstanceMenu(account, index, snapshot.accounts.size) }
        row.addView(menu, LinearLayout.LayoutParams(Ui.dp(context, 48), Ui.dp(context, 48)))
        return row
    }

    private fun spaced(): LinearLayout.LayoutParams {
        val params = LinearLayout.LayoutParams(Ui.MATCH, Ui.WRAP)
        params.topMargin = Ui.dp(context, 8)
        return params
    }

    private companion object {
        const val FADE_MS = 140L
    }
}
