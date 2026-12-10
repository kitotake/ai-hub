package dev.aihub.android.data

import dev.aihub.android.core.TombstoneLog
import org.json.JSONArray
import org.json.JSONException
import java.io.File
import java.io.IOException

/** Profils dont la suppression est décidée mais pas encore effective (fichier JSON, écriture atomique). */
class TombstoneStore(private val file: File) : TombstoneLog {
    private val names = LinkedHashSet<String>()

    init {
        names.addAll(read())
    }

    @Synchronized
    override fun all(): Set<String> = LinkedHashSet(names)

    @Synchronized
    override fun add(profileName: String) {
        if (names.add(profileName)) write()
    }

    @Synchronized
    override fun remove(profileName: String) {
        if (names.remove(profileName)) write()
    }

    private fun read(): List<String> {
        if (!file.exists()) return emptyList()
        return try {
            val array = JSONArray(file.readText(Charsets.UTF_8))
            val result = ArrayList<String>()
            for (i in 0 until array.length()) {
                val value = array.optString(i, "")
                if (value.isNotEmpty()) result.add(value)
            }
            result
        } catch (e: JSONException) {
            emptyList()
        } catch (e: IOException) {
            emptyList()
        }
    }

    private fun write() {
        val array = JSONArray()
        for (name in names) array.put(name)
        AtomicFileWriter.write(file, array.toString().toByteArray(Charsets.UTF_8))
    }
}
