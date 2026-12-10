package dev.aihub.android.core

/**
 * Cœur d'AI Hub côté Android. Mêmes commandes que le contrat Tauri d'origine
 * (create / rename / setColor / move / select / reload / home / remove / navigate, mémoire, orphelins),
 * pilotées depuis le thread principal. L'UI native d'aujourd'hui, puis le pont React, appellent ces méthodes.
 */
class HubEngine(
    initial: StartupState,
    private val persistence: StatePersistence,
    private val profiles: ProfileGate,
    private val host: InstanceHost,
    private val lifecycle: ProfileLifecycle,
    private val clock: () -> Long,
    private val newId: () -> String
) {
    private var state: AppState = initial.state
    private val degraded: Boolean = initial.degraded
    private var notice: String? = initial.notice
    private var revision: Long = 0L

    private val statuses = LinkedHashMap<String, InstanceStatus>()
    private val loadingSince = HashMap<String, Long>()
    private val hiddenSince = HashMap<String, Long>()
    private val openIds = LinkedHashSet<String>()
    private val listeners = ArrayList<(Snapshot) -> Unit>()

    // ---- observation ----

    fun addListener(listener: (Snapshot) -> Unit) {
        listeners.add(listener)
    }

    fun snapshot(): Snapshot = Snapshot(
        revision = revision,
        degraded = degraded,
        notice = notice,
        accounts = state.accounts,
        activeId = state.activeId,
        memoryPolicy = state.memoryPolicy,
        statuses = LinkedHashMap(statuses),
        openIds = LinkedHashSet(openIds),
        pendingDeletions = lifecycle.pendingCount(),
        isolationSupported = profiles.isSupported()
    )

    fun activeId(): String? = state.activeId

    fun dismissNotice() {
        notice = null
        publish()
    }

    private fun publish() {
        revision += 1
        val current = snapshot()
        for (listener in listeners) listener(current)
    }

    // ---- commandes ----

    fun create(rawName: String, providerId: String) {
        if (!profiles.isSupported()) throw CommandException(ISOLATION_UNAVAILABLE)
        if (state.accounts.size >= MAX_ACCOUNTS) throw CommandException("Limite de $MAX_ACCOUNTS instances atteinte.")
        val provider = Providers.byId(providerId) ?: throw CommandException("Fournisseur inconnu.")
        val name = cleanName(rawName)
        val id = newId()
        try {
            profiles.ensure(ProfileNames.forAccount(id))
        } catch (e: RuntimeException) {
            throw CommandException("Création du profil impossible : ${e.message}")
        }
        val account = Account(id, name, provider.id, Palette.nextHue(state.accounts.map { it.hue }))
        state = state.copy(accounts = state.accounts + account)
        activate(account)
    }

    fun rename(id: String, rawName: String) {
        val name = cleanName(rawName)
        replaceAccount(account(id).copy(name = name))
    }

    fun setColor(id: String, hue: Int) {
        replaceAccount(account(id).copy(hue = Palette.normalizeHue(hue)))
    }

    fun move(id: String, direction: Int) {
        account(id)
        val index = state.accounts.indexOfFirst { it.id == id }
        val moved = try {
            ListOps.swapAdjacent(state.accounts, index, direction)
        } catch (e: IllegalArgumentException) {
            throw CommandException(e.message ?: "Déplacement impossible.")
        }
        if (moved == null) return
        state = state.copy(accounts = moved)
        persist()
        publish()
    }

    fun select(id: String) {
        activate(account(id))
    }

    fun reload(id: String) {
        val account = account(id)
        if (id in openIds) host.reload(id) else openInstance(account)
        markLoading(id)
    }

    fun home(id: String) {
        val account = account(id)
        if (id in openIds) host.home(account) else openInstance(account)
        markLoading(id)
    }

    /** Lien collé par l'utilisateur : accepté seulement s'il est en https sur un domaine du fournisseur de l'instance. */
    fun navigate(id: String, rawUrl: String) {
        val account = account(id)
        val check = Providers.checkNavigable(Providers.byIdOrDefault(account.provider), rawUrl)
        val target = when (check) {
            is NavCheck.Ok -> check.url
            is NavCheck.Refused -> throw CommandException(check.reason)
        }
        if (id !in openIds) openInstance(account)
        host.navigate(id, target)
        markLoading(id)
    }

    fun remove(id: String) {
        val removed = account(id)
        val profileName = ProfileNames.forAccount(removed.id)
        lifecycle.markForDeletion(profileName)

        val remaining = state.accounts.filter { it.id != id }
        val wasActive = state.activeId == id
        val nextActive = if (wasActive) remaining.firstOrNull() else null
        state = state.copy(accounts = remaining, activeId = if (wasActive) nextActive?.id else state.activeId)
        persist()

        host.close(id)
        openIds.remove(id)
        statuses.remove(id)
        loadingSince.remove(id)
        hiddenSince.remove(id)

        if (wasActive) {
            if (nextActive != null) {
                hiddenSince.remove(nextActive.id)
                openInstance(nextActive)
                host.show(nextActive.id)
            } else {
                host.show(null)
            }
        }
        publish()

        lifecycle.finishDeletion(profileName) { message ->
            if (message != null) notice = message
            publish()
        }
    }

    fun setMemoryPolicy(policy: MemoryPolicy) {
        state = state.copy(memoryPolicy = policy)
        persist()
        applyMemoryPolicy()
        publish()
    }

    fun scanOrphans(): List<String> = lifecycle.orphanIds(knownIds())

    fun purgeOrphans(ids: List<String>) {
        when (val decision = PurgePolicy.decide(ids, scanOrphans().toSet(), degraded)) {
            is PurgeDecision.Refused -> throw CommandException(decision.reason)
            is PurgeDecision.Allowed -> {
                for (profileName in decision.profileNames) {
                    lifecycle.markForDeletion(profileName)
                    lifecycle.finishDeletion(profileName) { message ->
                        if (message != null) notice = message
                        publish()
                    }
                }
            }
        }
        publish()
    }

    // ---- cycle de vie ----

    /** Idempotent : rouvre l'instance active si besoin et l'affiche (démarrage, retour au premier plan). */
    fun restoreActive() {
        val account = state.accounts.firstOrNull { it.id == state.activeId }
        if (account == null || !profiles.isSupported()) {
            host.show(null)
            publish()
            return
        }
        openInstance(account)
        host.show(account.id)
        publish()
    }

    fun tick() {
        var changed = applyMemoryPolicy()
        val now = clock()
        for ((id, since) in loadingSince.toMap()) {
            val status = statuses[id]
            if (status != null && status.state == PageState.LOADING && now - since >= SLOW_AFTER_MS) {
                statuses[id] = status.copy(state = PageState.SLOW)
                changed = true
            }
        }
        if (changed) publish()
    }

    // ---- événements de page (depuis la couche web) ----

    fun onPageStarted(id: String, pageHost: String?) {
        if (id !in openIds) return
        loadingSince[id] = clock()
        statuses[id] = InstanceStatus(PageState.LOADING, pageHost)
        publish()
    }

    fun onPageFinished(id: String, pageHost: String?) {
        if (id !in openIds) return
        loadingSince.remove(id)
        if (statuses[id]?.state != PageState.ERROR) statuses[id] = InstanceStatus(PageState.LOADED, pageHost)
        publish()
    }

    fun onPageError(id: String, detail: String) {
        if (id !in openIds) return
        loadingSince.remove(id)
        statuses[id] = InstanceStatus(PageState.ERROR, statuses[id]?.host, detail)
        publish()
    }

    fun onRenderGone(id: String) {
        if (id !in openIds) return
        host.close(id)
        openIds.remove(id)
        loadingSince.remove(id)
        statuses[id] = InstanceStatus(
            PageState.ERROR, null,
            "Le processus de rendu s'est arrêté (mémoire ?). Touchez Recharger."
        )
        publish()
    }

    // ---- interne ----

    private fun account(id: String): Account =
        state.accounts.firstOrNull { it.id == id } ?: throw CommandException("Instance inconnue.")

    private fun knownIds(): Set<String> = state.accounts.map { it.id }.toSet()

    private fun cleanName(raw: String): String =
        try {
            Names.normalize(raw)
        } catch (e: IllegalArgumentException) {
            throw CommandException(e.message ?: "Nom invalide.")
        }

    private fun replaceAccount(updated: Account) {
        state = state.copy(accounts = state.accounts.map { if (it.id == updated.id) updated else it })
        persist()
        publish()
    }

    private fun activate(account: Account) {
        val previous = state.activeId
        if (previous != null && previous != account.id) hiddenSince[previous] = clock()
        hiddenSince.remove(account.id)
        state = state.copy(activeId = account.id)
        openInstance(account)
        host.show(account.id)
        persist()
        applyMemoryPolicy()
        publish()
    }

    private fun openInstance(account: Account) {
        if (openIds.add(account.id)) {
            statuses[account.id] = InstanceStatus(PageState.LOADING)
            loadingSince[account.id] = clock()
        }
        host.open(account)
    }

    private fun markLoading(id: String) {
        statuses[id] = InstanceStatus(PageState.LOADING, statuses[id]?.host)
        loadingSince[id] = clock()
        publish()
    }

    private fun applyMemoryPolicy(): Boolean {
        val due = Janitor.dueIds(hiddenSince, openIds, state.activeId, state.memoryPolicy, clock())
        for (id in due) {
            host.close(id)
            openIds.remove(id)
            loadingSince.remove(id)
            hiddenSince.remove(id)
            statuses[id] = InstanceStatus(PageState.IDLE)
        }
        return due.isNotEmpty()
    }

    private fun persist() {
        val error = persistence.save(state)
        if (error != null) notice = "Écriture de l'état impossible : $error"
    }

    private companion object {
        const val SLOW_AFTER_MS = 20_000L
        const val ISOLATION_UNAVAILABLE =
            "Isolation des sessions indisponible : mettez à jour « Android System WebView » (fonction MULTI_PROFILE absente)."
    }
}
