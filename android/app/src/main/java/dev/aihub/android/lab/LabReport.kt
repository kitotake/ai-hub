package dev.aihub.android.lab

import android.content.Context
import android.os.Build
import androidx.webkit.WebViewCompat
import androidx.webkit.WebViewFeature
import dev.aihub.android.core.TombstoneLog
import dev.aihub.android.profiles.WebKitProfileGate

/** Rapport d'environnement : tout ce qu'il faut pour savoir si ce téléphone permet l'isolation par profil. */
object LabReport {

    fun environment(context: Context, gate: WebKitProfileGate, tombstones: TombstoneLog): String {
        val lines = ArrayList<String>()
        lines.add("Appareil : ${Build.MANUFACTURER} ${Build.MODEL}")
        lines.add("Android ${Build.VERSION.RELEASE} (API ${Build.VERSION.SDK_INT})")

        val webView = WebViewCompat.getCurrentWebViewPackage(context)
        lines.add("WebView : ${webView?.packageName ?: "inconnu"} ${webView?.versionName ?: ""}".trim())

        val multiProfile = gate.isSupported()
        lines.add("MULTI_PROFILE : ${yesNo(multiProfile)}")
        lines.add("DELETE_BROWSING_DATA : ${yesNo(WebViewFeature.isFeatureSupported(WebViewFeature.DELETE_BROWSING_DATA))}")
        lines.add("WEB_MESSAGE_LISTENER : ${yesNo(WebViewFeature.isFeatureSupported(WebViewFeature.WEB_MESSAGE_LISTENER))}")
        if (multiProfile) {
            lines.add("Profils existants : ${gate.allNames().joinToString(", ")}")
        }
        lines.add("Suppressions en attente : ${tombstones.all().joinToString(", ").ifEmpty { "aucune" }}")
        return lines.joinToString("\n")
    }

    private fun yesNo(value: Boolean): String = if (value) "oui" else "NON"
}
