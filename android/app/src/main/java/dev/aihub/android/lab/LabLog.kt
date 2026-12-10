package dev.aihub.android.lab

import java.io.File
import java.io.IOException
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/** Journal persistant du laboratoire (survit au redémarrage : c'est ce qui permet de lire le balayage de démarrage). */
class LabLog(private val file: File) {
    var onLine: ((String) -> Unit)? = null

    fun line(text: String) {
        val stamped = SimpleDateFormat("HH:mm:ss", Locale.ROOT).format(Date()) + "  " + text
        try {
            file.appendText(stamped + "\n", Charsets.UTF_8)
        } catch (e: IOException) {
            // Le journal est un confort : son échec ne doit jamais casser un test.
        }
        onLine?.invoke(stamped)
    }

    fun readAll(): String =
        try {
            if (file.exists()) file.readText(Charsets.UTF_8) else ""
        } catch (e: IOException) {
            ""
        }

    fun clear() {
        file.delete()
    }
}
