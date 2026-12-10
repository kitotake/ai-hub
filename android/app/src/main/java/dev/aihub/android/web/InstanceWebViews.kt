package dev.aihub.android.web

import android.app.Activity
import android.view.View
import android.view.ViewGroup
import android.webkit.WebView
import android.widget.FrameLayout
import androidx.webkit.WebViewCompat
import dev.aihub.android.core.Account
import dev.aihub.android.core.InstanceHost
import dev.aihub.android.core.ProfileNames
import dev.aihub.android.core.Providers
import dev.aihub.android.profiles.WebKitProfileGate

/** Un WebView natif par instance, chacun lié à son profil nommé (cookies, stockage, cache et service workers séparés). */
class InstanceWebViews(
    private val activity: Activity,
    private val container: FrameLayout,
    private val gate: WebKitProfileGate,
    private val listener: PageListener
) : InstanceHost {

    private val views = LinkedHashMap<String, WebView>()

    override fun open(account: Account) {
        if (views.containsKey(account.id)) return
        if (!gate.isSupported()) {
            listener.onError(account.id, "Isolation des sessions indisponible sur ce WebView.")
            return
        }
        val profileName = ProfileNames.forAccount(account.id)
        var created: WebView? = null
        try {
            val profile = gate.profile(profileName)
            val webView = WebView(activity)
            created = webView
            // Le profil doit être fixé avant tout autre appel sur ce WebView.
            WebViewCompat.setProfile(webView, profileName)
            WebViewSetup.configure(webView)
            profile.cookieManager.setAcceptThirdPartyCookies(webView, true)
            webView.webViewClient = InstanceWebViewClient(account.id, listener)
            webView.webChromeClient = InstanceChromeClient(account.id, listener)
            webView.visibility = View.GONE
            container.addView(
                webView,
                FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT)
            )
            views[account.id] = webView
            webView.loadUrl(Providers.byIdOrDefault(account.provider).homeUrl)
        } catch (e: RuntimeException) {
            created?.destroy()
            listener.onError(account.id, "Ouverture impossible : ${e.message}")
        }
    }

    override fun show(id: String?) {
        for ((viewId, view) in views) {
            if (viewId == id) {
                view.visibility = View.VISIBLE
                view.onResume()
                view.requestFocus()
            } else {
                view.visibility = View.GONE
                view.onPause()
            }
        }
    }

    override fun reload(id: String) {
        views[id]?.reload()
    }

    override fun home(account: Account) {
        views[account.id]?.loadUrl(Providers.byIdOrDefault(account.provider).homeUrl)
    }

    override fun navigate(id: String, url: String) {
        views[id]?.loadUrl(url)
    }

    override fun close(id: String) {
        val view = views.remove(id) ?: return
        container.removeView(view)
        view.stopLoading()
        view.destroy()
    }

    fun closeAll() {
        for (id in views.keys.toList()) close(id)
    }

    fun goBackIfPossible(id: String?): Boolean {
        val view = if (id == null) null else views[id]
        if (view == null || !view.canGoBack()) return false
        view.goBack()
        return true
    }

    fun pauseAll() {
        for (view in views.values) view.onPause()
    }

    /** Force l'écriture des cookies sur disque (une app tuée par le système ne perd pas la connexion). */
    fun flushCookies() {
        for (id in views.keys) {
            try {
                gate.profile(ProfileNames.forAccount(id)).cookieManager.flush()
            } catch (e: RuntimeException) {
                // Le flush est une précaution : le WebView reste utilisable sans.
            }
        }
    }
}
