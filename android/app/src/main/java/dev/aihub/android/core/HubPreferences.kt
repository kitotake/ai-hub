package dev.aihub.android.core

/** Stockage clé/valeur minimal (SharedPreferences sur Android, table en mémoire dans les tests). */
interface PreferenceStore {
    fun getBoolean(key: String, default: Boolean): Boolean
    fun putBoolean(key: String, value: Boolean)
}

/** Réglages de l'interface mobile, séparés de l'état des comptes : l'état J1 (comptes, profils, sessions) reste intact. */
class HubPreferences(private val store: PreferenceStore) {

    /** « Ne plus afficher cette page » : si vrai, dépasser la dernière instance revient à la première. */
    var hideEndOfListDialog: Boolean
        get() = store.getBoolean(KEY_HIDE_END_DIALOG, false)
        set(value) = store.putBoolean(KEY_HIDE_END_DIALOG, value)

    /** L'astuce « où balayer pour changer d'instance » n'est montrée qu'une fois. */
    var swipeHintShown: Boolean
        get() = store.getBoolean(KEY_SWIPE_HINT, false)
        set(value) = store.putBoolean(KEY_SWIPE_HINT, value)

    private companion object {
        const val KEY_HIDE_END_DIALOG = "hide_end_of_list_dialog"
        const val KEY_SWIPE_HINT = "swipe_hint_shown"
    }
}
