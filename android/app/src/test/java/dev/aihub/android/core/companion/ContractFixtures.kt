package dev.aihub.android.core.companion

import java.io.File
import org.json.JSONArray
import org.json.JSONObject

/**
 * Accès aux fichiers de `contract/companion/`, communs à Rust, Kotlin et TypeScript.
 * Le dossier est cherché en remontant depuis le dossier courant : les tests Gradle s'exécutent dans
 * `android/app`, un IDE peut les lancer ailleurs.
 */
object ContractFixtures {
    private val directory: File by lazy {
        var current: File? = File("").absoluteFile
        while (current != null) {
            val candidate = File(current, "contract/companion")
            if (File(candidate, "vocabulary.json").isFile) return@lazy candidate
            current = current.parentFile
        }
        error("contract/companion introuvable depuis ${File("").absolutePath}")
    }

    fun json(name: String): JSONObject = JSONObject(File(directory, name).readText(Charsets.UTF_8))
}

fun JSONArray.objects(): List<JSONObject> = (0 until length()).map { getJSONObject(it) }

fun JSONArray.strings(): List<String> = (0 until length()).map { getString(it) }
