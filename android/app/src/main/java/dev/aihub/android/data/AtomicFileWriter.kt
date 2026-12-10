package dev.aihub.android.data

import java.io.File
import java.io.FileOutputStream
import java.io.IOException
import java.nio.file.AtomicMoveNotSupportedException
import java.nio.file.FileAlreadyExistsException
import java.nio.file.Files
import java.nio.file.StandardCopyOption

internal object AtomicFileWriter {
    /** Écrit dans un fichier temporaire, synchronise, puis remplace la cible. */
    fun write(target: File, bytes: ByteArray): String? {
        val tmp = File(target.path + ".tmp")
        var lastError: String? = null

        for (attempt in 1..3) {
            try {
                target.parentFile?.mkdirs()

                FileOutputStream(tmp).use { out ->
                    out.write(bytes)
                    out.flush()
                    out.fd.sync()
                }

                try {
                    Files.move(
                        tmp.toPath(),
                        target.toPath(),
                        StandardCopyOption.ATOMIC_MOVE,
                        StandardCopyOption.REPLACE_EXISTING
                    )
                } catch (e: AtomicMoveNotSupportedException) {
                    Files.move(
                        tmp.toPath(),
                        target.toPath(),
                        StandardCopyOption.REPLACE_EXISTING
                    )
                } catch (e: FileAlreadyExistsException) {
                    Files.move(
                        tmp.toPath(),
                        target.toPath(),
                        StandardCopyOption.REPLACE_EXISTING
                    )
                }

                return null
            } catch (e: IOException) {
                lastError = e.message ?: e.javaClass.simpleName
                pause()
            }
        }

        tmp.delete()
        return lastError
    }

    private fun pause() {
        try {
            Thread.sleep(40)
        } catch (e: InterruptedException) {
            Thread.currentThread().interrupt()
        }
    }
}