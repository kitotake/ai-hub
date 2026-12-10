package dev.aihub.android.core

sealed class PurgeDecision {
    data class Allowed(val profileNames: List<String>) : PurgeDecision()
    data class Refused(val reason: String) : PurgeDecision()
}

/** La purge d'orphelins est refusée en mode dégradé et pour tout identifiant qui n'est pas un orphelin actuel. */
object PurgePolicy {
    fun decide(requestedIds: List<String>, currentOrphanIds: Set<String>, degraded: Boolean): PurgeDecision {
        if (degraded) {
            return PurgeDecision.Refused("État dégradé : purge désactivée tant qu'un état intact n'est pas restauré.")
        }
        if (requestedIds.any { it !in currentOrphanIds }) {
            return PurgeDecision.Refused("Au moins un profil n'est pas (ou plus) un orphelin : relancez la recherche.")
        }
        return PurgeDecision.Allowed(requestedIds.distinct().map { ProfileNames.forAccount(it) })
    }
}
