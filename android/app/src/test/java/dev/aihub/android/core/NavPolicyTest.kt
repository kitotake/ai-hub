package dev.aihub.android.core

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class NavPolicyTest {

    @Test
    fun allowsOnlyWebSchemesInPage() {
        for (url in listOf("https://claude.ai/", "http://example.com/", "about:blank", "blob:https://claude.ai/abc", "HTTPS://X.COM")) {
            assertTrue(url, NavPolicy.inPageSchemeAllowed(url))
        }
    }

    @Test
    fun blocksDangerousSchemesInPage() {
        for (url in listOf("intent://scan/#Intent;end", "market://details?id=x", "javascript:alert(1)", "data:text/html,x", "file:///etc/passwd", "tel:123", "")) {
            assertFalse(url, NavPolicy.inPageSchemeAllowed(url))
        }
    }

    @Test
    fun popupToOrdinaryHttpsOpensExternally() {
        assertEquals(PopupAction.OPEN_EXTERNALLY, NavPolicy.popupPolicy("https://example.com/"))
    }

    @Test
    fun popupToGoogleSignInIsBlocked() {
        assertEquals(PopupAction.BLOCK_GOOGLE_SIGN_IN, NavPolicy.popupPolicy("https://accounts.google.com/o/oauth2/auth"))
        assertEquals(PopupAction.BLOCK_GOOGLE_SIGN_IN, NavPolicy.popupPolicy("https://sub.accounts.google.com/x"))
    }

    @Test
    fun lookalikeOfGoogleSignInIsNotBlockedAsGoogle() {
        assertEquals(PopupAction.OPEN_EXTERNALLY, NavPolicy.popupPolicy("https://accountsXgoogle.com/"))
    }

    @Test
    fun popupWithNonHttpsSchemeIsBlocked() {
        for (url in listOf("http://example.com", "intent://x", "garbage", "")) {
            assertEquals(url, PopupAction.BLOCK_SCHEME, NavPolicy.popupPolicy(url))
        }
    }

    @Test
    fun onlyTheHostLeavesTheWebLayer() {
        assertEquals("claude.ai", NavPolicy.hostOf("https://claude.ai/chat/secret?token=abc"))
        assertNull(NavPolicy.hostOf(null))
    }

    @Test
    fun recognisesGoogleSignInHostForInPageRedirects() {
        assertTrue(NavPolicy.isGoogleSignInHost("accounts.google.com"))
        assertTrue(NavPolicy.isGoogleSignInHost("ACCOUNTS.GOOGLE.COM"))
        assertTrue(NavPolicy.isGoogleSignInHost("sub.accounts.google.com"))
        assertFalse(NavPolicy.isGoogleSignInHost("gemini.google.com"))
        assertFalse(NavPolicy.isGoogleSignInHost("accountsXgoogle.com"))
        assertFalse(NavPolicy.isGoogleSignInHost("accounts.google.com.evil.example"))
        assertFalse(NavPolicy.isGoogleSignInHost(null))
    }
}
