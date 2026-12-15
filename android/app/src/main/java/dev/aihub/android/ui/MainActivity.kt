package dev.aihub.android.ui

import android.app.Activity
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.os.Process
import android.widget.FrameLayout
import dev.aihub.android.core.Account
import dev.aihub.android.core.HubEngine
import dev.aihub.android.core.HubPreferences
import dev.aihub.android.core.InstanceNavigator
import dev.aihub.android.core.MAX_ACCOUNTS
import dev.aihub.android.core.MemoryPolicy
import dev.aihub.android.core.NavStep
import dev.aihub.android.core.ProfileLifecycle
import dev.aihub.android.core.ProfileNames
import dev.aihub.android.core.Providers
import dev.aihub.android.core.StartupState
import dev.aihub.android.data.AtomicStateStore
import dev.aihub.android.data.SharedPrefsStore
import dev.aihub.android.data.TombstoneStore
import dev.aihub.android.lab.LabLog
import dev.aihub.android.lab.LabReport
import dev.aihub.android.profiles.WebKitProfileGate
import dev.aihub.android.web.InstanceWebViews
import java.io.File

/** Assemble l'application : état, profils, moteur, WebView d'instances et écrans. Aucune règle métier ici. */
class MainActivity : Activity(), ScreenActions, HubActions {

    private val handler = Handler(Looper.getMainLooper())
    private lateinit var gate: WebKitProfileGate
    private lateinit var tombstones: TombstoneStore
    private lateinit var labLog: LabLog
    private lateinit var screen: MainScreen
    private lateinit var host: InstanceWebViews
    private lateinit var engine: HubEngine
    private lateinit var hub: HubOverlay
    private lateinit var lab: LabOverlay
    private lateinit var dialogs: HubDialogs
    private lateinit var prefs: HubPreferences
    private lateinit var endDialog: EndOfListDialog
    private val accountPicker = AccountPicker(this)

    private val ticker = object : Runnable {
        override fun run() {
            engine.tick()
            handler.postDelayed(this, TICK_MS)
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)

        prefs = HubPreferences(SharedPrefsStore(this))
        gate = WebKitProfileGate()
        val store = AtomicStateStore(filesDir) { System.currentTimeMillis() }
        tombstones = TombstoneStore(File(filesDir, "pending-delete.json"))
        labLog = LabLog(File(filesDir, "lab-log.txt"))
        val startup = store.load()
        val lifecycle = ProfileLifecycle(gate, tombstones)
        // Avant tout WebView : un profil encore non chargé dans ce processus est le seul que le système accepte de supprimer.
        sweepAtStartup(lifecycle, startup)

        val events = PageEvents(this) { accountPicker.explainGoogleBlocked { onOpenExternalActive() } }
        screen = MainScreen(this, this)
        host = InstanceWebViews(this, screen.webContainer, gate, events)
        engine = HubEngine(
            startup, store, gate, host, lifecycle,
            { System.currentTimeMillis() },
            { ProfileNames.newAccountId() }
        )
        events.bind(engine, screen)
        dialogs = HubDialogs(this, engine)
        endDialog = EndOfListDialog(this, prefs) { dialogs.addInstance() }
        hub = HubOverlay(this, this, prefs)
        lab = LabOverlay(this, gate, tombstones, labLog, filesDir) { quitCompletely() }
        screen.overlayContainer.addView(hub.view, FrameLayout.LayoutParams(Ui.MATCH, Ui.MATCH))
        screen.overlayContainer.addView(lab.view, FrameLayout.LayoutParams(Ui.MATCH, Ui.MATCH))
        engine.addListener { snapshot ->
            screen.render(snapshot)
            hub.render(snapshot)
        }
        setContentView(screen.root)
        handler.postDelayed(ticker, TICK_MS)
    }

    override fun onResume() {
        super.onResume()
        engine.restoreActive()
        showSwipeHintOnce()
    }

    /** Montre une seule fois où balayer pour changer d'instance (dès qu'il y en a au moins deux). */
    private fun showSwipeHintOnce() {
        if (prefs.swipeHintShown || engine.snapshot().accounts.size < 2) return
        prefs.swipeHintShown = true
        Ui.toast(
            this,
            "Astuce : pour changer d'instance, balayez vers le haut ou le bas sur la barre du bas ou le rail de droite, " +
                "ou à deux doigts sur la page."
        )
    }

    override fun onPause() {
        host.flushCookies()
        host.pauseAll()
        super.onPause()
    }

    override fun onDestroy() {
        handler.removeCallbacks(ticker)
        host.closeAll()
        super.onDestroy()
    }

    @Suppress("OVERRIDE_DEPRECATION")
    override fun onBackPressed() {
        when {
            lab.isShown() -> lab.hide()
            hub.isShown() -> hub.hide()
            host.goBackIfPossible(engine.activeId()) -> Unit
            else -> moveTaskToBack(true)
        }
    }

    // ---- ScreenActions ----

    override fun onSelect(id: String) {
        Ui.guard(this) { engine.select(id) }
    }

    override fun onAdd() {
        dialogs.addInstance()
    }

    override fun onAddProvider(providerId: String) {
        val provider = Providers.all.firstOrNull { it.id == providerId } ?: return
        dialogs.addInstanceFor(provider)
    }

    override fun onOpenHub() {
        // Le réglage « fin de liste » peut avoir changé depuis sa fenêtre dédiée sans événement du moteur : on relit l'état avant d'afficher.
        hub.render(engine.snapshot())
        hub.show()
    }

    override fun onReloadActive() {
        val account = activeAccount() ?: return
        Ui.guard(this) { engine.reload(account.id) }
    }

