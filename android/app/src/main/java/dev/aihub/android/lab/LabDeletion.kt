package dev.aihub.android.lab

import android.app.Activity
import android.os.Handler
import android.os.Looper
import android.widget.FrameLayout
import dev.aihub.android.core.DeleteOutcome
import dev.aihub.android.core.TombstoneLog
import dev.aihub.android.profiles.WebKitProfileGate
import java.util.UUID

/**
 * Mesure, sur CET appareil, ce que fait réellement la suppression de profil.
 * Attendu d'après le code de Chromium : refus tant que le profil est chargé dans le processus (D1), suppression effective
 * au démarrage suivant si l'intention est enregistrée avant tout chargement (D2).
 */
class LabDeletion(
    private val activity: Activity,
    private val container: FrameLayout,
    private val gate: WebKitProfileGate,
    private val tombstones: TombstoneLog,
    private val log: LabLog
) {
    private val handler = Handler(Looper.getMainLooper())
    private val sessions = ArrayList<ProbeSession>()
    private var busy = false
    private val watchdog = Runnable {
        log.line("Délai dépassé : expérience abandonnée.")
        finish()
    }

    /** D1 : un profil utilisé dans ce processus peut-il être supprimé à chaud ? Les données peuvent-elles au moins être effacées ? */
    fun runImmediate() {
        if (!begin("EXPÉRIENCE D1 : suppression à chaud d'un profil utilisé dans ce processus")) return
        val token = "D" + UUID.randomUUID().toString().replace("-", "").take(16)
        val first = session(PROFILE_HOT)
        val second = session(PROFILE_HOT)
        var before: ProbeRead? = null
        var after: ProbeRead? = null
        AsyncSteps()
            .step { next -> first.open(next) }
            .step { next -> first.write(token, next) }
            .step { next -> first.read { before = it; next() } }
            .step { next ->
                log.line("Jeton écrit, relu : localStorage=${before?.localStorage}")
                first.close()
                handler.postDelayed({ next() }, SETTLE_MS)
            }
            .step { next ->
                logDelete(gate.delete(PROFILE_HOT))
                next()
            }
            .step { next ->
                log.line("Effacement des données du profil (deleteBrowsingData ou cookies + stockage)…")
                gate.clearData(PROFILE_HOT, next)
            }
            .step { next -> second.open(next) }
            .step { next -> second.read { after = it; next() } }
            .go {
                val finalAfter = after
                if (finalAfter == null) {
                    log.line("Relecture impossible après effacement.")
                } else {
                    val checks = LabVerdict.cleared(finalAfter, token)
                    for (check in checks) log.line((if (check.passed) "  ok     " else "  ÉCHEC  ") + check.label + "  [" + check.detail + "]")
                    log.line("RÉSULTAT D1 (effacement des données) : " + LabVerdict.summary(checks))
                }
                finish()
            }
    }

    /** D2 : prépare une suppression différée. Le résultat s'affiche au prochain démarrage complet (balayage de démarrage). */
    fun runDeferred() {
        if (!begin("EXPÉRIENCE D2 : suppression différée au prochain démarrage")) return
        val token = "E" + UUID.randomUUID().toString().replace("-", "").take(16)
        val probe = session(PROFILE_DEFERRED)
        AsyncSteps()
            .step { next -> probe.open(next) }
            .step { next -> probe.write(token, next) }
            .go {
                probe.close()
                tombstones.add(PROFILE_DEFERRED)
                log.line("Profil $PROFILE_DEFERRED créé, rempli, puis inscrit dans la liste de suppression.")
                log.line("À FAIRE : « Quitter complètement », rouvre l'app. Le journal doit afficher « Balayage de démarrage : $PROFILE_DEFERRED -> supprimé ».")
                finish()
            }
    }

    private fun begin(title: String): Boolean {
        if (busy) {
            log.line("Une expérience est déjà en cours.")
            return false
        }
        if (!gate.isSupported()) {
            log.line("MULTI_PROFILE non supporté : expérience impossible.")
            return false
        }
        busy = true
        log.line(title)
        handler.postDelayed(watchdog, WATCHDOG_MS)
        return true
    }

    private fun finish() {
        handler.removeCallbacks(watchdog)
        for (session in sessions) session.close()
        sessions.clear()
        busy = false
    }

    private fun session(profileName: String): ProbeSession {
        val session = ProbeSession(activity, container, gate, profileName)
        sessions.add(session)
        return session
    }

    private fun logDelete(outcome: DeleteOutcome) {
        when (outcome) {
            is DeleteOutcome.Deleted ->
                log.line("deleteProfile : SUPPRIMÉ à chaud (comportement plus permissif que prévu sur cet appareil).")
            is DeleteOutcome.NotFound ->
                log.line("deleteProfile : profil introuvable (inattendu ici).")
            is DeleteOutcome.Refused ->
                log.line("deleteProfile : REFUSÉ (${outcome.reason}). Attendu : un profil chargé ne se supprime qu'après la fin du processus.")
        }
    }

    private companion object {
        const val PROFILE_HOT = "lab_del"
        const val PROFILE_DEFERRED = "lab_del2"
        const val SETTLE_MS = 800L
        const val WATCHDOG_MS = 30_000L
    }
}
