package dev.aihub.android.core

import java.util.UUID

/** Un compte = un profil WebView nommé `acc_<uuid sans tirets>`. Les autres profils (Default, lab_*) ne sont jamais touchés. */
object ProfileNames {
    const val ACCOUNT_PREFIX = "acc_"
    private val ID_PATTERN = Regex("^[0-9a-f]{32}$")

    fun isValidId(id: String): Boolean = ID_PATTERN.matches(id)

    fun forAccount(id: String): String = ACCOUNT_PREFIX + id

    fun accountIdOrNull(profileName: String): String? {
        if (!profileName.startsWith(ACCOUNT_PREFIX)) return null
        val id = profileName.removePrefix(ACCOUNT_PREFIX)
        return if (isValidId(id)) id else null
    }

    fun newAccountId(): String = UUID.randomUUID().toString().replace("-", "")
}
