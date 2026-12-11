package dev.aihub.android.core

/** Valide le nom d'un compte du téléphone avant de le proposer comme adresse e-mail (le nom n'est pas toujours une adresse). */
object EmailChoice {
    fun fromAccountName(name: String?): String? {
        val email = name?.trim() ?: return null
        if (email.isEmpty() || email.length > 254) return null
        if (email.any { it.isWhitespace() }) return null
        val at = email.indexOf('@')
        if (at <= 0 || at != email.lastIndexOf('@')) return null
        val domain = email.substring(at + 1)
        if (domain.length < 3 || !domain.contains('.') || domain.startsWith('.') || domain.endsWith('.')) return null
        return email
    }
}
