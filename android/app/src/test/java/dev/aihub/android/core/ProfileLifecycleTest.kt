package dev.aihub.android.core

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** La suppression de profils suit la règle établie dans le code de Chromium (voir FakeProfileGate.delete). */
class ProfileLifecycleTest {
    private val events = ArrayList<String>()
    private val gate = FakeProfileGate(events)
    private val tombstones = FakeTombstones(events)
    private val lifecycle = ProfileLifecycle(gate, tombstones)

    @Test
    fun aProfileNeverLoadedInThisProcessIsDeletedImmediately() {
        gate.existing.add("acc_x")
        lifecycle.markForDeletion("acc_x")
        var message: String? = "pas appelé"
        lifecycle.finishDeletion("acc_x") { message = it }
        assertNull(message)
        assertFalse("acc_x" in gate.existing)
        assertTrue(tombstones.names.isEmpty())
        assertFalse(events.contains("clear:acc_x"))
    }

    @Test
    fun aLoadedProfileIsClearedThenItsDeletionIsDeferred() {
        gate.ensure("acc_y")
        lifecycle.markForDeletion("acc_y")
        var message: String? = null
        lifecycle.finishDeletion("acc_y") { message = it }
        assertTrue(events.indexOf("clear:acc_y") in 0 until events.indexOf("delete:acc_y"))
        assertNotNull(message)
        assertTrue("acc_y" in gate.existing)
        assertEquals(setOf("acc_y"), tombstones.names)
    }

    @Test
    fun sweepDeletesTombstonedProfilesInAFreshProcess() {
        gate.existing.add("acc_z")
        tombstones.names.add("acc_z")
        val results = lifecycle.sweepAtStartup(emptySet())
        assertEquals(listOf(SweepResult("acc_z", "supprimé")), results)
        assertTrue(tombstones.names.isEmpty())
        assertFalse("acc_z" in gate.existing)
    }

    @Test
    fun sweepNeverDeletesAProfileStillReferencedByAnAccount() {
        gate.existing.add("acc_k")
        tombstones.names.add("acc_k")
        val results = lifecycle.sweepAtStartup(setOf("acc_k"))
        assertEquals(1, results.size)
        assertTrue(results[0].outcome.startsWith("ignoré"))
        assertTrue("acc_k" in gate.existing)
        assertFalse(events.contains("delete:acc_k"))
        assertTrue(tombstones.names.isEmpty())
    }

    @Test
    fun sweepKeepsTheTombstoneWhenTheSystemRefuses() {
        gate.ensure("acc_r")
        tombstones.names.add("acc_r")
        val results = lifecycle.sweepAtStartup(emptySet())
        assertTrue(results[0].outcome.startsWith("refusé"))
        assertEquals(setOf("acc_r"), tombstones.names)
    }

    @Test
    fun sweepReportsProfilesAlreadyGone() {
        tombstones.names.add("acc_gone")
        val results = lifecycle.sweepAtStartup(emptySet())
        assertEquals(listOf(SweepResult("acc_gone", "déjà absent")), results)
        assertTrue(tombstones.names.isEmpty())
    }

    @Test
    fun sweepDoesNothingWhenIsolationIsUnsupported() {
        gate.supported = false
        tombstones.names.add("acc_q")
        assertTrue(lifecycle.sweepAtStartup(emptySet()).isEmpty())
        assertEquals(setOf("acc_q"), tombstones.names)
    }

    @Test
    fun orphansExcludeForeignProfilesAndPendingDeletions() {
        val known = testId(1)
        val orphan = testId(2)
        val pending = testId(3)
        gate.existing.addAll(listOf("acc_$known", "acc_$orphan", "acc_$pending", "lab_a", "acc_not-an-id"))
        tombstones.names.add("acc_$pending")
        assertEquals(listOf(orphan), lifecycle.orphanIds(setOf(known)))
    }

    @Test
    fun scanningForOrphansLoadsNoProfile() {
        gate.existing.add("acc_" + testId(2))
        lifecycle.orphanIds(emptySet())
        assertTrue(gate.loaded.isEmpty())
    }
}