    override fun onHomeActive() {
        val account = activeAccount() ?: return
        Ui.guard(this) { engine.home(account.id) }
    }

    override fun onOpenExternalActive() {
        val account = activeAccount() ?: return
        if (!Browser.open(this, Providers.byIdOrDefault(account.provider).homeUrl)) {
            Ui.toast(this, "Aucun navigateur disponible.")
        }
    }

    override fun onPickEmail() {
        accountPicker.launch()
    }

    override fun onManageActive() {
        val snapshot = engine.snapshot()
        val index = snapshot.accounts.indexOfFirst { it.id == snapshot.activeId }
        if (index < 0) return
        dialogs.instanceMenu(snapshot.accounts[index], index, snapshot.accounts.size)
    }

    override fun onPasteLinkActive() {
        val account = activeAccount() ?: return
        dialogs.pasteLink(account)
    }

    /**
     * Balayage vertical : l'ordre est celui des instances du Hub. Seule l'instance affichée change : aucun profil, cookie ni
     * WebView n'est créé ou détruit ici (une instance jamais ouverte est ouverte par le moteur, comme avec une puce du bas).
     */
    override fun onSwipe(direction: Int) {
        if (hub.isShown() || lab.isShown()) {
            screen.resetDrag()
            return
        }
        val snapshot = engine.snapshot()
        val ids = snapshot.accounts.map { it.id }
        val step = if (direction > 0) {
            // Limite d'instances atteinte : « en créer une » échouerait, donc on boucle au lieu de proposer la fenêtre.
            InstanceNavigator.next(ids, snapshot.activeId, prefs.hideEndOfListDialog || ids.size >= MAX_ACCOUNTS)
        } else {
            InstanceNavigator.previous(ids, snapshot.activeId)
        }
        when (step) {
            is NavStep.Go -> Ui.guard(this) { engine.select(step.id) }
            NavStep.EndOfList -> {
                screen.resetDrag()
                endDialog.show()
            }
            NavStep.Stay -> screen.bounce(direction)
        }
    }

    // Activity de base (pas d'AndroidX) : onActivityResult suffit pour un seul sélecteur.
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        if (!accountPicker.handleResult(requestCode, resultCode, data)) {
            super.onActivityResult(requestCode, resultCode, data)
        }
    }

    // ---- HubActions ----

    override fun onCloseHub() {
        hub.hide()
    }

    override fun onAddInstance() {
        dialogs.addInstance()
    }

    override fun onSelectInstance(id: String) {
        hub.hide()
        onSelect(id)
    }

    override fun onInstanceMenu(account: Account, index: Int, count: Int) {
        dialogs.instanceMenu(account, index, count)
    }

    override fun onMemoryPolicy(current: MemoryPolicy) {
        dialogs.memoryPolicy(current)
    }

    override fun onOrphans() {
        dialogs.orphans()
    }

    override fun onOpenLab() {
        hub.hide()
        lab.show()
    }

    override fun onCopyDiagnostics() {
        val clipboard = getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
        clipboard.setPrimaryClip(ClipData.newPlainText("AI Hub - diagnostic", diagnostics()))
        Ui.toast(this, "Diagnostic copié.")
    }

    override fun onQuitCompletely() {
        quitCompletely()
    }

    override fun onDismissNotice() {
        engine.dismissNotice()
    }

    // ---- interne ----

    private fun activeAccount(): Account? {
        val snapshot = engine.snapshot()
        return snapshot.accounts.firstOrNull { it.id == snapshot.activeId }
    }

    private fun sweepAtStartup(lifecycle: ProfileLifecycle, startup: StartupState) {
        val referenced = startup.state.accounts.map { ProfileNames.forAccount(it.id) }.toSet()
        val results = try {
            lifecycle.sweepAtStartup(referenced)
        } catch (e: RuntimeException) {
            labLog.line("Balayage de démarrage impossible : ${e.message}")
            emptyList()
        }
        for (result in results) labLog.line("Balayage de démarrage : ${result.profileName} -> ${result.outcome}")
    }

    /** Termine le processus : seul moyen de décharger les profils, donc de laisser le système supprimer leurs dossiers. */
    private fun quitCompletely() {
        host.flushCookies()
        finishAndRemoveTask()
        handler.postDelayed({ Process.killProcess(Process.myPid()) }, QUIT_DELAY_MS)
    }

    /** Diagnostic partageable : aucun nom d'instance, aucune URL complète (hôtes seulement). */
    private fun diagnostics(): String {
        val snapshot = engine.snapshot()
        val lines = ArrayList<String>()
        lines.add("AI Hub Android " + versionName())
        lines.add(LabReport.environment(this, gate, tombstones))
        lines.add(
            "Instances : ${snapshot.accounts.size}/$MAX_ACCOUNTS, ouvertes : ${snapshot.openIds.size}, " +
                "mémoire : ${snapshot.memoryPolicy}, dégradé : ${snapshot.degraded}, révision : ${snapshot.revision}"
        )
        for (account in snapshot.accounts) {
            val status = StatusText.describe(snapshot.statuses[account.id], account.id in snapshot.openIds)
            lines.add("  - ${account.provider} : $status")
        }
        lines.add("--- dernières lignes du journal du laboratoire ---")
        lines.addAll(labLog.readAll().lines().takeLast(LOG_TAIL))
        return lines.joinToString("\n")
    }

    @Suppress("DEPRECATION")
    private fun versionName(): String =
        try {
            packageManager.getPackageInfo(packageName, 0).versionName ?: "?"
        } catch (e: PackageManager.NameNotFoundException) {
            "?"
        }

    private companion object {
        const val TICK_MS = 15_000L
        const val QUIT_DELAY_MS = 400L
        const val LOG_TAIL = 40
    }
}
