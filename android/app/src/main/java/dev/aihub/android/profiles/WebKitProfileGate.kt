package dev.aihub.android.profiles

import androidx.webkit.Profile
import androidx.webkit.ProfileStore
import androidx.webkit.WebStorageCompat
import androidx.webkit.WebViewFeature
import dev.aihub.android.core.DeleteOutcome
import dev.aihub.android.core.ProfileGate

/**
 * Pont vers androidx.webkit (ProfileStore, Profile). Contraintes établies dans le code de Chromium
 * (android_webview/browser/aw_browser_context_store.cc) :
 *  - getOrCreateProfile / getProfile / setProfile CHARGENT le profil dans le processus ;
 *  - deleteProfile refuse (IllegalStateException) tout profil chargé, jusqu'à la fin du processus ;
 *  - getAllProfileNames ne charge rien.
 */
class WebKitProfileGate : ProfileGate {

    override fun isSupported(): Boolean = WebViewFeature.isFeatureSupported(WebViewFeature.MULTI_PROFILE)

    override fun ensure(profileName: String) {
        profile(profileName)
    }

    override fun wasLoaded(profileName: String): Boolean = profileName in loadedInProcess

    override fun allNames(): List<String> = ProfileStore.getInstance().getAllProfileNames()

    /** Charge (ou crée) le profil : il ne pourra plus être supprimé avant le prochain démarrage du processus. */
    fun profile(profileName: String): Profile {
        val profile = ProfileStore.getInstance().getOrCreateProfile(profileName)
        loadedInProcess.add(profileName)
        return profile
    }

    override fun clearData(profileName: String, done: () -> Unit) {
        val profile = profile(profileName)
        if (WebViewFeature.isFeatureSupported(WebViewFeature.DELETE_BROWSING_DATA)) {
            WebStorageCompat.deleteBrowsingData(profile.webStorage) { done() }
            return
        }
        val cookies = profile.cookieManager
        cookies.removeAllCookies { _ ->
            profile.webStorage.deleteAllData()
            cookies.flush()
            done()
        }
    }

    override fun delete(profileName: String): DeleteOutcome {
        return try {
            if (ProfileStore.getInstance().deleteProfile(profileName)) DeleteOutcome.Deleted else DeleteOutcome.NotFound
        } catch (e: IllegalStateException) {
            DeleteOutcome.Refused(e.message ?: "IllegalStateException")
        } catch (e: IllegalArgumentException) {
            DeleteOutcome.Refused(e.message ?: "IllegalArgumentException")
        } catch (e: UnsupportedOperationException) {
            DeleteOutcome.Refused(e.message ?: "UnsupportedOperationException")
        }
    }

    private companion object {
        /** Par processus (pas par Activity) : un profil chargé par une Activity précédente reste chargé. */
        val loadedInProcess: MutableSet<String> = HashSet()
    }
}
