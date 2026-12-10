package dev.aihub.android.ui

import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.net.Uri

object Browser {
    /** Ouvre un lien https dans le navigateur par défaut (session séparée de toutes les instances). */
    fun open(context: Context, url: String): Boolean {
        if (!url.startsWith("https://")) return false
        return try {
            context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url)))
            true
        } catch (e: ActivityNotFoundException) {
            false
        }
    }
}
