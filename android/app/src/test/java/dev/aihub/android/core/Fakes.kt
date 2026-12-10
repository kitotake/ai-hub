package dev.aihub.android.core

/** Faux ports partagés par les tests. `events` garde l'ordre exact des effets de bord (pour vérifier « intention avant suppression »). */
class FakeProfileGate(private val events: MutableList<String> = ArrayList()) : ProfileGate {
    var supported = true
    val existing = LinkedHashSet<String>()
    val loaded = HashSet<String>()

    override fun isSupported(): Boolean = supported

    override fun ensure(profileName: String) {
        events.add("ensure:$profileName")
        existing.add(profileName)
        loaded.add(profileName)
    }

    override fun wasLoaded(profileName: String): Boolean = profileName in loaded

    override fun allNames(): List<String> = listOf("Default") + existing

    override fun clearData(profileName: String, done: () -> Unit) {
        events.add("clear:$profileName")
        done()
    }

    /** Reproduit aw_browser_context_store.cc : un profil chargé dans le processus est refusé (kInUse). */
    override fun delete(profileName: String): DeleteOutcome {
        events.add("delete:$profileName")
        if (profileName !in existing) return DeleteOutcome.NotFound
        if (profileName in loaded) return DeleteOutcome.Refused("Cannot delete in-use profile $profileName")
        existing.remove(profileName)
        return DeleteOutcome.Deleted
    }
}

class FakeTombstones(private val events: MutableList<String> = ArrayList()) : TombstoneLog {
    val names = LinkedHashSet<String>()

    override fun all(): Set<String> = LinkedHashSet(names)

    override fun add(profileName: String) {
        events.add("tombstone+:$profileName")
        names.add(profileName)
    }

    override fun remove(profileName: String) {
        events.add("tombstone-:$profileName")
        names.remove(profileName)
    }
}

class MemoryPersistence(private val events: MutableList<String> = ArrayList()) : StatePersistence {
    val saved = ArrayList<AppState>()
    var error: String? = null

    override fun save(state: AppState): String? {
        events.add("save")
        saved.add(state)
        return error
    }
}

class FakeHost(
    private val gate: FakeProfileGate,
    private val events: MutableList<String> = ArrayList()
) : InstanceHost {
    private val opened = LinkedHashSet<String>()

    override fun open(account: Account) {
        if (!opened.add(account.id)) return
        events.add("open:${account.id}")
        gate.ensure(ProfileNames.forAccount(account.id))
    }

    override fun show(id: String?) {
        events.add("show:$id")
    }

    override fun reload(id: String) {
        events.add("reload:$id")
    }

    override fun home(account: Account) {
        events.add("home:${account.id}")
    }

    override fun navigate(id: String, url: String) {
        events.add("navigate:$id:$url")
    }

    override fun close(id: String) {
        opened.remove(id)
        events.add("close:$id")
    }
}

fun testId(n: Int): String = n.toString().padStart(32, '0')
