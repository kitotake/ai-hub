package dev.aihub.android.lab

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class LabVerdictTest {
    private val tokenA = "Aaaaa1111"
    private val tokenB = "Bbbbb2222"

    private fun read(token: String?) = ProbeRead("https://appassets.androidplatform.net", token, token, token, token)

    @Test
    fun isolationPassesWhenEachProfileSeesOnlyItsOwnToken() {
        val checks = LabVerdict.isolation(read(tokenA), read(tokenB), read(null), tokenA, tokenB)
        assertTrue(checks.all { it.passed })
        assertEquals(4 * 4 + 4, checks.size)
        assertEquals("PASS (20/20)", LabVerdict.summary(checks))
    }

    @Test
    fun aLeakFromBIntoAIsDetected() {
        val leaking = ProbeRead(null, tokenB, tokenA, tokenA, tokenA)
        val checks = LabVerdict.isolation(leaking, read(tokenB), read(null), tokenA, tokenB)
        val failed = checks.filter { !it.passed }.map { it.label }
        assertTrue(failed.contains("cookie : le profil A retrouve son jeton"))
        assertTrue(failed.contains("cookie : A ne voit pas le jeton de B"))
        assertTrue(LabVerdict.summary(checks).startsWith("FAIL"))
    }

    @Test
    fun aSharedStorageSeenByBothProfilesFails() {
        val shared = read(tokenA)
        val checks = LabVerdict.isolation(shared, shared, null, tokenA, tokenB)
        assertFalse(checks.all { it.passed })
        assertTrue(checks.any { !it.passed && it.label.contains("B ne voit pas le jeton de A") })
    }

    @Test
    fun aStorageErrorIsAFailureNotASilentPass() {
        val broken = ProbeRead(null, tokenB, tokenB, "ERR:boom", tokenB)
        val checks = LabVerdict.isolation(read(tokenA), broken, null, tokenA, tokenB)
        assertTrue(checks.any { !it.passed && it.label == "IndexedDB : le profil B retrouve son jeton" })
    }

    @Test
    fun theDefaultProfileMustStayClean() {
        val checks = LabVerdict.isolation(read(tokenA), read(tokenB), read(tokenA), tokenA, tokenB)
        assertEquals(4, checks.count { !it.passed && it.label.contains("Default") })
    }

    @Test
    fun persistenceComparesAgainstTheTokensWrittenBeforeTheRestart() {
        assertTrue(LabVerdict.persistence(read(tokenA), read(tokenB), tokenA, tokenB).all { it.passed })
        val lost = LabVerdict.persistence(read(null), read(tokenB), tokenA, tokenB)
        assertEquals(4, lost.count { !it.passed })
    }

    @Test
    fun clearedRequiresTheTokenToBeGoneEverywhere() {
        assertTrue(LabVerdict.cleared(read(null), "D1").all { it.passed })
        assertEquals(4, LabVerdict.cleared(read("D1"), "D1").count { !it.passed })
    }

    @Test
    fun failedReadMarksEveryStoreAsError() {
        val failed = ProbeRead.failed("délai")
        assertTrue(failed.stores().all { it.second == "ERR:délai" })
    }
}
