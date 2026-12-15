package dev.aihub.android.web

import android.annotation.SuppressLint
import android.webkit.WebView
import dev.aihub.android.core.ThemePalette

object WebViewSetup {
    /**
     * Réglages communs. Aucun changement d'agent utilisateur (principe d'AI Hub : pas d'usurpation),
     * accès fichiers désactivés, popups gérées par onCreateWindow.
     */
    @SuppressLint("SetJavaScriptEnabled")
    fun configure(webView: WebView) {
        val settings = webView.settings
        settings.javaScriptEnabled = true
        settings.domStorageEnabled = true
        settings.allowFileAccess = false
        settings.allowContentAccess = false
        settings.setSupportMultipleWindows(true)
        webView.setBackgroundColor(ThemePalette.BG)
    }
}
