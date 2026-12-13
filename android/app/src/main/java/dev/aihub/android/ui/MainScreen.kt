package dev.aihub.android.ui

import android.content.Context
import android.content.res.ColorStateList
import android.graphics.Color
import android.os.Bundle
import android.view.Gravity
import android.view.View
import android.view.accessibility.AccessibilityNodeInfo
import android.view.animation.DecelerateInterpolator
import android.view.animation.OvershootInterpolator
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
    fun onManageActive()
    fun onPasteLinkActive()

    /** Balayage vertical : +1 = instance suivante, -1 = instance précédente. */
    fun onSwipe(direction: Int)
}

/**
 * Écran principal : barre du haut, zone des WebView avec son rail de balayage vertical, sélecteur d'instances en bas.
 * Les panneaux s'empilent dans `overlayContainer`.
 */
class MainScreen(
    private val context: Context,
    private val actions: ScreenActions
) {
    val root = LinearLayout(context)
    val webContainer = FrameLayout(context)
    val overlayContainer = FrameLayout(context)

    private val topBar = TopBar(context, actions)
    private val progress = ProgressBar(context, null, android.R.attr.progressBarStyleHorizontal)
    private val chips = LinearLayout(context)
    private val chipsScroll = HorizontalScrollView(context)
    private val rail = LinearLayout(context)
    private val googleBanner = LinearLayout(context)
    private val emptyState = Ui.text(context, "Aucune instance.\nTouchez « + » pour ajouter un compte.", 15f, Ui.MUTED)
    private var lastActiveId: String? = null
    private var activeChip: View? = null

    init {
        root.orientation = LinearLayout.VERTICAL
        root.setBackgroundColor(Ui.BG)
        root.addView(topBar.view, LinearLayout.LayoutParams(Ui.MATCH, Ui.dp(context, 56)))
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
            topBar.render("AI Hub", if (snapshot.isolationSupported) "" else "Isolation des sessions indisponible", false)
        } else {
            val status = StatusText.describe(snapshot.statuses[active.id], active.id in snapshot.openIds)
            topBar.render(active.name, Providers.byIdOrDefault(active.provider).name + " · " + status, true)
        }
        emptyState.visibility = if (snapshot.accounts.isEmpty()) View.VISIBLE else View.GONE
        val activeChanged = snapshot.activeId != lastActiveId
        renderChips(snapshot)
        renderRail(snapshot)
        if (activeChanged) onActiveChanged(snapshot)
    }

    /** Balayage sans effet (début de liste) : petit rebond qui montre que le geste a été compris. */
    fun bounce(direction: Int) {
        webContainer.animate().cancel()
        webContainer.animate()
            .translationY(-direction * Ui.dp(context, 14).toFloat())
            .setDuration(90)
            .withEndAction {
                webContainer.animate().translationY(0f).setDuration(160).setInterpolator(OvershootInterpolator()).start()
            }
            .start()
    }

    /** L'instance affichée a changé : la nouvelle page arrive du bas (instance suivante) ou du haut (précédente). */
    private fun onActiveChanged(snapshot: Snapshot) {
        val previousId = lastActiveId
        lastActiveId = snapshot.activeId
        scrollChipsToActive()
        val newId = snapshot.activeId
        if (previousId == null || newId == null) return
        val from = snapshot.accounts.indexOfFirst { it.id == previousId }
        val to = snapshot.accounts.indexOfFirst { it.id == newId }
        slideIn(if (to >= from) 1 else -1)
    }

    private fun slideIn(direction: Int) {
        webContainer.animate().cancel()
        webContainer.translationY = direction * Ui.dp(context, 72).toFloat()
        webContainer.alpha = 0f
        webContainer.animate()
            .translationY(0f)
            .alpha(1f)
            .setDuration(SWITCH_MS)
            .setInterpolator(DecelerateInterpolator())
            .start()
    }

    private fun scrollChipsToActive() {
        val chip = activeChip ?: return
        chipsScroll.post {
            val target = chip.left - (chipsScroll.width - chip.width) / 2
            chipsScroll.smoothScrollTo(if (target > 0) target else 0, 0)
        }
    }

    fun setProgress(percent: Int) {
        progress.progress = percent
        progress.visibility = if (percent in 1..99) View.VISIBLE else View.INVISIBLE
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
        progress.progressTintList = ColorStateList.valueOf(Ui.CYAN)
        progress.visibility = View.INVISIBLE
        return progress
    }

    private fun buildContent(): View {
        val frame = FrameLayout(context)
        val body = LinearLayout(context)
        body.orientation = LinearLayout.HORIZONTAL
        val web = FrameLayout(context)
        web.addView(webContainer, FrameLayout.LayoutParams(Ui.MATCH, Ui.MATCH))
        emptyState.gravity = Gravity.CENTER
        web.addView(emptyState, FrameLayout.LayoutParams(Ui.MATCH, Ui.MATCH))
        body.addView(web, LinearLayout.LayoutParams(0, Ui.MATCH, 1f))
        body.addView(buildRail(), LinearLayout.LayoutParams(Ui.dp(context, RAIL_DP), Ui.MATCH))
        frame.addView(body, FrameLayout.LayoutParams(Ui.MATCH, Ui.MATCH))
        frame.addView(overlayContainer, FrameLayout.LayoutParams(Ui.MATCH, Ui.MATCH))
        return frame
    }

    /**
     * Rail de balayage vertical, à côté de la page (et non par-dessus) : les pages de chat défilent en interne, donc un balayage
     * sur la page ferait double emploi avec leur défilement. Un point par instance, l'instance active est plus grosse.
     */
    private fun buildRail(): View {
        rail.orientation = LinearLayout.VERTICAL
        rail.gravity = Gravity.CENTER
        rail.setBackgroundColor(Ui.SURFACE)
        rail.setOnTouchListener(VerticalSwipe(context) { actions.onSwipe(it) })
        rail.setAccessibilityDelegate(object : View.AccessibilityDelegate() {
            override fun onInitializeAccessibilityNodeInfo(host: View, info: AccessibilityNodeInfo) {
                super.onInitializeAccessibilityNodeInfo(host, info)
                info.addAction(AccessibilityNodeInfo.AccessibilityAction.ACTION_SCROLL_FORWARD)
                info.addAction(AccessibilityNodeInfo.AccessibilityAction.ACTION_SCROLL_BACKWARD)
            }

            override fun performAccessibilityAction(host: View, action: Int, args: Bundle?): Boolean = when (action) {
                AccessibilityNodeInfo.ACTION_SCROLL_FORWARD -> {
                    actions.onSwipe(1)
                    true
                }
                AccessibilityNodeInfo.ACTION_SCROLL_BACKWARD -> {
                    actions.onSwipe(-1)
                    true
                }
                else -> super.performAccessibilityAction(host, action, args)
            }
        })
        return rail
    }

    private fun renderRail(snapshot: Snapshot) {
        rail.removeAllViews()
        val count = snapshot.accounts.size
        rail.visibility = if (count == 0) View.GONE else View.VISIBLE
        val activeIndex = snapshot.accounts.indexOfFirst { it.id == snapshot.activeId }
        rail.contentDescription = if (activeIndex >= 0) {
            "Instance ${activeIndex + 1} sur $count. Balayez vers le haut ou vers le bas pour changer d'instance."
        } else {
            "$count instances. Balayez vers le haut ou vers le bas pour changer d'instance."
        }
        snapshot.accounts.forEachIndexed { index, account ->
            val active = index == activeIndex
            val dot = View(context)
            val shape = Ui.circle(Ui.hueColor(account.hue))
            if (active) shape.setStroke(Ui.dp(context, 2), Ui.TEXT)
            dot.background = shape
            dot.alpha = if (active) 1f else 0.6f
            val size = Ui.dp(context, if (active) 11 else 7)
            val params = LinearLayout.LayoutParams(size, size)
            params.setMargins(0, Ui.dp(context, 3), 0, Ui.dp(context, 3))
            rail.addView(dot, params)
        }
    }

    private fun buildBottomBar(): View {
        chipsScroll.isHorizontalScrollBarEnabled = false
        chipsScroll.isFillViewport = true
        chipsScroll.setBackgroundColor(Ui.SURFACE)
        chips.orientation = LinearLayout.HORIZONTAL
        chips.gravity = Gravity.CENTER_VERTICAL
        chips.setPadding(Ui.dp(context, 8), 0, Ui.dp(context, 8), 0)
        chipsScroll.addView(chips, FrameLayout.LayoutParams(Ui.WRAP, Ui.MATCH))
        return chipsScroll
    }

    private fun renderChips(snapshot: Snapshot) {
        chips.removeAllViews()
        activeChip = null
        snapshot.accounts.forEachIndexed { index, account ->
            val chip = Ui.text(context, (index + 1).toString(), 16f, Color.WHITE, bold = true)
            chip.gravity = Gravity.CENTER
            val background = Ui.circle(Ui.hueColor(account.hue))
            if (account.id == snapshot.activeId) {
                background.setStroke(Ui.dp(context, 3), Ui.ORANGE_LIGHT)
                activeChip = chip
            }
            chip.background = background
            chip.contentDescription = account.name
            chip.setOnClickListener { actions.onSelect(account.id) }
            chip.setOnLongClickListener {
                actions.onOpenHub()
                true
            }
            Ui.pressFeedback(chip)
            chips.addView(chip, chipParams())
        }
        val add = Ui.text(context, "+", 26f, Color.WHITE)
        add.gravity = Gravity.CENTER
        add.contentDescription = "Ajouter une instance"
        add.background = Ui.circle(Ui.ORANGE)
        add.setOnClickListener { actions.onAdd() }
        Ui.pressFeedback(add)
        chips.addView(add, chipParams())
    }

    private fun chipParams(): LinearLayout.LayoutParams {
        val params = LinearLayout.LayoutParams(Ui.dp(context, 48), Ui.dp(context, 48))
        params.setMargins(Ui.dp(context, 4), 0, Ui.dp(context, 4), 0)
        return params
    }

    private companion object {
        const val SWITCH_MS = 220L
        const val RAIL_DP = 20
    }
}
