package dev.aihub.android.core

/** Résultat d'un balayage vertical entre instances. */
sealed class NavStep {
    data class Go(val id: String) : NavStep()

    /** Dernière instance dépassée alors que le bouclage n'est pas activé : proposer d'en créer une. */
    object EndOfList : NavStep()

    /** Rien à changer (début de liste, liste vide ou instance unique avec bouclage). */
    object Stay : NavStep()
}

/**
 * Ordre de navigation = ordre des instances dans le Hub (Claude 1 → Claude 2 → … → ChatGPT 1 → …).
 * Logique pure : elle ne touche ni aux WebView ni aux profils, donc ni aux sessions ni aux cookies.
 */
object InstanceNavigator {

    fun next(ids: List<String>, activeId: String?, wrapToFirst: Boolean): NavStep {
        if (ids.isEmpty()) return NavStep.Stay
        val index = indexOf(ids, activeId)
        if (index < 0) return NavStep.Go(ids.first())
        if (index < ids.lastIndex) return NavStep.Go(ids[index + 1])
        if (!wrapToFirst) return NavStep.EndOfList
        return if (ids.size == 1) NavStep.Stay else NavStep.Go(ids.first())
    }

    fun previous(ids: List<String>, activeId: String?): NavStep {
        if (ids.isEmpty()) return NavStep.Stay
        val index = indexOf(ids, activeId)
        if (index < 0) return NavStep.Go(ids.first())
        return if (index > 0) NavStep.Go(ids[index - 1]) else NavStep.Stay
    }

    private fun indexOf(ids: List<String>, activeId: String?): Int =
        if (activeId == null) -1 else ids.indexOf(activeId)
}
