package dev.aihub.android.core

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test

class HubEngineTest {

    private class Rig(initial: AppState = AppState(), degraded: Boolean = false, supported: Boolean = true) {
        val events = ArrayList<String>()
        val gate = FakeProfileGate(events)
        val tombstones = FakeTombstones(events)
        val persistence = MemoryPersistence(events)
        val host = FakeHost(gate, events)
        var now = 1_000L
        private var counter = 0
        val engine: HubEngine
        val snapshots = ArrayList<Snapshot>()

        init {
            gate.supported = supported
            for (account in initial.accounts) gate.existing.add(ProfileNames.forAccount(account.id))
            engine = HubEngine(
                StartupState(initial, degraded, null),
                persistence, gate, host, ProfileLifecycle(gate, tombstones),
                { now },
                { counter += 1; testId(counter) }
            )
            engine.addListener { snapshots.add(it) }
        }
    }

    private fun account(n: Int, provider: String = "claude") = Account(testId(n), "Compte $n", provider, 210)

    // ---- création ----

    @Test
    fun createAddsAnActiveAccountAndPersistsIt() {
        val rig = Rig()
        rig.engine.create("  Perso  ", "claude")
        val snapshot = rig.engine.snapshot()
        val created = snapshot.accounts.single()
        assertEquals("Perso", created.name)
        assertEquals("claude", created.provider)
        assertEquals(210, created.hue)
        assertEquals(created.id, snapshot.activeId)
        assertEquals(1, rig.persistence.saved.size)
        assertTrue(rig.events.contains("ensure:acc_" + created.id))
        assertTrue(rig.events.contains("open:" + created.id))
        assertTrue(rig.events.contains("show:" + created.id))
    }

    @Test
    fun twoInstancesOfTheSameProviderGetDistinctProfilesAndHues() {
        val rig = Rig()
        rig.engine.create("Claude 1", "claude")
        rig.engine.create("Claude 2", "claude")
        val accounts = rig.engine.snapshot().accounts
        assertEquals(2, accounts.size)
        assertEquals(listOf(210, 30), accounts.map { it.hue })
        assertEquals(2, accounts.map { ProfileNames.forAccount(it.id) }.toSet().size)
        assertEquals(setOf("acc_" + accounts[0].id, "acc_" + accounts[1].id), rig.gate.existing)
    }

    @Test
    fun createRejectsBadInputWithoutTouchingState() {
        val rig = Rig()
        assertThrows(CommandException::class.java) { rig.engine.create("   ", "claude") }
        assertThrows(CommandException::class.java) { rig.engine.create("Ok", "nope") }
        assertTrue(rig.persistence.saved.isEmpty())
        assertTrue(rig.engine.snapshot().accounts.isEmpty())
        assertTrue(rig.gate.existing.isEmpty())
    }

    @Test
    fun createIsRefusedWhenIsolationIsUnsupported() {
        val rig = Rig(supported = false)
        val error = assertThrows(CommandException::class.java) { rig.engine.create("Perso", "claude") }
        assertTrue(error.message!!.contains("Isolation"))
        assertTrue(rig.events.none { it.startsWith("open:") })
    }

    @Test
    fun createStopsAtTheAccountLimit() {
        val rig = Rig()
        repeat(MAX_ACCOUNTS) { rig.engine.create("Compte $it", "claude") }
        assertThrows(CommandException::class.java) { rig.engine.create("De trop", "claude") }
        assertEquals(MAX_ACCOUNTS, rig.engine.snapshot().accounts.size)
    }

    @Test
    fun aPersistFailureIsReportedButTheActionStaysApplied() {
        val rig = Rig()
        rig.persistence.error = "disque plein"
        rig.engine.create("Perso", "claude")
        val snapshot = rig.engine.snapshot()
        assertEquals(1, snapshot.accounts.size)
        assertTrue(snapshot.notice!!.contains("disque plein"))
    }

    // ---- renommer, couleur, ordre ----

    @Test
    fun renameNormalizesAndUnknownIdsAreRejected() {
        val rig = Rig(AppState(listOf(account(1))))
        rig.engine.rename(testId(1), "  Nouveau \t nom ")
        assertEquals("Nouveau nom", rig.engine.snapshot().accounts[0].name)
        assertThrows(CommandException::class.java) { rig.engine.rename(testId(99), "X") }
        assertThrows(CommandException::class.java) { rig.engine.rename(testId(1), "\u200B") }
    }

    @Test
    fun setColorNormalizesTheHue() {
        val rig = Rig(AppState(listOf(account(1))))
        rig.engine.setColor(testId(1), -30)
        assertEquals(330, rig.engine.snapshot().accounts[0].hue)
    }

