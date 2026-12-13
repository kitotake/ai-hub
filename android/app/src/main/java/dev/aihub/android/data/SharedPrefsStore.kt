package dev.aihub.android.data

import android.content.Context
import dev.aihub.android.core.PreferenceStore

/** Réglages de l'interface dans SharedPreferences. `commit()` (synchrone) : le fichier est minuscule et le réglage doit survivre à un arrêt brutal. */
class SharedPrefsStore(context: Context) : PreferenceStore {
    private val prefs = context.getSharedPreferences(FILE, Context.MODE_PRIVATE)

    override fun getBoolean(key: String, default: Boolean): Boolean = prefs.getBoolean(key, default)

    override fun putBoolean(key: String, value: Boolean) {
        prefs.edit().putBoolean(key, value).commit()
    }

    private companion object {
        const val FILE = "aihub_prefs"
    }
}
