package dev.aihub.android.core

data class SweepResult(val profileName: String, val outcome: String)

/**
 * Suppression des profils. Fait établi dans le code de Chromium : un profil chargé dans le processus ne peut pas être
 * supprimé avant la fin de ce processus. Donc : intention enregistrée d'abord, données effacées tout de suite,
 * dossier supprimé au prochain démarrage (avant tout chargement du profil) si le système refuse sur l'instant.
 */
class ProfileLifecycle(
    private val profiles: ProfileGate,
    private val tombstones: TombstoneLog
) {
    fun pendingCount(): Int = tombstones.all().size

    /** À appeler au démarrage, AVANT de créer le moindre WebView. Un profil encore référencé par un compte n'est jamais supprimé. */
    fun sweepAtStartup(referencedProfileNames: Set<String>): List<SweepResult> {
        if (!profiles.isSupported()) return emptyList()
        val results = ArrayList<SweepResult>()
        for (name in tombstones.all()) {
            if (name in referencedProfileNames) {
                tombstones.remove(name)
                results.add(SweepResult(name, "ignoré : un compte utilise encore ce profil"))
                continue
            }
            when (val outcome = profiles.delete(name)) {
                is DeleteOutcome.Deleted -> {
                    tombstones.remove(name)
                    results.add(SweepResult(name, "supprimé"))
                }
                is DeleteOutcome.NotFound -> {
                    tombstones.remove(name)
                    results.add(SweepResult(name, "déjà absent"))
                }
                is DeleteOutcome.Refused -> results.add(SweepResult(name, "refusé : ${outcome.reason}"))
            }
        }
        return results
    }

    fun markForDeletion(profileName: String) {
        tombstones.add(profileName)
    }

    /** `onFinished(null)` : profil supprimé. Sinon : message expliquant que le dossier sera supprimé au prochain démarrage. */
    fun finishDeletion(profileName: String, onFinished: (String?) -> Unit) {
        if (!profiles.wasLoaded(profileName)) {
            attemptDelete(profileName, onFinished)
            return
        }
        try {
            profiles.clearData(profileName) { attemptDelete(profileName, onFinished) }
        } catch (e: RuntimeException) {
            attemptDelete(profileName, onFinished)
        }
    }

    private fun attemptDelete(profileName: String, onFinished: (String?) -> Unit) {
        when (profiles.delete(profileName)) {
            is DeleteOutcome.Deleted, is DeleteOutcome.NotFound -> {
                tombstones.remove(profileName)
                onFinished(null)
            }
            is DeleteOutcome.Refused ->
                onFinished("Session effacée. Le dossier du profil sera supprimé au prochain démarrage complet de l'app.")
        }
    }

    /** Profils `acc_*` sans compte ni suppression en attente. Ne charge aucun profil (liste des noms seulement). */
    fun orphanIds(knownAccountIds: Set<String>): List<String> {
        if (!profiles.isSupported()) return emptyList()
        val pending = tombstones.all()
        return profiles.allNames()
            .mapNotNull { ProfileNames.accountIdOrNull(it) }
            .filter { it !in knownAccountIds && ProfileNames.forAccount(it) !in pending }
            .distinct()
            .sorted()
    }
}
