package dev.aihub.android.ui

import dev.aihub.android.core.InstanceStatus
import dev.aihub.android.core.MemoryPolicy
import dev.aihub.android.core.PageState

object StatusText {
    fun describe(status: InstanceStatus?, isOpen: Boolean): String {
        if (status?.state == PageState.ERROR) return "erreur : " + (status?.detail ?: "inconnue")
        if (!isOpen) return "en veille"
        return when (status?.state) {
            null, PageState.IDLE -> "en veille"
            PageState.LOADING -> "chargement…"
            PageState.SLOW -> "lent (plus de 20 s)"
            PageState.LOADED -> status?.host ?: "chargé"
            PageState.ERROR -> "erreur"
        }
    }

    fun policyLabel(policy: MemoryPolicy): String = when (policy) {
        MemoryPolicy.KEEP_HIDDEN -> "Garder en mémoire"
        MemoryPolicy.AFTER_5_MIN -> "Décharger après 5 min"
        MemoryPolicy.AFTER_15_MIN -> "Décharger après 15 min"
        MemoryPolicy.IMMEDIATELY -> "Décharger immédiatement"
    }
}
