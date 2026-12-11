package dev.aihub.android.ui

import dev.aihub.android.core.InstanceStatus
import dev.aihub.android.core.MemoryPolicy
import dev.aihub.android.core.NavPolicy
import dev.aihub.android.core.PageState

object StatusText {
    fun describe(status: InstanceStatus?, isOpen: Boolean): String {
        if (status?.state == PageState.ERROR) return "erreur : " + (status?.detail ?: "inconnue")
        if (!isOpen) return "en veille"
        if (isGoogleSignIn(status, isOpen)) return "connexion Google refusée"
        return when (status?.state) {
            null, PageState.IDLE -> "en veille"
            PageState.LOADING -> "chargement…"
            PageState.SLOW -> "lent (plus de 20 s)"
            PageState.LOADED -> status?.host ?: "chargé"
            PageState.ERROR -> "erreur"
        }
    }

    /** La page active est la connexion Google (redirection dans la page, pas une popup). */
    fun isGoogleSignIn(status: InstanceStatus?, isOpen: Boolean): Boolean {
        if (!isOpen || status == null || status.state == PageState.ERROR || status.state == PageState.IDLE) return false
        return NavPolicy.isGoogleSignInHost(status.host)
    }

    fun policyLabel(policy: MemoryPolicy): String = when (policy) {
        MemoryPolicy.KEEP_HIDDEN -> "Garder en mémoire"
        MemoryPolicy.AFTER_5_MIN -> "Décharger après 5 min"
        MemoryPolicy.AFTER_15_MIN -> "Décharger après 15 min"
        MemoryPolicy.IMMEDIATELY -> "Décharger immédiatement"
    }
}
