package dev.aihub.android.core

/** Politique mémoire : quelles instances cachées doivent être déchargées. */
object Janitor {
    fun dueIds(
        hiddenSinceMs: Map<String, Long>,
        openIds: Set<String>,
        activeId: String?,
        policy: MemoryPolicy,
        nowMs: Long
    ): List<String> {
        val threshold = policy.unloadAfterMs ?: return emptyList()
        val due = ArrayList<String>()
        for ((id, since) in hiddenSinceMs) {
            if (id != activeId && id in openIds && nowMs - since >= threshold) due.add(id)
        }
        return due
    }
}
