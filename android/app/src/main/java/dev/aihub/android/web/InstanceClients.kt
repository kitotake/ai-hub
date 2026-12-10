package dev.aihub.android.web

import android.graphics.Bitmap
import android.os.Message
import android.webkit.RenderProcessGoneDetail
import android.webkit.WebChromeClient
import android.webkit.WebResourceError
import android.webkit.WebResourceRequest
import android.webkit.WebView
import android.webkit.WebViewClient
import dev.aihub.android.core.NavPolicy

/** Navigation d'une instance : schémas autorisés en page, états de page réels (échecs inclus), plantage du rendu. */
class InstanceWebViewClient(
    private val id: String,
    private val listener: PageListener
) : WebViewClient() {

    override fun shouldOverrideUrlLoading(view: WebView?, request: WebResourceRequest?): Boolean {
        val url = request?.url?.toString() ?: return true
        return !NavPolicy.inPageSchemeAllowed(url)
    }

    override fun onPageStarted(view: WebView?, url: String?, favicon: Bitmap?) {
        listener.onStarted(id, NavPolicy.hostOf(url))
    }

    override fun onPageFinished(view: WebView?, url: String?) {
        listener.onFinished(id, NavPolicy.hostOf(url))
    }

    override fun onReceivedError(view: WebView?, request: WebResourceRequest?, error: WebResourceError?) {
        if (request?.isForMainFrame == true) {
            listener.onError(id, error?.description?.toString() ?: "Erreur réseau")
        }
    }

    override fun onRenderProcessGone(view: WebView?, detail: RenderProcessGoneDetail?): Boolean {
        listener.onRenderGone(id)
        return true
    }
}

/** Progression de chargement et fenêtres (target=_blank, window.open) : jamais ouvertes dans l'app, traitées par la politique. */
class InstanceChromeClient(
    private val id: String,
    private val listener: PageListener
) : WebChromeClient() {

    override fun onProgressChanged(view: WebView?, newProgress: Int) {
        listener.onProgress(id, newProgress)
    }

    override fun onCreateWindow(view: WebView?, isDialog: Boolean, isUserGesture: Boolean, resultMsg: Message?): Boolean {
        val owner = view ?: return false
        val message = resultMsg ?: return false
        val transport = message.obj as? WebView.WebViewTransport ?: return false
        val popup = WebView(owner.context)
        popup.webViewClient = PopupCapture(id, listener, popup)
        transport.webView = popup
        message.sendToTarget()
        return true
    }
}

/** WebView jetable : récupère l'URL demandée par la fenêtre, la confie à la politique, puis se détruit. */
private class PopupCapture(
    private val ownerId: String,
    private val listener: PageListener,
    private val popup: WebView
) : WebViewClient() {
    private var handled = false

    override fun shouldOverrideUrlLoading(view: WebView?, request: WebResourceRequest?): Boolean {
        capture(request?.url?.toString())
        return true
    }

    override fun onPageStarted(view: WebView?, url: String?, favicon: Bitmap?) {
        capture(url)
    }

    private fun capture(url: String?) {
        if (handled || url == null || url == "about:blank") return
        handled = true
        popup.stopLoading()
        listener.onPopup(ownerId, url, NavPolicy.popupPolicy(url))
        popup.post { popup.destroy() }
    }
}
