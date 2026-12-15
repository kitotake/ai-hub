package dev.aihub.android.ui

import android.content.Context
import android.content.res.ColorStateList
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
import android.widget.ScrollView
import android.widget.TextView
import dev.aihub.android.core.Provider
import dev.aihub.android.core.Providers
import dev.aihub.android.core.Snapshot
import kotlin.math.abs

interface ScreenActions {
    fun onSelect(id: String)
    fun onAdd()
    fun onAddProvider(providerId: String)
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
 * Écran principal : barre du haut, zone des WebView, rail et barre du bas. Les panneaux s'empilent dans `overlayContainer`.
 * On change d'instance en balayant verticalement : à deux doigts sur la page (un doigt continue de la faire défiler),
 * à un doigt sur la barre du bas, le rail de droite ou le titre de la barre du haut. La page suit le doigt pendant le geste.
 */
class MainScreen(
    private val context: Context,
    private val actions: ScreenActions
) {
    val root = LinearLayout(context)
    val webContainer = FrameLayout(context)
    val overlayContainer = FrameLayout(context)

    private val swipe = object : SwipeSurface.Listener {
        override fun onDrag(dy: Float) = dragPage(dy)

        override fun onRelease(direction: Int) {
            if (direction == 0) resetDrag() else actions.onSwipe(direction)
        }
    }
    private val topBar = TopBar(context, actions, swipe)
    private val progress = ProgressBar(context, null, android.R.attr.progressBarStyleHorizontal)
    private val chips = LinearLayout(context)
    private val chipsScroll = HorizontalScrollView(context)
    private val rail = LinearLayout(context)
    private val railSurface = SwipeSurface(context, 1, swipe)
    private val googleBanner = LinearLayout(context)
    private val home = ScrollView(context)
    private val flash = View(context)
    private var lastActiveId: String? = null
    private var activeChip: View? = null

    init {
        root.orientation = LinearLayout.VERTICAL
        root.setBackgroundColor(Ui.BG)
        root.addView(topBar.view, LinearLayout.LayoutParams(Ui.MATCH, Ui.dp(context, 56)))
        root.addView(divider(), LinearLayout.LayoutParams(Ui.MATCH, Ui.dp(context, 1)))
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
        home.visibility = if (snapshot.accounts.isEmpty()) View.VISIBLE else View.GONE
        val activeChanged = snapshot.activeId != lastActiveId
        renderChips(snapshot)
        renderRail(snapshot)
        if (activeChanged) onActiveChanged(snapshot)
    }

    fun setProgress(percent: Int) {
        progress.progress = percent
        progress.visibility = if (percent in 1..99) View.VISIBLE else View.INVISIBLE
    }

    /** Balayage sans effet (début de liste) : petit rebond qui montre que le geste a été compris. */
    fun bounce(direction: Int) {
        webContainer.animate().cancel()
        webContainer.animate()
            .translationY(-direction * Ui.dp(context, 14).toFloat())
            .alpha(1f)
            .setDuration(90)
            .withEndAction {
                webContainer.animate().translationY(0f).setDuration(160).setInterpolator(OvershootInterpolator()).start()
            }
            .start()
    }

    /** La page suit le doigt, avec amortissement : on voit que le geste est reconnu avant même de relâcher. */
    private fun dragPage(dy: Float) {
        val limit = Ui.dp(context, 96).toFloat()
        val shift = (dy * DRAG_RATIO).coerceIn(-limit, limit)
        webContainer.animate().cancel()
        webContainer.translationY = shift
        webContainer.alpha = 1f - 0.25f * (abs(shift) / limit)
    }

    /** Geste insuffisant, annulé ou sans effet : la page revient en place. */
    fun resetDrag() {
        webContainer.animate().cancel()
        webContainer.animate().translationY(0f).alpha(1f).setDuration(140).setInterpolator(DecelerateInterpolator()).start()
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
        // Trait orange brûlé très discret qui s'étire en haut de la page puis disparaît.
        flash.animate().cancel()
        flash.alpha = 1f
        flash.scaleX = 0.2f
        flash.animate().scaleX(1f).alpha(0f).setDuration(FLASH_MS).start()
    }

    private fun scrollChipsToActive() {
        val chip = activeChip ?: return
        chipsScroll.post {
            val target = chip.left - (chipsScroll.width - chip.width) / 2
            chipsScroll.smoothScrollTo(if (target > 0) target else 0, 0)
        }
    }

    private fun divider(): View {
        val line = View(context)
        line.setBackgroundColor(Ui.BORDER)
        return line
    }

    private fun buildGoogleBanner(): View {
        googleBanner.orientation = LinearLayout.VERTICAL
        googleBanner.setBackgroundColor(Ui.DANGER)
        val pad = Ui.dp(context, 12)
        googleBanner.setPadding(pad, Ui.dp(context, 10), pad, Ui.dp(context, 10))
        googleBanner.visibility = View.GONE

        val message = Ui.text(
            context,
            "Google refuse la connexion dans une appli intégrée. Revenez à l'accueil et connectez-vous par e-mail (« Mon adresse » la copie depuis le téléphone), ou passez par le navigateur.",
            13f, Ui.WHITE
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
        progress.progressTintList = ColorStateList.valueOf(Ui.ORANGE)
        progress.progressBackgroundTintList = ColorStateList.valueOf(Ui.BORDER)
        progress.visibility = View.INVISIBLE
        return progress
    }

    private fun buildContent(): View {
        val frame = FrameLayout(context)
        val body = LinearLayout(context)
        body.orientation = LinearLayout.HORIZONTAL

        // Page : un doigt la fait défiler, deux doigts qui montent ou descendent ensemble changent d'instance.
        val page = SwipeSurface(context, 2, swipe)
        page.addView(webContainer, FrameLayout.LayoutParams(Ui.MATCH, Ui.MATCH))
        buildHome()
        page.addView(home, FrameLayout.LayoutParams(Ui.MATCH, Ui.MATCH))
        body.addView(page, LinearLayout.LayoutParams(0, Ui.MATCH, 1f))
        body.addView(buildRail(), LinearLayout.LayoutParams(Ui.dp(context, RAIL_DP), Ui.MATCH))

        flash.setBackgroundColor(Ui.ORANGE)
        flash.alpha = 0f
        frame.addView(body, FrameLayout.LayoutParams(Ui.MATCH, Ui.MATCH))
        frame.addView(flash, FrameLayout.LayoutParams(Ui.MATCH, Ui.dp(context, 2), Gravity.TOP))
        frame.addView(overlayContainer, FrameLayout.LayoutParams(Ui.MATCH, Ui.MATCH))
        return frame
    }

    /** Accueil (aucune instance) : présentation d'AI Hub, ajout d'une instance et fournisseurs disponibles. */
    private fun buildHome() {
        home.setBackgroundColor(Ui.BG)
        val column = LinearLayout(context)
        column.orientation = LinearLayout.VERTICAL
        column.gravity = Gravity.CENTER_HORIZONTAL
        column.setPadding(Ui.dp(context, 20), Ui.dp(context, 32), Ui.dp(context, 20), Ui.dp(context, 24))

        column.addView(LogoView(context), LinearLayout.LayoutParams(Ui.dp(context, 72), Ui.dp(context, 72)))
        column.addView(Ui.text(context, "Bienvenue dans AI Hub", 22f, Ui.TEXT, bold = true), top(14))
        val intro = Ui.text(
            context,
            "Ajoutez vos comptes IA : chaque instance garde sa propre session et ne se mélange jamais aux autres.",
            14f, Ui.MUTED
        )
        intro.gravity = Gravity.CENTER
        column.addView(intro, top(8))
        column.addView(Ui.primaryButton(context, "+  Ajouter une instance") { actions.onAdd() }, top(20))
        column.addView(Ui.button(context, "Ouvrir le menu AI Hub") { actions.onOpenHub() }, top(8))

        val label = Ui.text(context, "FOURNISSEURS DISPONIBLES", 12f, Ui.AMBER, bold = true)
        label.letterSpacing = 0.08f
        val labelParams = top(28)
        labelParams.gravity = Gravity.START
        column.addView(label, labelParams)
        Providers.all.forEach { provider -> column.addView(providerCard(provider), top(8)) }

        home.addView(column, FrameLayout.LayoutParams(Ui.MATCH, Ui.WRAP))
    }

    private fun providerCard(provider: Provider): View {
        val card = Ui.card(context)
        card.orientation = LinearLayout.HORIZONTAL
        card.gravity = Gravity.CENTER_VERTICAL
        val texts = LinearLayout(context)
        texts.orientation = LinearLayout.VERTICAL
        texts.addView(Ui.text(context, provider.name, 16f, Ui.TEXT, bold = true))
        texts.addView(Ui.text(context, provider.domains.firstOrNull() ?: provider.homeUrl, 12f, Ui.MUTED))
        card.addView(texts, LinearLayout.LayoutParams(0, Ui.WRAP, 1f))
        card.addView(Ui.text(context, "›", 22f, Ui.AMBER))
        card.contentDescription = "Ajouter une instance " + provider.name
        card.setOnClickListener { actions.onAddProvider(provider.id) }
        Ui.pressFeedback(card)
        return card
    }

    private fun top(marginDp: Int): LinearLayout.LayoutParams {
        val params = LinearLayout.LayoutParams(Ui.MATCH, Ui.WRAP)
        params.topMargin = Ui.dp(context, marginDp)
        return params
    }

    /**
     * Rail de balayage vertical, à côté de la page : un point par instance, l'instance active en ambre et plus grosse.
     * Il expose aussi « défiler vers l'avant / l'arrière » à TalkBack pour changer d'instance sans geste.
     */
    private fun buildRail(): View {
        rail.orientation = LinearLayout.VERTICAL
        rail.gravity = Gravity.CENTER
        railSurface.setBackgroundColor(Ui.SURFACE)
        railSurface.addView(rail, FrameLayout.LayoutParams(Ui.MATCH, Ui.MATCH))
        val edge = View(context)
        edge.setBackgroundColor(Ui.BORDER)
        railSurface.addView(edge, FrameLayout.LayoutParams(Ui.dp(context, 1), Ui.MATCH, Gravity.START))
        railSurface.setAccessibilityDelegate(object : View.AccessibilityDelegate() {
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
        return railSurface
    }

    private fun renderRail(snapshot: Snapshot) {
        rail.removeAllViews()
        val count = snapshot.accounts.size
        railSurface.visibility = if (count == 0) View.GONE else View.VISIBLE
        val activeIndex = snapshot.accounts.indexOfFirst { it.id == snapshot.activeId }
        railSurface.contentDescription = if (activeIndex >= 0) {
            "Instance ${activeIndex + 1} sur $count. Balayez vers le haut ou vers le bas pour changer d'instance."
        } else {
            "$count instances. Balayez vers le haut ou vers le bas pour changer d'instance."
        }
        for (index in 0 until count) {
            val active = index == activeIndex
            val dot = View(context)
            dot.background = Ui.circle(if (active) Ui.AMBER else Ui.COPPER)
            val size = Ui.dp(context, if (active) 11 else 7)
            val params = LinearLayout.LayoutParams(size, size)
            params.setMargins(0, Ui.dp(context, 3), 0, Ui.dp(context, 3))
            rail.addView(dot, params)
        }
    }

    private fun buildBottomBar(): View {
        val bar = SwipeSurface(context, 1, swipe)
        bar.setBackgroundColor(Ui.SURFACE)
        chipsScroll.isHorizontalScrollBarEnabled = false
        chipsScroll.isFillViewport = true
        chips.orientation = LinearLayout.HORIZONTAL
        chips.gravity = Gravity.CENTER_VERTICAL
        chips.setPadding(Ui.dp(context, 8), 0, Ui.dp(context, 8), 0)
        chipsScroll.addView(chips, FrameLayout.LayoutParams(Ui.WRAP, Ui.MATCH))
        bar.addView(chipsScroll, FrameLayout.LayoutParams(Ui.MATCH, Ui.MATCH))
        bar.addView(divider(), FrameLayout.LayoutParams(Ui.MATCH, Ui.dp(context, 1), Gravity.TOP))
        return bar
    }

    private fun renderChips(snapshot: Snapshot) {
        chips.removeAllViews()
        activeChip = null
        snapshot.accounts.forEachIndexed { index, account ->
            val chip = Ui.text(context, (index + 1).toString(), 16f, Ui.WHITE, bold = true)
            chip.gravity = Gravity.CENTER
            val background = Ui.circle(Ui.hueColor(account.hue))
            if (account.id == snapshot.activeId) {
                background.setStroke(Ui.dp(context, 3), Ui.AMBER)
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
        val add = Ui.text(context, "+", 26f, Ui.WHITE)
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
        const val FLASH_MS = 450L
        const val RAIL_DP = 20
        const val DRAG_RATIO = 0.35f
    }
}
