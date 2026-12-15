package dev.aihub.android.core

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

private class MemoryStore : PreferenceStore {
    val values = HashMap<String, Boolean>()
    override fun getBoolean(key: String, default: Boolean): Boolean = values[key] ?: default
    override fun putBoolean(key: String, value: Boolean) {
        values[key] = value
    }
}

class HubPreferencesTest {

    @Test
    fun endOfListDialogIsShownByDefault() {
        assertFalse(HubPreferences(MemoryStore()).hideEndOfListDialog)
    }

    @Test
    fun hidingTheDialogSurvivesANewPreferencesObject() {
        val store = MemoryStore()
        HubPreferences(store).hideEndOfListDialog = true
        assertTrue(HubPreferences(store).hideEndOfListDialog)
    }

    @Test
    fun theSwipeHintIsShownOnlyOnce() {
        val store = MemoryStore()
        assertFalse(HubPreferences(store).swipeHintShown)
        HubPreferences(store).swipeHintShown = true
        assertTrue(HubPreferences(store).swipeHintShown)
        assertFalse(HubPreferences(store).hideEndOfListDialog)
    }

    @Test
    fun theDialogCanBeReEnabled() {
        val store = MemoryStore()
        val prefs = HubPreferences(store)
        prefs.hideEndOfListDialog = true
        prefs.hideEndOfListDialog = false
        assertFalse(HubPreferences(store).hideEndOfListDialog)
    }
}
