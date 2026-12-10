package dev.aihub.android.data

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.File

class TombstoneStoreTest {
    @get:Rule
    val folder = TemporaryFolder()

    private fun file() = File(folder.root, "pending-delete.json")

    @Test
    fun intentionsSurviveARestart() {
        val first = TombstoneStore(file())
        first.add("acc_a")
        first.add("acc_b")
        first.add("acc_a")
        assertEquals(setOf("acc_a", "acc_b"), TombstoneStore(file()).all())
    }

    @Test
    fun removalIsPersistedAndRemovingUnknownIsHarmless() {
        val store = TombstoneStore(file())
        store.add("acc_a")
        store.remove("acc_a")
        store.remove("acc_never")
        assertTrue(TombstoneStore(file()).all().isEmpty())
    }

    @Test
    fun aCorruptFileReadsAsEmptyInsteadOfCrashing() {
        file().writeText("[[not json")
        assertTrue(TombstoneStore(file()).all().isEmpty())
    }

    @Test
    fun theReturnedSetIsACopy() {
        val store = TombstoneStore(file())
        store.add("acc_a")
        val snapshot = store.all()
        store.add("acc_b")
        assertEquals(setOf("acc_a"), snapshot)
    }
}
