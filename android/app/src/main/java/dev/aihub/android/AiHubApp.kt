package dev.aihub.android

import android.app.Application
import android.content.pm.ApplicationInfo
import android.webkit.WebView

class AiHubApp : Application() {

    override fun onCreate() {
        super.onCreate()
        processStartWallMs = System.currentTimeMillis()
        val debuggable = (applicationInfo.flags and ApplicationInfo.FLAG_DEBUGGABLE) != 0
        if (debuggable) WebView.setWebContentsDebuggingEnabled(true)
    }

    companion object {
        /** Heure de démarrage du processus : permet au laboratoire de prouver qu'un redémarrage complet a bien eu lieu. */
        @Volatile
        var processStartWallMs: Long = 0L
            private set
    }
}
