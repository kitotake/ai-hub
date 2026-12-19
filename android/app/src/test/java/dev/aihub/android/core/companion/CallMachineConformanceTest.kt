package dev.aihub.android.core.companion

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * Rejoue `call-transitions.json` (le même tableau que le Rust), puis vérifie sur **toutes** les combinaisons
 * que rien ne lance un appel sans événement de l'utilisateur.
 */
class CallMachineConformanceTest {
    private val request = CallEvent.FromUser(UserEvent.REQUEST_CALL)
    private val confirm = CallEvent.FromUser(UserEvent.CONFIRM_OVERRIDE)
    private val connected = CallEvent.FromSystem(SystemEvent.CONNECTED)

    @Test
    fun transitionTableMatchesTheContractAndIsComplete() {
        val rows = ContractFixtures.json("call-transitions.json").getJSONArray("rows").objects()
        val covered = HashSet<Triple<String, String, String>>()
        for (row in rows) {
            val state = CallState.fromWire(row.getString("state"))!!
            val event = CallEvent.fromWire(row.getString("event"))!!
            val gates = if (row.getString("gate") == "any") CallGate.all() else listOf(CallGate.fromWire(row.getString("gate"))!!)
            for (gate in gates) {
                val key = Triple(state.wire(), event.wire(), gate.wire())
                assertTrue("ligne en double : $key", covered.add(key))
                val result = CallMachine.step(state, event, gate)
                when (row.getString("outcome")) {
                    "ignored" -> assertNull(key.toString(), result)
                    "moved" -> {
                        val moved = checkNotNull(result) { "$key devrait bouger" }
                        assertEquals(key.toString(), row.getString("next"), moved.next.wire())
                        assertEquals(key.toString(), row.getString("action"), moved.action.wire())
                        assertEquals(CallAction.fromWire(row.getString("action")), moved.action)
                    }
                    else -> error("outcome inconnu : ${row.getString("outcome")}")
                }
            }
        }

        val states = listOf("idle", "proposed", "needs_override:quiet_hours", "connecting", "in_call")
        val everything = HashSet<Triple<String, String, String>>()
        for (state in states) for (event in CallEvent.all()) for (gate in CallGate.all()) {
            everything.add(Triple(state, event.wire(), gate.wire()))
        }
        assertEquals(everything, covered)
    }

    @Test
    fun invariantsHoldForEveryStateEventAndGate() {
        var checked = 0
        for (state in CallState.all()) for (event in CallEvent.all()) for (gate in CallGate.all()) {
            checked++
            val t = CallMachine.step(state, event, gate) ?: continue
            val context = "${state.wire()} ${event.wire()} ${gate.wire()}"

            // 1. Un appel ne démarre que sur un événement de l'utilisateur, depuis un état d'attente.
            if (t.action == CallAction.Dial) {
                assertTrue(context, event.isFromUser)
                assertTrue(
                    context,
                    state == CallState.Idle || state == CallState.Proposed || state is CallState.NeedsOverride,
                )
            }
            // 2. On n'entre dans « Connecting » que par un appel déclenché (et réciproquement).
            assertEquals(context, t.next == CallState.Connecting, t.action == CallAction.Dial)
            // 3. On n'entre dans « InCall » que depuis « Connecting », sur le signal de connexion.
            if (t.next == CallState.InCall) {
                assertEquals(context, CallState.Connecting, state)
                assertEquals(context, connected, event)
            }
            // 4. L'assistante ne fait que proposer, depuis le repos et dans les disponibilités.
            if (event is CallEvent.FromAssistant) {
                assertEquals(context, CallState.Idle, state)
                assertEquals(context, CallGate.Open, gate)
                assertEquals(context, CallState.Proposed, t.next)
                assertEquals(context, CallAction.Nothing, t.action)
            }
            // 5. Un signal système ne démarre rien et ne contourne aucune confirmation.
            if (event is CallEvent.FromSystem) {
                assertNotEquals(context, CallAction.Dial, t.action)
                assertNotEquals(context, CallState.Connecting, t.next)
            }
            // 6. Hors disponibilité, la demande ne lance rien : elle réclame une confirmation.
            if (event == request) {
                when (gate) {
                    CallGate.Open -> assertEquals(context, CallAction.Dial, t.action)
                    is CallGate.NeedsOverride -> {
                        assertEquals(context, CallState.NeedsOverride(gate.reason), t.next)
                        assertEquals(context, CallAction.Nothing, t.action)
                    }
                }
            }
            // 7. La confirmation n'a d'effet que si elle répond à un avertissement.
            if (event == confirm) assertTrue(context, state is CallState.NeedsOverride)
        }
        assertEquals(8 * 8 * 5, checked)
    }

    @Test
    fun withoutTheUserNothingEverGetsPastAProposal() {
        val nonUser = CallEvent.all().filter { !it.isFromUser }
        val reached = reachable(nonUser)
        assertEquals(setOf("idle", "proposed"), reached)
    }

    @Test
    fun everyStateIsReachableFromIdle() {
        assertEquals(CallState.all().map { it.wire() }.toSet(), reachable(CallEvent.all()))
    }

    @Test
    fun aDroppedCallIsNeverRedialledAutomatically() {
        val (state, action) = CallMachine.step(CallState.InCall, CallEvent.FromSystem(SystemEvent.CONNECTION_LOST), CallGate.Open)!!
        assertEquals(CallState.Idle, state)
        assertEquals(CallAction.Teardown(EndReason.CONNECTION_LOST), action)
        for (event in CallEvent.all()) {
            val next = CallMachine.step(state, event, CallGate.Open)
            // Depuis le repos, seule une demande de l'utilisateur ou une proposition (disponible) fait bouger.
            if (next != null) assertTrue(event.wire(), event == request || event is CallEvent.FromAssistant)
        }
    }

    @Test
    fun wireNamesRoundTrip() {
        for (state in CallState.all()) assertEquals(state, CallState.fromWire(state.wire()))
        for (event in CallEvent.all()) assertEquals(event, CallEvent.fromWire(event.wire()))
        val actions = listOf(CallAction.Nothing, CallAction.Dial) + EndReason.entries.map { CallAction.Teardown(it) }
        for (action in actions) assertEquals(action, CallAction.fromWire(action.wire()))
        assertNull(CallEvent.fromWire("user.propose_call"))
        assertNull(CallEvent.fromWire("request_call"))
        assertNull(CallState.fromWire("needs_override"))
        assertNull(CallAction.fromWire("teardown"))
    }

    private fun reachable(events: List<CallEvent>): Set<String> {
        val seen = mutableSetOf(CallState.Idle.wire())
        val frontier = ArrayDeque(listOf<CallState>(CallState.Idle))
        while (frontier.isNotEmpty()) {
            val state = frontier.removeLast()
            for (event in events) for (gate in CallGate.all()) {
                val next = CallMachine.step(state, event, gate)?.next ?: state
                if (seen.add(next.wire())) frontier.add(next)
            }
        }
        return seen
    }
}
