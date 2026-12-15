package dev.aihub.android.core

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class SwipeTrackerTest {
    private fun oneFinger() = SwipeTracker(requiredPointers = 1, slopPx = 8f, thresholdPx = 48f)
    private fun twoFingers() = SwipeTracker(requiredPointers = 2, slopPx = 8f, thresholdPx = 48f)

    @Test
    fun upwardDragStartsAfterTheSlopAndEndsWithNext() {
        val tracker = oneFinger()
        assertEquals(SwipeEvent.None, tracker.onDown(1, 100f, 500f))
        assertEquals(SwipeEvent.None, tracker.onMove(1, 100f, 496f))
        assertEquals(SwipeEvent.StartDrag, tracker.onMove(1, 101f, 480f))
        assertEquals(SwipeEvent.Dragging(-60f), tracker.onMove(1, 101f, 440f))
        assertEquals(SwipeEvent.Ended(1), tracker.onUp())
    }

    @Test
    fun downwardDragEndsWithPrevious() {
        val tracker = oneFinger()
        tracker.onDown(1, 100f, 300f)
        assertEquals(SwipeEvent.StartDrag, tracker.onMove(1, 100f, 330f))
        tracker.onMove(1, 100f, 380f)
        assertEquals(SwipeEvent.Ended(-1), tracker.onUp())
    }

    @Test
    fun aShortDragEndsWithNothing() {
        val tracker = oneFinger()
        tracker.onDown(1, 100f, 500f)
        assertEquals(SwipeEvent.StartDrag, tracker.onMove(1, 100f, 485f))
        tracker.onMove(1, 100f, 470f)
        assertEquals(SwipeEvent.Ended(0), tracker.onUp())
    }

    @Test
    fun aHorizontalGestureIsRejectedForTheWholeGesture() {
        val tracker = oneFinger()
        tracker.onDown(1, 100f, 500f)
        assertEquals(SwipeEvent.None, tracker.onMove(1, 130f, 502f))
        assertEquals(SwipeEvent.None, tracker.onMove(1, 132f, 400f))
        assertFalse(tracker.isTracking)
        assertEquals(SwipeEvent.None, tracker.onUp())
    }

    @Test
    fun anAmbiguousDiagonalWaitsWithoutStartingOrRejecting() {
        val tracker = oneFinger()
        tracker.onDown(1, 100f, 500f)
        assertEquals(SwipeEvent.None, tracker.onMove(1, 107f, 491f))
        assertTrue(tracker.isTracking)
        assertEquals(SwipeEvent.StartDrag, tracker.onMove(1, 107f, 470f))
    }

    @Test
    fun aSecondFingerCancelsAOneFingerGesture() {
        val tracker = oneFinger()
        tracker.onDown(1, 100f, 500f)
        tracker.onDown(2, 100f, 500f)
        assertEquals(SwipeEvent.None, tracker.onMove(2, 100f, 400f))
        assertFalse(tracker.isTracking)
    }

    @Test
    fun twoFingerModeIgnoresASingleFinger() {
        val tracker = twoFingers()
        tracker.onDown(1, 100f, 500f)
        assertFalse(tracker.isTracking)
        assertEquals(SwipeEvent.None, tracker.onMove(1, 100f, 300f))
        assertEquals(SwipeEvent.None, tracker.onUp())
    }

    @Test
    fun twoFingersMovingUpTogetherSwitchToTheNextInstance() {
        val tracker = twoFingers()
        tracker.onDown(1, 100f, 500f)
        tracker.onDown(2, 150f, 500f)
        assertTrue(tracker.isTracking)
        assertEquals(SwipeEvent.StartDrag, tracker.onMove(2, 150f, 470f))
        assertEquals(SwipeEvent.Dragging(-100f), tracker.onMove(2, 150f, 400f))
        assertEquals(SwipeEvent.Ended(1), tracker.onUp())
    }

    @Test
    fun liftingOneFingerEndsTheTwoFingerDragAtOnce() {
        val tracker = twoFingers()
        tracker.onDown(2, 150f, 300f)
        assertEquals(SwipeEvent.StartDrag, tracker.onMove(2, 150f, 340f))
        tracker.onMove(2, 150f, 400f)
        assertEquals(SwipeEvent.Ended(-1), tracker.onMove(1, 150f, 405f))
        assertEquals(SwipeEvent.None, tracker.onMove(1, 150f, 500f))
    }

    @Test
    fun aPinchDoesNotMoveTheCentreSoItIsNotASwipe() {
        val tracker = twoFingers()
        tracker.onDown(2, 150f, 500f)
        assertEquals(SwipeEvent.None, tracker.onMove(2, 150f, 502f))
        assertEquals(SwipeEvent.None, tracker.onMove(2, 150f, 498f))
        assertEquals(SwipeEvent.None, tracker.onUp())
    }

    @Test
    fun threeFingersAreIgnored() {
        val tracker = twoFingers()
        tracker.onDown(3, 150f, 500f)
        assertEquals(SwipeEvent.None, tracker.onMove(3, 150f, 300f))
        assertFalse(tracker.isTracking)
    }

    @Test
    fun cancelDuringADragEndsWithNothingAndAllowsANewGesture() {
        val tracker = oneFinger()
        tracker.onDown(1, 100f, 500f)
        tracker.onMove(1, 100f, 470f)
        assertEquals(SwipeEvent.Ended(0), tracker.onCancel())
        assertEquals(SwipeEvent.None, tracker.onCancel())
        tracker.onDown(1, 100f, 500f)
        assertEquals(SwipeEvent.StartDrag, tracker.onMove(1, 100f, 480f))
    }

    @Test
    fun aNewGestureWorksAfterAFinishedOne() {
        val tracker = oneFinger()
        tracker.onDown(1, 100f, 500f)
        tracker.onMove(1, 100f, 440f)
        assertEquals(SwipeEvent.Ended(1), tracker.onUp())
        tracker.onDown(1, 100f, 200f)
        tracker.onMove(1, 100f, 260f)
        assertEquals(SwipeEvent.Ended(-1), tracker.onUp())
    }
}
