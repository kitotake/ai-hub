package dev.aihub.android.ui

import android.content.Context
import android.content.res.ColorStateList
import android.graphics.Color
import android.text.TextUtils
import android.view.Gravity
import android.view.View
import android.widget.FrameLayout
import android.widget.HorizontalScrollView
import android.widget.LinearLayout
import android.widget.ProgressBar
import android.widget.TextView
import dev.aihub.android.core.Providers
import dev.aihub.android.core.Snapshot

interface ScreenActions {
    fun onSelect(id: String)
    fun onAdd()
    fun onOpenHub()
    fun onReloadActive()
    fun onHomeActive()
    fun onOpenExternalActive()
    fun onPickEmail()
}

/** Écran principal : barre du haut (instance active), zone des WebView, sélecteur d'instances en bas. Les panneaux s'empilent dans `overlayContainer`. */
class MainScreen(
    private val context: Context,
    private val actions: ScreenActions
) {
    val root = LinearLayout(context)
    val webContainer = FrameLayout(context)
    val overlayContainer = FrameLayout(context)

    private val title = Ui.text(context, "AI Hub", 16f, Ui.TEXT, bold = true)
    private val subtitle = Ui.text(context, "", 12f, Ui.MUTED)
    private val progress = ProgressBar(context, null, android.R.attr.progressBarStyleHorizontal)
    private val chips = LinearLayout(context)
    private val googleBanner = LinearLayout(context)
    private val emptyState = Ui.text(context, "Aucune instance.\nTouchez « + » pour ajouter un compte.", 15f, Ui.MUTED)

    init {
        root.orientation = LinearLayout.VERTICAL
        root.setBackgroundColor(Ui.BG)
        root.addView(buildTopBar(), LinearLayout.LayoutParams(Ui.MATCH, Ui.dp(context, 56)))
        root.addView(buildProgress(), LinearLayout.LayoutParams(Ui.MATCH, Ui.dp(context, 2)))
        root.addView(buildGoogleBanner(), LinearLayout.LayoutParams(Ui.MATCH, Ui.WRAP))
        root.addView(buildContent(), LinearLayout.LayoutParams(Ui.MATCH, 0, 1f))
        root.addView(buildBottomBar(), LinearLayout.LayoutParams(Ui.MATCH, Ui.dp(context, 64)))
    }

    fun render(snapshot: Snapshot) {
        val active = snapshot.accounts.firstOrNull { it.id == snapshot.activeId }
        val onGoogle = active != null &&
            StatusText.isGoogleSignIn(snapshot.statuses[active.id], active.id in snapshot.openIds)
        googleBanner.visibility = if (onGoogle) View.VISIBLE else View.GONE
        if (active == null) {
            title.text = "AI Hub"
            subtitle.text = if (snapshot.isolationSupported) "" else "Isolation des sessions indisponible"
        } else {
            val status = StatusText.describe(snapshot.statuses[active.id], active.id in snapshot.openIds)
            title.text = active.name
            subtitle.text = Providers.byIdOrDefault(active.provider).name + " · " + status
        }
        emptyState.visibility = if (snapshot.accounts.isEmpty()) View.VISIBLE else View.GONE
        renderChips(snapshot)
    }

    fun setProgress(percent: Int) {
        progress.progress = percent
        progress.visibility = if (percent in 1..99) View.VISIBLE else View.INVISIBLE
    }

    private fun buildTopBar(): View {
        val bar = LinearLayout(context)
        bar.orientation = LinearLayout.HORIZONTAL
        bar.gravity = Gravity.CENTER_VERTICAL
        bar.setBackgroundColor(Ui.SURFACE)
        bar.setPadding(Ui.dp(context, 4), 0, Ui.dp(context, 4), 0)

        bar.addView(iconButton("☰", "Menu") { actions.onOpenHub() })

        title.maxLines = 1
        title.ellipsize = TextUtils.TruncateAt.END
        subtitle.maxLines = 1
        subtitle.ellipsize = TextUtils.TruncateAt.END
        val texts = LinearLayout(context)
        texts.orientation = LinearLayout.VERTICAL
        texts.addView(title)
        texts.addView(subtitle)
        bar.addView(texts, LinearLayout.LayoutParams(0, Ui.WRAP, 1f))

        bar.addView(iconButton("↻", "Recharger") { actions.onReloadActive() })
        bar.addView(iconButton("⌂", "Page d'accueil du fournisseur") { actions.onHomeActive() })
        bar.addView(iconButton("↗", "Ouvrir dans le navigateur") { actions.onOpenExternalActive() })
        return bar
    }

    private fun iconButton(glyph: String, description: String, onClick: () -> Unit): TextView {
        val view = Ui.text(context, glyph, 20f, Ui.TEXT)
        view.gravity = Gravity.CENTER
        view.contentDescription = description
        view.setOnClickListener { onClick() }
        view.layoutParams = LinearLayout.LayoutParams(Ui.dp(context, 44), Ui.dp(context, 44))
        return view
    }

    /** Bandeau persistant : une redirection vers accounts.google.com dans la page n'est pas une popup, rien d'autre ne la signale. */
    private fun buildGoogleBanner(): View {
        googleBanner.orientation = LinearLayout.VERTICAL
        googleBanner.setBackgroundColor(Ui.DANGER)
        val pad = Ui.dp(context, 12)
        googleBanner.setPadding(pad, Ui.dp(context, 10), pad, Ui.dp(context, 10))
        googleBanner.visibility = View.GONE

        val message = Ui.text(
            context,
            "Google refuse la connexion dans une appli intégrée. Revenez à l'accueil et connectez-vous par e-mail (« Mon adresse » la copie depuis le téléphone), ou passez par le navigateur.",
            13f, Color.WHITE
        )
        googleBanner.addView(message)

        val buttons = LinearLayout(context)
        buttons.orientation = LinearLayout.HORIZONTAL
        buttons.setPadding(0, Ui.dp(context, 8), 0, 0)
        buttons.addView(bannerButton("Accueil") { actions.onHomeActive() }, bannerParams(0, 3))
        buttons.addView(bannerButton("Mon adresse") { actions.onPickEmail() }, bannerParams(3, 3))
        buttons.addView(bannerButton("Navigateur") { actions.onOpenExternalActive() }, bannerParams(3, 0))
        googleBanner.addView(buttons)
        return googleBanner
    }

    private fun bannerButton(label: String, onClick: () -> Unit): TextView {
        val view = Ui.button(context, label, onClick)
        view.textSize = 13f
        view.setPadding(Ui.dp(context, 6), Ui.dp(context, 10), Ui.dp(context, 6), Ui.dp(context, 10))
        return view
    }

    private fun bannerParams(leftDp: Int, rightDp: Int): LinearLayout.LayoutParams {
        val params = LinearLayout.LayoutParams(0, Ui.WRAP, 1f)
        params.setMargins(Ui.dp(context, leftDp), 0, Ui.dp(context, rightDp), 0)
        return params
    }

    private fun buildProgress(): View {
        progress.isIndeterminate = false
        progress.max = 100
        progress.progressTintList = ColorStateList.valueOf(Ui.ACCENT)
        progress.visibility = View.INVISIBLE
        return progress
    }

    private fun buildContent(): View {
        val frame = FrameLayout(context)
        frame.addView(webContainer, FrameLayout.LayoutParams(Ui.MATCH, Ui.MATCH))
        emptyState.gravity = Gravity.CENTER
        frame.addView(emptyState, FrameLayout.LayoutParams(Ui.MATCH, Ui.MATCH))
        frame.addView(overlayContainer, FrameLayout.LayoutParams(Ui.MATCH, Ui.MATCH))
        return frame
    }

    private fun buildBottomBar(): View {
        val scroll = HorizontalScrollView(context)
        scroll.isHorizontalScrollBarEnabled = false
        scroll.isFillViewport = true
        scroll.setBackgroundColor(Ui.SURFACE)
        chips.orientation = LinearLayout.HORIZONTAL
        chips.gravity = Gravity.CENTER_VERTICAL
        chips.setPadding(Ui.dp(context, 8), 0, Ui.dp(context, 8), 0)
        scroll.addView(chips, FrameLayout.LayoutParams(Ui.WRAP, Ui.MATCH))
        return scroll
    }

    private fun renderChips(snapshot: Snapshot) {
        chips.removeAllViews()
        snapshot.accounts.forEachIndexed { index, account ->
            val chip = Ui.text(context, (index + 1).toString(), 16f, Color.WHITE, bold = true)
            chip.gravity = Gravity.CENTER
            val background = Ui.circle(Ui.hueColor(account.hue))
            if (account.id == snapshot.activeId) background.setStroke(Ui.dp(context, 3), Ui.TEXT)
            chip.background = background
            chip.contentDescription = account.name
            chip.setOnClickListener { actions.onSelect(account.id) }
            chip.setOnLongClickListener {
                actions.onOpenHub()
                true
            }
            chips.addView(chip, chipParams())
        }
        val add = Ui.text(context, "+", 26f, Ui.TEXT)
        add.gravity = Gravity.CENTER
        add.contentDescription = "Ajouter une instance"
        add.background = Ui.circle(Ui.SURFACE_HIGH)
        add.setOnClickListener { actions.onAdd() }
        chips.addView(add, chipParams())
    }

    private fun chipParams(): LinearLayout.LayoutParams {
        val params = LinearLayout.LayoutParams(Ui.dp(context, 44), Ui.dp(context, 44))
        params.setMargins(Ui.dp(context, 4), 0, Ui.dp(context, 4), 0)
        return params
    }
}
