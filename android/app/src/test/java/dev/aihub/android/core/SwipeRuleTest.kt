package dev.aihub.android.core

import org.junit.Assert.assertEquals
import org.junit.Test

class SwipeRuleTest {
    private val threshold = 50f

    @Test
    fun upwardSwipeMeansNextAndDownwardMeansPrevious() {
        assertEquals(1, SwipeRule.direction(0f, -120f, threshold))
        assertEquals(-1, SwipeRule.direction(0f, 120f, threshold))
    }

    @Test
    fun theThresholdItselfCounts() {
        assertEquals(1, SwipeRule.direction(0f, -50f, threshold))
        assertEquals(0, SwipeRule.direction(0f, -49f, threshold))
    }

    @Test
    fun shortGesturesAreIgnored() {
        assertEquals(0, SwipeRule.direction(0f, -20f, threshold))
        assertEquals(0, SwipeRule.direction(5f, 10f, threshold))
    }

    @Test
    fun diagonalGesturesAreIgnored() {
        assertEquals(0, SwipeRule.direction(100f, -120f, threshold))
        assertEquals(0, SwipeRule.direction(80f, 80f, threshold))
    }

    @Test
    fun aMostlyVerticalGestureWithAlittleDriftCounts() {
        assertEquals(1, SwipeRule.direction(10f, -80f, threshold))
        assertEquals(-1, SwipeRule.direction(-20f, 90f, threshold))
    }
}
