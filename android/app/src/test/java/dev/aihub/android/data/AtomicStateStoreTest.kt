package dev.aihub.android.data

import dev.aihub.android.core.Account
import dev.aihub.android.core.AppState
import dev.aihub.android.core.MemoryPolicy
import dev.aihub.android.core.testId
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.File

class AtomicStateStoreTest {
    @get:Rule
    val folder = TemporaryFolder()

    private var clock = 1_700_000_000_000L
    private val sample = AppState(listOf(Account(testId(1), "Perso", "claude", 210)), testId(1), MemoryPolicy.KEEP_HIDDEN)

    private fun store() = AtomicStateStore(folder.root) { clock }
    private fun stateFile() = File(folder.root, "state.json")

    @Test
    fun missingFileStartsEmptyAndNotDegraded() {
        val start = store().load()
        assertEquals(AppState(), start.state)
        assertFalse(start.degraded)
        assertNull(start.notice)
    }

    @Test
    fun saveThenLoadRoundTrips() {
        assertNull(store().save(sample))
        val start = store().load()
        assertEquals(sample, start.state)
        assertFalse(start.degraded)
    }

    @Test
    fun saveLeavesNoTemporaryFile() {
        store().save(sample)
        assertFalse(File(folder.root, "state.json.tmp").exists())
    }

    @Test
    fun aSuccessfulLoadKeepsABackupCopy() {
        store().save(sample)
        store().load()
        val backup = File(folder.root, "state.json.bak")
        assertTrue(backup.exists())
        assertEquals(stateFile().readText(), backup.readText())
    }

    @Test
    fun aCorruptFileIsRestoredFromTheBackupAndMarkedDegraded() {
        store().save(sample)
        store().load()
        stateFile().writeText("{not json")

        val start = store().load()

        assertEquals(sample, start.state)
        assertTrue(start.degraded)
        assertTrue(start.notice!!.contains("sauvegarde"))
        val corruptCopies = folder.root.listFiles()!!.filter { it.name.startsWith("state.json.corrupt-") }
        assertEquals(1, corruptCopies.size)
        assertEquals("{not json", corruptCopies[0].readText())
    }

    @Test
    fun aCorruptFileWithoutBackupStartsEmptyAndDegradedButKeepsACopy() {
        stateFile().writeText("garbage")
        val start = store().load()
        assertEquals(AppState(), start.state)
        assertTrue(start.degraded)
        assertTrue(folder.root.listFiles()!!.any { it.name.startsWith("state.json.corrupt-") })
    }

    @Test
    fun anUnreadableStateIsNeverOverwritten() {
        assertTrue(stateFile().mkdir())
        val store = store()
        val start = store.load()
        assertTrue(start.degraded)
        assertNotNull(store.save(sample))
        assertTrue(stateFile().isDirectory)
    }

    @Test
    fun invalidEntriesProduceANoticeButTheValidOnesLoad() {
        stateFile().writeText(
            """{"version":1,"accounts":[
                {"id":"${testId(1)}","name":"Ok","provider":"claude","hue":1},
                {"id":"bad","name":"X","provider":"claude","hue":1}]}"""
        )
        val start = store().load()
        assertEquals(1, start.state.accounts.size)
        assertFalse(start.degraded)
        assertTrue(start.notice!!.contains("1"))
    }
}
