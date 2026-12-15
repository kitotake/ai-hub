package dev.aihub.android.core

import java.io.File
import kotlin.math.pow
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class ThemePaletteTest {
    private fun channel(c: Int): Double {
        val v = c / 255.0
        return if (v <= 0.03928) v / 12.92 else ((v + 0.055) / 1.055).pow(2.4)
    }

    private fun luminance(color: Int): Double =
        0.2126 * channel((color shr 16) and 0xFF) + 0.7152 * channel((color shr 8) and 0xFF) + 0.0722 * channel(color and 0xFF)

    private fun ratio(a: Int, b: Int): Double {
        val la = luminance(a)
        val lb = luminance(b)
        return (maxOf(la, lb) + 0.05) / (minOf(la, lb) + 0.05)
    }

    private fun assertContrast(minimum: Double, label: String, foreground: Int, background: Int) {
        val actual = ratio(foreground, background)
        assertTrue("$label : $actual:1 < $minimum:1", actual >= minimum)
    }

    private val surfaces = listOf(ThemePalette.BG, ThemePalette.BG_ALT, ThemePalette.CARD, ThemePalette.ELEVATED)

    @Test
    fun mainTextIsReadableOnEverySurface() {
        for (surface in surfaces) assertContrast(7.0, "texte principal", ThemePalette.TEXT, surface)
    }

    @Test
    fun secondaryTextReachesAAOnEverySurface() {
        for (surface in surfaces) assertContrast(4.5, "texte secondaire", ThemePalette.TEXT_MUTED, surface)
    }

    @Test
    fun whiteTextOnTheBurntOrangeButtonReachesAA() {
        assertContrast(4.5, "blanc sur orange brûlé", ThemePalette.WHITE, ThemePalette.BURNT)
    }

    @Test
    fun theBurntOrangeButtonStandsOutFromBackgroundAndCards() {
        assertContrast(3.0, "bouton orange sur fond", ThemePalette.BURNT, ThemePalette.BG)
        assertContrast(3.0, "bouton orange sur carte", ThemePalette.BURNT, ThemePalette.CARD)
    }

    @Test
    fun amberAndFeedbackColoursReachAAOnDarkSurfaces() {
        for (surface in listOf(ThemePalette.BG, ThemePalette.BG_ALT, ThemePalette.CARD)) {
            assertContrast(4.5, "ambre", ThemePalette.AMBER, surface)
            assertContrast(4.5, "succès", ThemePalette.SUCCESS, surface)
            assertContrast(4.5, "erreur", ThemePalette.ERROR, surface)
        }
    }

    @Test
    fun bannerAndCloseButtonColoursKeepTheirTextReadable() {
        assertContrast(7.0, "blanc sur conteneur d'erreur", ThemePalette.WHITE, ThemePalette.ERROR_CONTAINER)
        assertContrast(7.0, "texte sur conteneur d'avertissement", ThemePalette.TEXT, ThemePalette.WARNING_CONTAINER)
        assertContrast(4.5, "blanc sur bouton Fermer", ThemePalette.WHITE, ThemePalette.CLOSE_RED)
        assertContrast(3.0, "bouton Fermer sur fond", ThemePalette.CLOSE_RED, ThemePalette.BG)
    }

    @Test
    fun darkenKeepsTheColourOpaqueAndMakesItDarker() {
        val pressed = ThemePalette.darken(ThemePalette.BURNT, 0.85f)
        assertEquals(0xFF, (pressed shr 24) and 0xFF)
        assertEquals((0xB8 * 0.85f).toInt(), (pressed shr 16) and 0xFF)
        assertTrue(luminance(pressed) < luminance(ThemePalette.BURNT))
    }

    @Test
    fun androidResourcesMatchThePalette() {
        val candidates = listOf("src/main/res/values/colors.xml", "app/src/main/res/values/colors.xml", "android/app/src/main/res/values/colors.xml")
        val file = candidates.map { File(it) }.firstOrNull { it.exists() }
            ?: throw AssertionError("colors.xml introuvable : lancez les tests depuis android/app")
        val xml = file.readText()
        val expected = mapOf(
            "aihub_bg" to ThemePalette.BG,
            "aihub_bg_alt" to ThemePalette.BG_ALT,
            "aihub_card" to ThemePalette.CARD,
            "aihub_elevated" to ThemePalette.ELEVATED,
            "aihub_burnt" to ThemePalette.BURNT,
            "aihub_copper" to ThemePalette.COPPER,
            "aihub_amber" to ThemePalette.AMBER,
            "aihub_text" to ThemePalette.TEXT,
            "aihub_text_muted" to ThemePalette.TEXT_MUTED,
            "aihub_border" to ThemePalette.BORDER,
            "aihub_success" to ThemePalette.SUCCESS,
            "aihub_error" to ThemePalette.ERROR
        )
        for ((name, color) in expected) {
            val match = Regex("<color name=\"$name\">#([0-9A-Fa-f]{6})</color>").find(xml)
                ?: throw AssertionError("couleur $name absente de colors.xml")
            assertEquals("couleur $name", color, (0xFF000000L or match.groupValues[1].toLong(16)).toInt())
        }
    }
}
