package dev.aihub.android.lab

import android.app.Activity
import android.content.Context
import android.os.Handler
import android.os.Looper
import android.webkit.JavascriptInterface
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebView
import android.webkit.WebViewClient
import android.widget.FrameLayout
import androidx.webkit.WebViewAssetLoader
import androidx.webkit.WebViewCompat
import dev.aihub.android.core.stringOrNull
import dev.aihub.android.profiles.WebKitProfileGate
import dev.aihub.android.web.WebViewSetup
import org.json.JSONException
import org.json.JSONObject

/**
 * Un WebView de test lié à un profil (`null` = profil Default), qui charge la page sonde packagée dans l'app
 * (https://appassets.androidplatform.net/assets/lab/probe.html) : même origine dans tous les profils,
 * donc toute différence de contenu ne peut venir que de l'isolation des profils.
 */
class ProbeSession(
    private val activity: Activity,
    private val container: FrameLayout,
    private val gate: WebKitProfileGate,
    val profileName: String?
) {
    private val handler = Handler(Looper.getMainLooper())
    private val pending = HashMap<String, (JSONObject) -> Unit>()
    private var onReady: (() -> Unit)? = null
    private var counter = 0
    private var webView: WebView? = null

    fun open(ready: () -> Unit) {
        onReady = ready
        val view = WebView(activity)
        webView = view
        if (profileName != null) {
            gate.ensure(profileName)
            WebViewCompat.setProfile(view, profileName)
        }
        WebViewSetup.configure(view)
        view.addJavascriptInterface(Bridge(), BRIDGE_NAME)
        view.webViewClient = AssetOnlyClient(activity)
        container.addView(view, FrameLayout.LayoutParams(1, 1))
        view.loadUrl(PROBE_URL)
    }

    fun write(token: String, done: () -> Unit) {
        send("write", token) { done() }
    }

    fun read(done: (ProbeRead) -> Unit) {
        send("read", "") { message -> done(parse(message)) }
    }

    fun close() {
        val view = webView ?: return
        webView = null
        container.removeView(view)
        view.stopLoading()
        view.destroy()
    }

    private fun send(command: String, token: String, callback: (JSONObject) -> Unit) {
        val view = webView ?: return
        require(token.all { it.isLetterOrDigit() }) { "jeton non alphanumérique" }
        counter += 1
        val requestId = "r$counter"
        pending[requestId] = callback
        view.evaluateJavascript("window.aihubProbe.run('$command','$token','$requestId')", null)
    }

    private fun onMessage(json: String) {
        val message = try {
            JSONObject(json)
        } catch (e: JSONException) {
            return
        }
        if (message.optBoolean("ready", false)) {
            val callback = onReady
            onReady = null
            callback?.invoke()
            return
        }
        val requestId = message.stringOrNull("requestId") ?: return
        val callback = pending.remove(requestId) ?: return
        callback(message)
    }

    private fun parse(message: JSONObject): ProbeRead {
        val result = message.optJSONObject("result")
        if (result == null) return ProbeRead.failed(message.stringOrNull("error") ?: "réponse vide")
        return ProbeRead(
            origin = result.stringOrNull("origin"),
            cookie = result.stringOrNull("cookie"),
            localStorage = result.stringOrNull("localStorage"),
            indexedDb = result.stringOrNull("indexedDb"),
            cacheStorage = result.stringOrNull("cacheStorage")
        )
    }

    /** Public : le pont JavaScript appelle ses méthodes par réflexion. Les appels arrivent sur un thread du pont. */
    inner class Bridge {
        @JavascriptInterface
        fun postResult(json: String) {
            handler.post { onMessage(json) }
        }
    }

    private companion object {
        const val BRIDGE_NAME = "AiHubLab"
        val PROBE_URL = "https://${WebViewAssetLoader.DEFAULT_DOMAIN}/assets/lab/probe.html"
    }
}

/** Ne sert que les ressources packagées ; toute autre navigation est bloquée (ce WebView n'ouvre jamais de page distante). */
private class AssetOnlyClient(context: Context) : WebViewClient() {
    private val loader = WebViewAssetLoader.Builder()
        .addPathHandler("/assets/", WebViewAssetLoader.AssetsPathHandler(context))
        .build()

    override fun shouldInterceptRequest(view: WebView?, request: WebResourceRequest?): WebResourceResponse? {
        val url = request?.url ?: return null
        return loader.shouldInterceptRequest(url)
    }

    override fun shouldOverrideUrlLoading(view: WebView?, request: WebResourceRequest?): Boolean =
        request?.url?.host != WebViewAssetLoader.DEFAULT_DOMAIN
}
