package dev.aihub.android.web

import dev.aihub.android.core.PopupAction

/** Événements remontés par les WebView d'instance (toujours sur le thread principal). */
interface PageListener {
    fun onStarted(id: String, host: String?)
    fun onFinished(id: String, host: String?)
    fun onError(id: String, detail: String)
    fun onRenderGone(id: String)
    fun onProgress(id: String, percent: Int)
    fun onPopup(id: String, url: String, action: PopupAction)
}
