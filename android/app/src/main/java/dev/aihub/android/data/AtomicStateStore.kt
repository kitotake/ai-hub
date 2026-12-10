package dev.aihub.android.data

import dev.aihub.android.core.AppState
import dev.aihub.android.core.StartupState
import dev.aihub.android.core.StateCodec
import dev.aihub.android.core.StatePersistence
import org.json.JSONException
import java.io.File
import java.io.IOException

/**
 * state.json : écriture atomique, copie `.bak` après une lecture réussie, copie `.corrupt-<horodatage>` si le fichier est illisible.
 * Un état restauré depuis `.bak` (ou démarré à vide après corruption) est marqué « dégradé » : la purge de profils est alors refusée.
 */
class AtomicStateStore(
    private val dir: File,
    private val clock: () -> Long
) : StatePersistence {
    private val file = File(dir, "state.json")
    private val backup = File(dir, "state.json.bak")
    private var readOnly = false
    private var backedUp = false

    fun load(): StartupState {
        if (!file.exists()) return StartupState(AppState(), degraded = false, notice = null)

        val text = try {
            file.readText(Charsets.UTF_8)
        } catch (e: IOException) {
            readOnly = true
            return StartupState(
                AppState(),
                degraded = true,
                notice = "Lecture de l'état impossible (${e.message}) : rien ne sera écrit tant que le problème persiste."
            )
        }

        return try {
            val decoded = StateCodec.decode(text)
            backupOnce()
            val notice = if (decoded.droppedEntries > 0) "${decoded.droppedEntries} entrée(s) invalide(s) ignorée(s)." else null
            StartupState(decoded.state, degraded = false, notice = notice)
        } catch (e: JSONException) {
            recover()
        }
    }

    @Synchronized
    override fun save(state: AppState): String? {
        if (readOnly) return "état en lecture seule (la lecture initiale a échoué)"
        return AtomicFileWriter.write(file, StateCodec.encode(state).toByteArray(Charsets.UTF_8))
    }

    private fun recover(): StartupState {
        try {
            file.copyTo(File(dir, "state.json.corrupt-${clock()}"), overwrite = true)
        } catch (e: IOException) {
            // Copie de précaution : sa disparition ne doit pas bloquer la reprise.
        }
        val fromBackup = readBackup()
        return if (fromBackup != null) {
            StartupState(
                fromBackup,
                degraded = true,
                notice = "État corrompu : la sauvegarde .bak a été restaurée (copie du fichier abîmé conservée)."
            )
        } else {
            StartupState(
                AppState(),
                degraded = true,
                notice = "État corrompu et aucune sauvegarde valide : démarrage à vide (copie du fichier abîmé conservée)."
            )
        }
    }

    private fun readBackup(): AppState? {
        if (!backup.exists()) return null
        return try {
            StateCodec.decode(backup.readText(Charsets.UTF_8)).state
        } catch (e: JSONException) {
            null
        } catch (e: IOException) {
            null
        }
    }

    private fun backupOnce() {
        if (backedUp) return
        backedUp = true
        try {
            file.copyTo(backup, overwrite = true)
        } catch (e: IOException) {
            // La sauvegarde est un confort : son échec ne doit pas bloquer le démarrage.
        }
    }
}
