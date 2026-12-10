package dev.aihub.android.core

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotSame
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test

class SmallLogicTest {

    // ---- Palette (attendus issus de la référence Python) ----

    @Test
    fun hueNormalization() {
        assertEquals(330, Palette.normalizeHue(-30))
        assertEquals(0, Palette.normalizeHue(360))
        assertEquals(5, Palette.normalizeHue(725))
    }

    @Test
    fun circularDistanceWrapsAround() {
        assertEquals(20, Palette.circularDistance(350, 10))
        assertEquals(180, Palette.circularDistance(0, 180))
    }

    @Test
    fun nextHueSpreadsNewInstances() {
        assertEquals(210, Palette.nextHue(emptyList()))
        assertEquals(30, Palette.nextHue(listOf(210)))
        assertEquals(120, Palette.nextHue(listOf(210, 30)))
        val picked = ArrayList<Int>()
        repeat(6) { picked.add(Palette.nextHue(picked)) }
        assertEquals(listOf(210, 30, 120, 300, 75, 165), picked)
    }

    @Test
    fun nextHueToleratesOutOfRangeInput() {
        val hue = Palette.nextHue(listOf(359, 719))
        assertEquals(180, hue)
        assertTrue(hue in 0..359)
    }

    // ---- swapAdjacent ----

    @Test
    fun swapAdjacentMovesWithoutMutatingTheInput() {
        val original = listOf("a", "b", "c")
        assertEquals(listOf("b", "a", "c"), ListOps.swapAdjacent(original, 0, 1))
        assertEquals(listOf("b", "a", "c"), ListOps.swapAdjacent(original, 1, -1))
        assertEquals(listOf("a", "b", "c"), original)
        assertNotSame(original, ListOps.swapAdjacent(original, 0, 1))
    }

    @Test
    fun swapAdjacentAtTheEdgeDoesNothing() {
        assertNull(ListOps.swapAdjacent(listOf("a", "b"), 0, -1))
        assertNull(ListOps.swapAdjacent(listOf("a", "b"), 1, 1))
    }

    @Test
    fun swapAdjacentRejectsBadArguments() {
        assertThrows(IllegalArgumentException::class.java) { ListOps.swapAdjacent(listOf("a", "b"), 0, 0) }
        assertThrows(IllegalArgumentException::class.java) { ListOps.swapAdjacent(listOf("a", "b"), 5, 1) }
        assertThrows(IllegalArgumentException::class.java) { ListOps.swapAdjacent(emptyList<String>(), 0, 1) }
    }

    // ---- Janitor ----

    @Test
    fun keepHiddenNeverUnloads() {
        val due = Janitor.dueIds(mapOf("a" to 0L), setOf("a"), "b", MemoryPolicy.KEEP_HIDDEN, 10_000_000L)
        assertTrue(due.isEmpty())
    }

    @Test
    fun unloadsExactlyAtTheThreshold() {
        val hidden = mapOf("a" to 0L)
        assertTrue(Janitor.dueIds(hidden, setOf("a"), "b", MemoryPolicy.AFTER_5_MIN, 299_999L).isEmpty())
        assertEquals(listOf("a"), Janitor.dueIds(hidden, setOf("a"), "b", MemoryPolicy.AFTER_5_MIN, 300_000L))
    }

    @Test
    fun neverUnloadsTheActiveOrAlreadyClosedInstance() {
        val hidden = mapOf("a" to 0L, "b" to 0L)
        assertEquals(listOf("b"), Janitor.dueIds(hidden, setOf("a", "b"), "a", MemoryPolicy.IMMEDIATELY, 1L))
        assertTrue(Janitor.dueIds(hidden, setOf("a"), "a", MemoryPolicy.IMMEDIATELY, 1L).isEmpty())
    }

    // ---- PurgePolicy ----

    @Test
    fun purgeRefusedWhenDegraded() {
        assertTrue(PurgePolicy.decide(listOf("x"), setOf("x"), true) is PurgeDecision.Refused)
    }

    @Test
    fun purgeRefusedForNonOrphans() {
        assertTrue(PurgePolicy.decide(listOf("x", "y"), setOf("x"), false) is PurgeDecision.Refused)
    }

    @Test
    fun purgeAllowedMapsToProfileNamesWithoutDuplicates() {
        val ids = listOf(testId(1), testId(2), testId(1))
        val decision = PurgePolicy.decide(ids, setOf(testId(1), testId(2)), false)
        assertEquals(
            PurgeDecision.Allowed(listOf("acc_" + testId(1), "acc_" + testId(2))),
            decision
        )
        assertEquals(PurgeDecision.Allowed(emptyList()), PurgePolicy.decide(emptyList(), emptySet(), false))
    }

    // ---- ProfileNames ----

    @Test
    fun profileNamesRoundTripAndRejectLookalikes() {
        val generated = ProfileNames.newAccountId()
        assertTrue(ProfileNames.isValidId(generated))
        assertEquals(generated, ProfileNames.accountIdOrNull(ProfileNames.forAccount(generated)))
        val fixed = "0123456789abcdef0123456789abcdef"
        assertEquals(fixed, ProfileNames.accountIdOrNull("acc_$fixed"))
        assertNull(ProfileNames.accountIdOrNull("Default"))
        assertNull(ProfileNames.accountIdOrNull("lab_a"))
        assertNull(ProfileNames.accountIdOrNull("acc_" + fixed.uppercase()))
        assertNull(ProfileNames.accountIdOrNull("acc_short"))
    }
}