    @Test
    fun moveSwapsNeighboursAndIgnoresTheEdges() {
        val rig = Rig(AppState(listOf(account(1), account(2), account(3))))
        rig.engine.move(testId(2), -1)
        assertEquals(listOf(testId(2), testId(1), testId(3)), rig.engine.snapshot().accounts.map { it.id })
        val savesBefore = rig.persistence.saved.size
        rig.engine.move(testId(2), -1)
        assertEquals(savesBefore, rig.persistence.saved.size)
        assertThrows(CommandException::class.java) { rig.engine.move(testId(1), 0) }
        assertThrows(CommandException::class.java) { rig.engine.move(testId(99), 1) }
    }

    // ---- sélection et mémoire ----

    @Test
    fun selectUnknownIdIsRejected() {
        val rig = Rig()
        assertThrows(CommandException::class.java) { rig.engine.select(testId(1)) }
    }

    @Test
    fun immediatePolicyClosesTheInstanceThatBecameHidden() {
        val rig = Rig()
        rig.engine.setMemoryPolicy(MemoryPolicy.IMMEDIATELY)
        rig.engine.create("A", "claude")
        rig.engine.create("B", "chatgpt")
        val (a, b) = rig.engine.snapshot().accounts
        assertTrue(rig.events.contains("close:" + a.id))
        assertEquals(setOf(b.id), rig.engine.snapshot().openIds)
        assertEquals(PageState.IDLE, rig.engine.snapshot().statuses[a.id]!!.state)
    }

    @Test
    fun fiveMinutePolicyUnloadsAtExactlyFiveMinutes() {
        val rig = Rig()
        rig.engine.setMemoryPolicy(MemoryPolicy.AFTER_5_MIN)
        rig.engine.create("A", "claude")
        val a = rig.engine.snapshot().accounts[0]
        rig.engine.create("B", "chatgpt")
        rig.now += 299_999
        rig.engine.tick()
        assertTrue(a.id in rig.engine.snapshot().openIds)
        rig.now += 1
        rig.engine.tick()
        assertFalse(a.id in rig.engine.snapshot().openIds)
    }

    @Test
    fun aLoadingPageBecomesSlowAfterTwentySeconds() {
        val rig = Rig()
        rig.engine.create("A", "claude")
        val id = rig.engine.snapshot().accounts[0].id
        rig.now += 20_000
        rig.engine.tick()
        assertEquals(PageState.SLOW, rig.engine.snapshot().statuses[id]!!.state)
    }

    // ---- événements de page ----

    @Test
    fun pageEventsDriveTheStatusAndAnErrorSurvivesTheFinishedCallback() {
        val rig = Rig()
        rig.engine.create("A", "claude")
        val id = rig.engine.snapshot().accounts[0].id
        rig.engine.onPageStarted(id, "claude.ai")
        assertEquals(PageState.LOADING, rig.engine.snapshot().statuses[id]!!.state)
        rig.engine.onPageFinished(id, "claude.ai")
        assertEquals(InstanceStatus(PageState.LOADED, "claude.ai"), rig.engine.snapshot().statuses[id])
        rig.engine.onPageError(id, "net::ERR_NAME_NOT_RESOLVED")
        rig.engine.onPageFinished(id, "claude.ai")
        assertEquals(PageState.ERROR, rig.engine.snapshot().statuses[id]!!.state)
        rig.engine.onPageStarted(id, "claude.ai")
        assertEquals(PageState.LOADING, rig.engine.snapshot().statuses[id]!!.state)
    }

    @Test
    fun eventsForUnknownOrClosedInstancesAreIgnored() {
        val rig = Rig()
        rig.engine.create("A", "claude")
        val before = rig.engine.snapshot().revision
        rig.engine.onPageStarted(testId(99), "x")
        rig.engine.onPageFinished(testId(99), "x")
        rig.engine.onPageError(testId(99), "x")
        rig.engine.onRenderGone(testId(99))
        assertEquals(before, rig.engine.snapshot().revision)
    }

    @Test
    fun aRenderProcessCrashClosesTheInstanceAndReloadRecreatesIt() {
        val rig = Rig()
        rig.engine.create("A", "claude")
        val id = rig.engine.snapshot().accounts[0].id
        rig.engine.onRenderGone(id)
        assertTrue(rig.events.contains("close:$id"))
        assertFalse(id in rig.engine.snapshot().openIds)
        assertEquals(PageState.ERROR, rig.engine.snapshot().statuses[id]!!.state)
        rig.engine.reload(id)
        assertEquals(2, rig.events.count { it == "open:$id" })
        assertEquals(PageState.LOADING, rig.engine.snapshot().statuses[id]!!.state)
    }

    // ---- liens collés ----

    @Test
    fun navigateAcceptsProviderLinksAndRefusesForeignOnes() {
        val rig = Rig(AppState(listOf(account(1))))
        rig.engine.navigate(testId(1), "https://claude.ai/chat/abc")
        assertTrue(rig.events.contains("navigate:${testId(1)}:https://claude.ai/chat/abc"))
        assertThrows(CommandException::class.java) { rig.engine.navigate(testId(1), "https://evil.com/") }
        assertThrows(CommandException::class.java) { rig.engine.navigate(testId(1), "http://claude.ai/") }
        assertEquals(1, rig.events.count { it.startsWith("navigate:") })
    }

