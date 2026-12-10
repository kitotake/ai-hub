package dev.aihub.android.core

import org.json.JSONArray
import org.json.JSONException
import org.json.JSONObject

data class DecodeResult(val state: AppState, val droppedEntries: Int)

object StateCodec {
    const val SCHEMA_VERSION = 1

    fun encode(state: AppState): String {
        val root = JSONObject()
        root.put("version", SCHEMA_VERSION)
        root.put("activeId", state.activeId ?: JSONObject.NULL)
        root.put("memoryPolicy", state.memoryPolicy.name)
        val accounts = JSONArray()
        for (account in state.accounts) {
            val entry = JSONObject()
            entry.put("id", account.id)
            entry.put("name", account.name)
            entry.put("provider", account.provider)
            entry.put("hue", account.hue)
            accounts.put(entry)
        }
        root.put("accounts", accounts)
        return root.toString(2)
    }

    /** Les entrées invalides sont écartées et comptées (jamais acceptées silencieusement). */
    @Throws(JSONException::class)
    fun decode(text: String): DecodeResult {
        val root = JSONObject(text)
        if (root.optInt("version", -1) != SCHEMA_VERSION) {
            throw JSONException("Version d'état non prise en charge.")
        }
        val array = root.optJSONArray("accounts") ?: throw JSONException("Liste de comptes absente.")
        val accounts = ArrayList<Account>()
        val seen = HashSet<String>()
        var dropped = 0
        for (i in 0 until array.length()) {
            val account = parseAccount(array.optJSONObject(i))
            if (account == null || accounts.size >= MAX_ACCOUNTS || !seen.add(account.id)) {
                dropped++
            } else {
                accounts.add(account)
            }
        }
        val activeCandidate = root.stringOrNull("activeId")
        val active = if (activeCandidate != null && accounts.any { it.id == activeCandidate }) activeCandidate else null
        return DecodeResult(AppState(accounts, active, parsePolicy(root.stringOrNull("memoryPolicy"))), dropped)
    }

    private fun parseAccount(entry: JSONObject?): Account? {
        if (entry == null) return null
        val id = entry.stringOrNull("id") ?: return null
        if (!ProfileNames.isValidId(id)) return null
        val rawName = entry.stringOrNull("name") ?: return null
        val name = try {
            Names.normalize(rawName)
        } catch (e: IllegalArgumentException) {
            return null
        }
        val provider = entry.stringOrNull("provider") ?: return null
        if (Providers.byId(provider) == null) return null
        return Account(id, name, provider, Palette.normalizeHue(entry.optInt("hue", Palette.DEFAULT_HUE)))
    }

    private fun parsePolicy(raw: String?): MemoryPolicy =
        MemoryPolicy.values().firstOrNull { it.name == raw } ?: MemoryPolicy.KEEP_HIDDEN
}
