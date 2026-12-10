package dev.aihub.android.lab

import android.app.Activity
import android.os.Handler
import android.os.Looper
import android.widget.FrameLayout
import dev.aihub.android.AiHubApp
import dev.aihub.android.core.stringOrNull
import dev.aihub.android.profiles.WebKitProfileGate
import org.json.JSONException
import org.json.JSONObject
import java.io.File
import java.io.IOException
import java.util.UUID

/** Étape 1 (isolation de deux profils) et étape 2 (persistance après redémarrage complet) du laboratoire. */
class LabController(
    private val activity: Activity,
    private val container: FrameLayout,
    private val gate: WebKitProfileGate,
    private val log: LabLog,
    private val expectFile: File
) {
    private val handler = Handler(Looper.getMainLooper())
    private val sessions = ArrayList<ProbeSession>()
    private var busy = false
    private val watchdog = Runnable {
        log.line("Délai dépassé : étape abandonnée.")
        finish()
    }

    private data class Expectation(val tokenA: String, val tokenB: String, val writtenWallMs: Long)

    fun runIsolation() {
        if (!begin("ÉTAPE 1 : isolation de deux profils (même origine, profils différents)")) return
        val tokenA = newToken("A")
        val tokenB = newToken("B")
        val a = session(PROFILE_A)
        val b = session(PROFILE_B)
        val d = session(null)
        var readA: ProbeRead? = null
        var readB: ProbeRead? = null
        var readD: ProbeRead? = null
        AsyncSteps()
            .step { next -> a.open(next) }
            .step { next -> b.open(next) }
            .step { next -> d.open(next) }
            .step { next -> a.write(tokenA, next) }
            .step { next -> b.write(tokenB, next) }
            .step { next -> a.read { readA = it; next() } }
            .step { next -> b.read { readB = it; next() } }
            .step { next -> d.read { readD = it; next() } }
            .go {
                val finalA = readA
                val finalB = readB
                if (finalA == null || finalB == null) {
                    log.line("Lecture impossible.")
                    finish()
                } else {
                    report(LabVerdict.isolation(finalA, finalB, readD, tokenA, tokenB))
                    saveExpectation(tokenA, tokenB)
                    flushCookies()
                    log.line("Attente de l'écriture disque (3 s)…")
                    handler.postDelayed({
                        log.line("PRÊT À FERMER : touche « Quitter complètement », rouvre l'app, puis lance l'ÉTAPE 2.")
                        finish()
                    }, FLUSH_DELAY_MS)
                }
            }
    }

    fun runPersistence() {
        if (!begin("ÉTAPE 2 : persistance après redémarrage complet")) return
        val expectation = loadExpectation()
        if (expectation == null) {
            log.line("Aucun jeton enregistré : lance d'abord l'ÉTAPE 1.")
            finish()
            return
        }
        if (AiHubApp.processStartWallMs > expectation.writtenWallMs) {
            log.line("Processus redémarré depuis l'étape 1 : oui.")
        } else {
            log.line("ATTENTION : le processus n'a PAS été redémarré depuis l'étape 1. Le résultat peut venir de la mémoire et non du disque : utilise « Quitter complètement » puis relance.")
        }
        val a = session(PROFILE_A)
        val b = session(PROFILE_B)
        var readA: ProbeRead? = null
        var readB: ProbeRead? = null
        AsyncSteps()
            .step { next -> a.open(next) }
            .step { next -> b.open(next) }
            .step { next -> a.read { readA = it; next() } }
            .step { next -> b.read { readB = it; next() } }
            .go {
                val finalA = readA
                val finalB = readB
                if (finalA == null || finalB == null) {
                    log.line("Lecture impossible.")
                } else {
                    report(LabVerdict.persistence(finalA, finalB, expectation.tokenA, expectation.tokenB))
                }
                finish()
            }
    }

    private fun begin(title: String): Boolean {
        if (busy) {
            log.line("Un test est déjà en cours.")
            return false
        }
        if (!gate.isSupported()) {
            log.line("MULTI_PROFILE non supporté par ce WebView : test impossible.")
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

    private fun session(profileName: String?): ProbeSession {
        val session = ProbeSession(activity, container, gate, profileName)
        sessions.add(session)
        return session
    }

    private fun report(checks: List<Check>) {
        for (check in checks) log.line((if (check.passed) "  ok     " else "  ÉCHEC  ") + check.label + "  [" + check.detail + "]")
        log.line("RÉSULTAT : " + LabVerdict.summary(checks))
    }

    private fun flushCookies() {
        for (name in listOf(PROFILE_A, PROFILE_B)) {
            try {
                gate.profile(name).cookieManager.flush()
            } catch (e: RuntimeException) {
                log.line("flush des cookies de $name impossible : ${e.message}")
            }
        }
    }

    private fun newToken(prefix: String): String = prefix + UUID.randomUUID().toString().replace("-", "").take(16)

    private fun saveExpectation(tokenA: String, tokenB: String) {
        val json = JSONObject()
        json.put("tokenA", tokenA)
        json.put("tokenB", tokenB)
        json.put("writtenWallMs", System.currentTimeMillis())
        try {
            expectFile.writeText(json.toString(), Charsets.UTF_8)
        } catch (e: IOException) {
            log.line("Impossible d'enregistrer les jetons attendus : ${e.message}")
        }
    }

    private fun loadExpectation(): Expectation? {
        if (!expectFile.exists()) return null
        return try {
            val json = JSONObject(expectFile.readText(Charsets.UTF_8))
            val tokenA = json.stringOrNull("tokenA") ?: return null
            val tokenB = json.stringOrNull("tokenB") ?: return null
            Expectation(tokenA, tokenB, json.optLong("writtenWallMs", 0L))
        } catch (e: JSONException) {
            null
        } catch (e: IOException) {
            null
        }
    }

    companion object {
        const val PROFILE_A = "lab_a"
        const val PROFILE_B = "lab_b"
        private const val FLUSH_DELAY_MS = 3_000L
        private const val WATCHDOG_MS = 30_000L
    }
}
