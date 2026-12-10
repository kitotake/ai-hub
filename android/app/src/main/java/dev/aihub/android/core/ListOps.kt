package dev.aihub.android.core

object ListOps {
    /** Échange l'élément `index` avec son voisin (`direction` = -1 ou 1). `null` si l'élément est déjà au bord. */
    fun <T> swapAdjacent(items: List<T>, index: Int, direction: Int): List<T>? {
        require(direction == -1 || direction == 1) { "Direction invalide." }
        require(index in items.indices) { "Instance inconnue." }
        val target = index + direction
        if (target !in items.indices) return null
        val copy = items.toMutableList()
        val moved = copy[index]
        copy[index] = copy[target]
        copy[target] = moved
        return copy
    }
}