    // ---- suppression ----

    @Test
    fun removingALoadedProfileRecordsTheIntentFirstThenDefersTheFolderDeletion() {
        val rig = Rig()
        rig.engine.create("A", "claude")
        val id = rig.engine.snapshot().accounts[0].id
        val profile = "acc_$id"
        val start = rig.events.size

        rig.engine.remove(id)

        val tail = rig.events.subList(start, rig.events.size)
        val tombstoneAt = tail.indexOf("tombstone+:$profile")
        val saveAt = tail.indexOf("save")
        assertTrue("l'intention doit précéder l'écriture de l'état", tombstoneAt in 0 until saveAt)
        assertTrue(tail.indexOf("clear:$profile") in 0 until tail.indexOf("delete:$profile"))
        assertEquals(setOf(profile), rig.tombstones.names)
        assertTrue(profile in rig.gate.existing)
        val snapshot = rig.engine.snapshot()
        assertTrue(snapshot.accounts.isEmpty())
        assertEquals(1, snapshot.pendingDeletions)
        assertTrue(snapshot.notice!!.contains("prochain démarrage"))
        assertNull(snapshot.activeId)
        assertTrue(tail.contains("show:null"))
    }

    @Test
    fun removingAnAccountNeverOpenedInThisProcessDeletesItsProfileAtOnce() {
        val rig = Rig(AppState(listOf(account(1)), testId(1)))
        rig.engine.remove(testId(1))
        assertFalse("acc_" + testId(1) in rig.gate.existing)
        assertTrue(rig.tombstones.names.isEmpty())
        assertNull(rig.engine.snapshot().notice)
        assertFalse(rig.events.contains("clear:acc_" + testId(1)))
    }

    @Test
    fun removingTheActiveAccountActivatesItsNeighbour() {
        val rig = Rig(AppState(listOf(account(1), account(2)), testId(1)))
        rig.engine.remove(testId(1))
        val snapshot = rig.engine.snapshot()
        assertEquals(testId(2), snapshot.activeId)
        assertTrue(rig.events.contains("open:" + testId(2)))
        assertEquals(testId(2), rig.persistence.saved.last().activeId)
    }

    // ---- démarrage ----

    @Test
    fun restoreActiveReopensTheActiveInstanceAndIsIdempotent() {
        val rig = Rig(AppState(listOf(account(1), account(2)), testId(2)))
        rig.engine.restoreActive()
        rig.engine.restoreActive()
        assertEquals(1, rig.events.count { it == "open:" + testId(2) })
        assertFalse(rig.events.contains("open:" + testId(1)))
        assertEquals("show:" + testId(2), rig.events.last())
    }

    @Test
    fun restoreActiveWithoutAccountsShowsNothing() {
        val rig = Rig()
        rig.engine.restoreActive()
        assertEquals("show:null", rig.events.last())
    }

    @Test
    fun restoreActiveDoesNotOpenAnythingWithoutIsolation() {
        val rig = Rig(AppState(listOf(account(1)), testId(1)), supported = false)
        rig.engine.restoreActive()
        assertTrue(rig.events.none { it.startsWith("open:") })
        assertFalse(rig.engine.snapshot().isolationSupported)
    }

    // ---- orphelins ----

    @Test
    fun purgeIsRefusedInDegradedMode() {
        val rig = Rig(degraded = true)
        rig.gate.existing.add("acc_" + testId(7))
        assertThrows(CommandException::class.java) { rig.engine.purgeOrphans(listOf(testId(7))) }
        assertTrue("acc_" + testId(7) in rig.gate.existing)
    }

    @Test
    fun purgeDeletesOrphansButNeverARealAccount() {
        val rig = Rig(AppState(listOf(account(1))))
        rig.gate.existing.add("acc_" + testId(7))
        assertEquals(listOf(testId(7)), rig.engine.scanOrphans())
        assertThrows(CommandException::class.java) { rig.engine.purgeOrphans(listOf(testId(1))) }
        rig.engine.purgeOrphans(listOf(testId(7)))
        assertFalse("acc_" + testId(7) in rig.gate.existing)
        assertTrue("acc_" + testId(1) in rig.gate.existing)
        assertTrue(rig.tombstones.names.isEmpty())
    }

    @Test
    fun everyCommandPublishesAnIncreasingRevision() {
        val rig = Rig()
        rig.engine.create("A", "claude")
        rig.engine.rename(rig.engine.snapshot().accounts[0].id, "B")
        val revisions = rig.snapshots.map { it.revision }
        assertTrue(revisions.size >= 2)
        assertEquals(revisions.sorted(), revisions)
        assertEquals(revisions.toSet().size, revisions.size)
        assertNotNull(rig.engine.snapshot())
    }
}
