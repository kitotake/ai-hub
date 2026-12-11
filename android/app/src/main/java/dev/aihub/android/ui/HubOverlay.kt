package dev.aihub.android.ui

import android.content.Context
import android.graphics.Color
import android.view.Gravity
import android.view.View
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.ScrollView
import dev.aihub.android.core.Account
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
    private val actions: HubActions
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
        view.visibility = View.VISIBLE
    }

    fun hide() {
        view.visibility = View.GONE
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

        content.addView(section("INSTANCES (${snapshot.accounts.size}/$MAX_ACCOUNTS)"))
        snapshot.accounts.forEachIndexed { index, account ->
            content.addView(row(snapshot, account, index), spaced())
        }
        content.addView(Ui.button(context, "+  Ajouter une instance") { actions.onAddInstance() }, spaced())

        content.addView(section("MÉMOIRE"))
        content.addView(Ui.text(context, StatusText.policyLabel(snapshot.memoryPolicy), 14f, Ui.TEXT))
        content.addView(Ui.button(context, "Modifier la politique mémoire") { actions.onMemoryPolicy(snapshot.memoryPolicy) }, spaced())

        content.addView(section("MAINTENANCE"))
        content.addView(Ui.text(context, "Suppressions de profils en attente : ${snapshot.pendingDeletions}", 14f, Ui.TEXT))
        content.addView(Ui.button(context, "Rechercher les profils orphelins") { actions.onOrphans() }, spaced())
        content.addView(Ui.button(context, "Quitter complètement (finalise les suppressions)") { actions.onQuitCompletely() }, spaced())

        content.addView(section("DIAGNOSTIC"))
        content.addView(Ui.button(context, "Laboratoire d'isolation des profils") { actions.onOpenLab() }, spaced())
        content.addView(Ui.button(context, "Copier le diagnostic") { actions.onCopyDiagnostics() }, spaced())
    }

    private fun header(): View {
        val bar = LinearLayout(context)
        bar.orientation = LinearLayout.HORIZONTAL
        bar.gravity = Gravity.CENTER_VERTICAL
        bar.addView(Ui.text(context, "AI Hub", 22f, Ui.TEXT, bold = true), LinearLayout.LayoutParams(0, Ui.WRAP, 1f))
        bar.addView(Ui.closeButton(context, "Fermer") { actions.onCloseHub() })
        return bar
    }

    private fun section(label: String): View {
        val view = Ui.text(context, label, 12f, Ui.MUTED, bold = true)
        view.setPadding(0, Ui.dp(context, 20), 0, Ui.dp(context, 8))
        return view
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
        row.background = Ui.rounded(Ui.SURFACE, Ui.dp(context, 12).toFloat())
        row.setOnClickListener { actions.onSelectInstance(account.id) }

        val avatar = Ui.text(context, (index + 1).toString(), 15f, Color.WHITE, bold = true)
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
}
