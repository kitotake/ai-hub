package dev.aihub.android.core

import org.junit.Assert.assertEquals
import org.junit.Test

class InstanceNavigatorTest {
    private val ids = listOf("claude1", "claude2", "gpt1", "gpt2")

    @Test
    fun nextGoesToTheFollowingInstance() {
        assertEquals(NavStep.Go("claude2"), InstanceNavigator.next(ids, "claude1", wrapToFirst = false))
        assertEquals(NavStep.Go("gpt1"), InstanceNavigator.next(ids, "claude2", wrapToFirst = false))
        assertEquals(NavStep.Go("gpt2"), InstanceNavigator.next(ids, "gpt1", wrapToFirst = true))
    }

    @Test
    fun pastTheLastInstanceAsksToCreateOneUnlessWrapping() {
        assertEquals(NavStep.EndOfList, InstanceNavigator.next(ids, "gpt2", wrapToFirst = false))
        assertEquals(NavStep.Go("claude1"), InstanceNavigator.next(ids, "gpt2", wrapToFirst = true))
    }

    @Test
    fun singleInstance() {
        val one = listOf("claude1")
        assertEquals(NavStep.EndOfList, InstanceNavigator.next(one, "claude1", wrapToFirst = false))
        assertEquals(NavStep.Stay, InstanceNavigator.next(one, "claude1", wrapToFirst = true))
        assertEquals(NavStep.Stay, InstanceNavigator.previous(one, "claude1"))
    }

    @Test
    fun previousGoesBackAndStopsAtTheFirstInstance() {
        assertEquals(NavStep.Go("gpt1"), InstanceNavigator.previous(ids, "gpt2"))
        assertEquals(NavStep.Go("claude1"), InstanceNavigator.previous(ids, "claude2"))
        assertEquals(NavStep.Stay, InstanceNavigator.previous(ids, "claude1"))
    }

    @Test
    fun unknownOrMissingActiveInstanceStartsAtTheFirst() {
        assertEquals(NavStep.Go("claude1"), InstanceNavigator.next(ids, null, wrapToFirst = false))
        assertEquals(NavStep.Go("claude1"), InstanceNavigator.next(ids, "supprimee", wrapToFirst = true))
        assertEquals(NavStep.Go("claude1"), InstanceNavigator.previous(ids, null))
    }

    @Test
    fun emptyListDoesNothing() {
        assertEquals(NavStep.Stay, InstanceNavigator.next(emptyList(), null, wrapToFirst = false))
        assertEquals(NavStep.Stay, InstanceNavigator.previous(emptyList(), null))
    }

    @Test
    fun fullLoopWithWrappingFollowsTheHubOrder() {
        var active: String? = "claude1"
        val visited = ArrayList<String>()
        repeat(5) {
            val step = InstanceNavigator.next(ids, active, wrapToFirst = true) as NavStep.Go
            active = step.id
            visited.add(step.id)
        }
        assertEquals(listOf("claude2", "gpt1", "gpt2", "claude1", "claude2"), visited)
    }
}
