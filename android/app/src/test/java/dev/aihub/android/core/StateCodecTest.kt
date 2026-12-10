package dev.aihub.android.core

import org.json.JSONException
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Test

class StateCodecTest {
    private val id1 = testId(1)
    private val id2 = testId(2)

    @Test
    fun roundTrip() {
        val state = AppState(
            listOf(Account(id1, "Perso", "claude", 210), Account(id2, "Travail é", "chatgpt", 30)),
            id2,
            MemoryPolicy.AFTER_15_MIN
        )
        val decoded = StateCodec.decode(StateCodec.encode(state))
        assertEquals(state, decoded.state)
        assertEquals(0, decoded.droppedEntries)
    }

    @Test
    fun invalidEntriesAreDroppedAndCountedNeverAccepted() {
        val json = """
            {"version":1,"activeId":"$id1","memoryPolicy":"BOGUS","accounts":[
              {"id":"$id1","name":"Ok","provider":"claude","hue":725},
              {"id":"NOT-A-VALID-ID","name":"Bad id","provider":"claude","hue":1},
              {"id":"${testId(3)}","name":"\u200B","provider":"claude","hue":1},
              {"id":"${testId(4)}","name":"Unknown provider","provider":"nope","hue":1},
              {"id":"$id1","name":"Duplicate","provider":"claude","hue":1},
              {"id":"${testId(5)}","name":null,"provider":"claude","hue":1},
              "not an object"
            ]}
        """.trimIndent()
        val decoded = StateCodec.decode(json)
        assertEquals(listOf(Account(id1, "Ok", "claude", 5)), decoded.state.accounts)
        assertEquals(6, decoded.droppedEntries)
        assertEquals(MemoryPolicy.KEEP_HIDDEN, decoded.state.memoryPolicy)
        assertEquals(id1, decoded.state.activeId)
    }

    @Test
    fun activeIdMustReferToAKeptAccount() {
        val json = """{"version":1,"activeId":"${testId(9)}","accounts":[{"id":"$id1","name":"A","provider":"claude","hue":1}]}"""
        assertNull(StateCodec.decode(json).state.activeId)
    }

    @Test
    fun negativeHueIsNormalized() {
        val json = """{"version":1,"accounts":[{"id":"$id1","name":"A","provider":"claude","hue":-30}]}"""
        assertEquals(330, StateCodec.decode(json).state.accounts[0].hue)
    }

    @Test
    fun capsTheNumberOfAccounts() {
        val entries = (1..25).joinToString(",") { """{"id":"${testId(it)}","name":"N$it","provider":"claude","hue":1}""" }
        val decoded = StateCodec.decode("""{"version":1,"accounts":[$entries]}""")
        assertEquals(MAX_ACCOUNTS, decoded.state.accounts.size)
        assertEquals(5, decoded.droppedEntries)
    }

    @Test
    fun rejectsUnsupportedOrMalformedDocuments() {
        assertThrows(JSONException::class.java) { StateCodec.decode("garbage") }
        assertThrows(JSONException::class.java) { StateCodec.decode("""{"version":2,"accounts":[]}""") }
        assertThrows(JSONException::class.java) { StateCodec.decode("""{"version":1}""") }
        assertThrows(JSONException::class.java) { StateCodec.decode("") }
    }
}
