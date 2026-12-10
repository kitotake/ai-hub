package dev.aihub.android.core

sealed class DeleteOutcome {
    object Deleted : DeleteOutcome()
    object NotFound : DeleteOutcome()
    data class Refused(val reason: String) : DeleteOutcome()
}

interface StatePersistence {
    /** `null` si l'écriture a réussi, sinon un message d'erreur lisible. */
    fun save(state: AppState): String?
}

/** Liste persistante des profils à supprimer (intention enregistrée avant toute suppression). */
interface TombstoneLog {
    fun all(): Set<String>
    fun add(profileName: String)
    fun remove(profileName: String)
}

interface ProfileGate {
    fun isSupported(): Boolean
    fun ensure(profileName: String)
    fun wasLoaded(profileName: String): Boolean
    fun allNames(): List<String>
    fun clearData(profileName: String, done: () -> Unit)
    fun delete(profileName: String): DeleteOutcome
}

interface InstanceHost {
    fun open(account: Account)
    fun show(id: String?)
    fun reload(id: String)
    fun home(account: Account)
    fun navigate(id: String, url: String)
    fun close(id: String)
}
