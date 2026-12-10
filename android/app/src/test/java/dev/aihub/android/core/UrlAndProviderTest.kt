package dev.aihub.android.core

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class UrlAndProviderTest {
    private val claude = Providers.byId("claude")!!

    private fun parts(url: String): UrlParts = UrlParser.parse(url)!!

    @Test
    fun parsesSchemeHostAndIgnoresPathQueryFragment() {
        val p = parts("https://claude.ai/chats?x=1#frag")
        assertEquals("https", p.scheme)
        assertEquals("claude.ai", p.host)
        assertFalse(p.hasUserInfo)
    }

    @Test
    fun lowercasesHostAndTrimsTrailingDotAndPort() {
        assertEquals("claude.ai", parts("HTTPS://Claude.AI./x").host)
        assertEquals("claude.ai", parts("https://claude.ai:8443/x").host)
    }

    @Test
    fun detectsUserInfo() {
        val p = parts("https://user:pw@claude.ai/")
        assertTrue(p.hasUserInfo)
        assertEquals("claude.ai", p.host)
    }

    @Test
    fun backslashEndsTheAuthorityLikeBrowsers() {
        assertEquals("claude.ai", parts("https://claude.ai\\@evil.com/").host)
        assertEquals("evil.com", parts("https://evil.com\\@claude.ai/").host)
        assertEquals("evil.com", parts("https://evil.com#@claude.ai/").host)
    }

    @Test
    fun parsesIpv6Literal() {
        assertEquals("[::1]", parts("https://[::1]:3000/x").host)
    }

    @Test
    fun opaqueSchemesHaveNoHost() {
        assertNull(parts("about:blank").host)
        assertEquals("blob", parts("blob:https://claude.ai/abc").scheme)
        assertNull(parts("blob:https://claude.ai/abc").host)
    }

    @Test
    fun toleratesCharactersThatJavaNetUriRejects() {
        assertEquals("claude.ai", parts("https://claude.ai/a|b{c}").host)
    }

    @Test
    fun rejectsGarbage() {
        assertNull(UrlParser.parse(""))
        assertNull(UrlParser.parse("no-scheme"))
        assertNull(UrlParser.parse(":foo"))
        assertNull(UrlParser.parse("1http://x"))
        assertNull(parts("https://").host)
    }

    @Test
    fun hostMatchesOnLabelBoundaries() {
        assertTrue(Providers.hostMatches("claude.ai", "claude.ai"))
        assertTrue(Providers.hostMatches("www.claude.ai", "claude.ai"))
        assertTrue(Providers.hostMatches("CLAUDE.AI.", "claude.ai"))
        assertFalse(Providers.hostMatches("evilclaude.ai", "claude.ai"))
        assertFalse(Providers.hostMatches("claude.ai.evil.com", "claude.ai"))
        assertFalse(Providers.hostMatches("", "claude.ai"))
    }

    @Test
    fun acceptsHttpsLinksOnProviderDomains() {
        assertEquals(NavCheck.Ok("https://claude.ai/chat/123"), Providers.checkNavigable(claude, "https://claude.ai/chat/123"))
        assertEquals(NavCheck.Ok("https://sub.anthropic.com/x"), Providers.checkNavigable(claude, "https://sub.anthropic.com/x"))
        assertEquals(NavCheck.Ok("https://claude.ai/x"), Providers.checkNavigable(claude, "  https://claude.ai/x  "))
    }

    @Test
    fun refusesEverythingElse() {
        val refused = listOf(
            "http://claude.ai/",
            "https://evil.com/",
            "https://claude.ai@evil.com/",
            "https://evilclaude.ai/",
            "ftp://claude.ai",
            "javascript:alert(1)",
            "https://",
            "",
            "https://claude.ai.evil.com/"
        )
        for (url in refused) {
            assertTrue("devrait être refusé : $url", Providers.checkNavigable(claude, url) is NavCheck.Refused)
        }
    }

    @Test
    fun elevenProvidersWithUniqueIdsAndHttpsHomes() {
        assertEquals(11, Providers.all.size)
        assertEquals(11, Providers.all.map { it.id }.toSet().size)
        for (provider in Providers.all) {
            assertTrue(provider.id, provider.homeUrl.startsWith("https://"))
            assertTrue(provider.id, provider.domains.isNotEmpty())
            val home = Providers.checkNavigable(provider, provider.homeUrl)
            assertTrue("l'accueil de ${provider.id} doit être navigable", home is NavCheck.Ok)
        }
    }
}
