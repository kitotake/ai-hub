package dev.aihub.android.core

import org.junit.Assert.assertEquals
import org.junit.Assert.assertThrows
import org.junit.Test

/** Valeurs attendues calculées par une implémentation de référence indépendante (Python), pas par ce code. */
class NamesTest {

    @Test
    fun collapsesWhitespaceAndDropsControls() {
        assertEquals("Work account", Names.normalize("  Work \t account \n"))
    }

    @Test
    fun dropsBidiOverrideAndZeroWidthCharacters() {
        assertEquals("AB", Names.normalize("A\u202EB"))
        assertEquals("Zerowidth", Names.normalize("Zero\u200Bwidth"))
    }

    @Test
    fun controlsAreRemovedBeforeSplitting() {
        // Comportement hérité du projet d'origine : un saut de ligne ou une tabulation supprimés ne laissent pas d'espace.
        assertEquals("Line1Line2", Names.normalize("Line1\nLine2"))
        assertEquals("ab", Names.normalize("a\tb"))
    }

    @Test
    fun nonBreakingSpaceSeparatesWords() {
        assertEquals("A B", Names.normalize("A\u00A0B"))
    }

    @Test
    fun keepsAccents() {
        assertEquals("Compte perso é", Names.normalize("  Compte  perso é "))
    }

    @Test
    fun rejectsEmptyAfterCleaning() {
        assertThrows(IllegalArgumentException::class.java) { Names.normalize("   ") }
        assertThrows(IllegalArgumentException::class.java) { Names.normalize("\u200B\u200B") }
        assertThrows(IllegalArgumentException::class.java) { Names.normalize("") }
    }

    @Test
    fun limitIsFortyCodePoints() {
        assertEquals("a".repeat(40), Names.normalize("a".repeat(40)))
        assertThrows(IllegalArgumentException::class.java) { Names.normalize("a".repeat(41)) }
    }

    @Test
    fun emojiCountAsOneCharacterEach() {
        val smile = "\uD83D\uDE00"
        assertEquals(smile.repeat(40), Names.normalize(smile.repeat(40)))
        assertThrows(IllegalArgumentException::class.java) { Names.normalize(smile.repeat(41)) }
    }
}
