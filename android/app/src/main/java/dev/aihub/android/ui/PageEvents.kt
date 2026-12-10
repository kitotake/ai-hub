package dev.aihub.android.ui

import android.app.Activity
import dev.aihub.android.core.HubEngine
import dev.aihub.android.core.PopupAction
import dev.aihub.android.web.PageListener

/** Relie les événements des WebView au moteur (états de page) et à l'écran (progression, messages de liens bloqués). */
class PageEvents(private val activity: Activity) : PageListener {
    private var engine: HubEngine? = null
    private var screen: MainScreen? = null

    fun bind(engine: HubEngine, screen: MainScreen) {
        this.engine = engine
        this.screen = screen
    }

    override fun onStarted(id: String, host: String?) {
        engine?.onPageStarted(id, host)
    }

    override fun onFinished(id: String, host: String?) {
        engine?.onPageFinished(id, host)
    }

    override fun onError(id: String, detail: String) {
        engine?.onPageError(id, detail)
    }

    override fun onRenderGone(id: String) {
        engine?.onRenderGone(id)
    }

    override fun onProgress(id: String, percent: Int) {
        if (id == engine?.activeId()) screen?.setProgress(percent)
    }

    override fun onPopup(id: String, url: String, action: PopupAction) {
        when (action) {
            PopupAction.OPEN_EXTERNALLY -> {
                if (Browser.open(activity, url)) {
                    Ui.toast(activity, "Lien ouvert dans le navigateur (session séparée).")
                } else {
                    Ui.toast(activity, "Aucun navigateur disponible.")
                }
            }
            PopupAction.BLOCK_GOOGLE_SIGN_IN ->
                Ui.toast(activity, "Connexion Google bloquée : Google refuse les WebView intégrées. Utilisez une connexion par e-mail.")
            PopupAction.BLOCK_SCHEME ->
                Ui.toast(activity, "Lien bloqué : schéma non autorisé.")
        }
    }
}
