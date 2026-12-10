package dev.aihub.android.core

data class UrlParts(val scheme: String, val host: String?, val hasUserInfo: Boolean)

/**
 * Analyse d'URL volontairement minimale et tolérante (java.net.URI refuse des caractères que de vrais sites utilisent).
 * Les séparateurs d'autorité suivent les navigateurs : `/`, `?`, `#` et `\`.
 */
object UrlParser {
    private val SCHEME_PATTERN = Regex("^[A-Za-z][A-Za-z0-9+.\\-]*$")
    private val AUTHORITY_END = charArrayOf('/', '?', '#', '\\')

    fun parse(raw: String): UrlParts? {
        val url = raw.trim()
        val colon = url.indexOf(':')
        if (colon <= 0) return null
        val scheme = url.substring(0, colon)
        if (!SCHEME_PATTERN.matches(scheme)) return null

        val rest = url.substring(colon + 1)
        if (!rest.startsWith("//")) return UrlParts(scheme.lowercase(), null, false)

        val end = rest.indexOfAny(AUTHORITY_END, 2).let { if (it < 0) rest.length else it }
        val authority = rest.substring(2, end)
        val at = authority.lastIndexOf('@')
        val hostAndPort = if (at >= 0) authority.substring(at + 1) else authority
        val host = stripPort(hostAndPort).lowercase().trimEnd('.')
        return UrlParts(scheme.lowercase(), host.ifEmpty { null }, at >= 0)
    }

    private fun stripPort(hostAndPort: String): String {
        if (hostAndPort.startsWith("[")) {
            val close = hostAndPort.indexOf(']')
            return if (close > 0) hostAndPort.substring(0, close + 1) else hostAndPort
        }
        val colon = hostAndPort.lastIndexOf(':')
        return if (colon >= 0) hostAndPort.substring(0, colon) else hostAndPort
    }
}
