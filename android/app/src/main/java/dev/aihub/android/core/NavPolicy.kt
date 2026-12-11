package dev.aihub.android.core

enum class PopupAction { OPEN_EXTERNALLY, BLOCK_GOOGLE_SIGN_IN, BLOCK_SCHEME }

/** Règles de navigation des pages fournisseurs (reprend celles du README d'origine : schémas https/http/about/blob en page). */
object NavPolicy {
    private val IN_PAGE_SCHEMES = setOf("https", "http", "about", "blob")
    private const val GOOGLE_SIGN_IN_HOST = "accounts.google.com"

    fun inPageSchemeAllowed(url: String): Boolean {
        val parts = UrlParser.parse(url) ?: return false
        return parts.scheme in IN_PAGE_SCHEMES
    }

    /** Seul l'hôte sort de la couche web (jamais le chemin ni la requête, qui peuvent contenir des jetons). */
    fun hostOf(url: String?): String? {
        if (url == null) return null
        return UrlParser.parse(url)?.host
    }

    /** Vrai si la page affichée est la connexion Google, que Google refuse dans un WebView intégré (`disallowed_useragent`). */
    fun isGoogleSignInHost(host: String?): Boolean {
        if (host == null) return false
        return Providers.hostMatches(host.lowercase(), GOOGLE_SIGN_IN_HOST)
    }

    fun popupPolicy(url: String): PopupAction {
        val parts = UrlParser.parse(url) ?: return PopupAction.BLOCK_SCHEME
        if (parts.scheme != "https") return PopupAction.BLOCK_SCHEME
        val host = parts.host ?: return PopupAction.BLOCK_SCHEME
        if (Providers.hostMatches(host, GOOGLE_SIGN_IN_HOST)) return PopupAction.BLOCK_GOOGLE_SIGN_IN
        return PopupAction.OPEN_EXTERNALLY
    }
}
