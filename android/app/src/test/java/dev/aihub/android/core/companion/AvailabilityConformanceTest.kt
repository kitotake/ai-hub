package dev.aihub.android.core.companion

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** Rejoue `availability-cases.json` et `availability-invalid.json`, les mêmes fichiers que le Rust. */
class AvailabilityConformanceTest {
    private val doc = ContractFixtures.json("availability-cases.json")

    private fun namedAvailabilities(): Map<String, Availability> {
        val availabilities = doc.getJSONObject("availabilities")
        return availabilities.keySet().associateWith { Availability.decode(availabilities.getJSONObject(it)) }
    }

    private fun label(denied: NotifyDenied?): String = denied?.wire() ?: "allowed"

    @Test
    fun everyNamedAvailabilityDecodesValidatesAndEncodesBackToTheFile() {
        val availabilities = doc.getJSONObject("availabilities")
        assertTrue(availabilities.length() >= 6)
        for (name in availabilities.keySet()) {
            val json = availabilities.getJSONObject(name)
            val availability = Availability.decode(json)
            assertNull(name, availability.validate())
            assertTrue("$name : la relecture écrite diffère du fichier", availability.encode().similar(json))
        }
    }

    @Test
    fun decisionsMatchTheContract() {
        val byName = namedAvailabilities()
        val cases = doc.getJSONArray("cases").objects()
        assertTrue(cases.size >= 40)
        for (case in cases) {
            val availability = byName.getValue(case.getString("availability"))
            val now = LocalMoment.parse(case.getString("now"))!!
            val context = "${case.getString("availability")} @ $now"
            assertEquals(context, case.getString("call_gate"), availability.callGate(now).wire())
            assertEquals(
                context, case.getString("reminder"), label(availability.mayNotify(NotificationKind.REMINDER, now)),
            )
            assertEquals(
                context,
                case.getString("encouragement"),
                label(availability.mayNotify(NotificationKind.ENCOURAGEMENT, now)),
            )
        }
    }

    @Test
    fun invalidAvailabilitiesAreRefused() {
        val cases = ContractFixtures.json("availability-invalid.json").getJSONArray("cases").objects()
        assertTrue(cases.size >= 15)
        for (case in cases) {
            val refused = try {
                Availability.decode(case.getJSONObject("input")).validate() != null
            } catch (e: CompanionDecodeException) {
                true
            }
            assertTrue("${case.getString("name")} devrait être refusé", refused)
        }
    }

    @Test
    fun defaultIsOpenAllWeekAndAuthorizesNoNotification() {
        val availability = Availability.default()
        assertNull(availability.validate())
        val now = LocalMoment.parse("2026-12-20T03:00")!!
        assertEquals(CallGate.Open, availability.callGate(now))
        assertEquals(NotifyDenied.NotAuthorized, availability.mayNotify(NotificationKind.REMINDER, now))
    }

    @Test
    fun quietHoursMayCrossMidnight() {
        val night = QuietHours(TimeOfDay.parse("23:00")!!, TimeOfDay.parse("07:00")!!)
        for (inside in listOf("23:00", "00:00", "06:59")) assertTrue(inside, night.contains(TimeOfDay.parse(inside)!!))
        for (outside in listOf("07:00", "12:00", "22:59")) assertTrue(outside, !night.contains(TimeOfDay.parse(outside)!!))
    }

    @Test
    fun reasonsFollowTheDocumentedPriority() {
        // Samedi 2026-12-19 à 03:00 : les quatre raisons s'appliquent ; on les retire une à une.
        fun time(text: String) = TimeOfDay.parse(text)!!
        val now = LocalMoment.parse("2026-12-19T03:00")!!
        var availability = Availability(
            days = setOf(Weekday.MON),
            preferredWindows = listOf(TimeWindow(time("18:00"), time("20:00"))),
            unavailable = listOf(UnavailablePeriod(LocalMoment.parse("2026-12-19T00:00")!!, LocalMoment.parse("2026-12-20T00:00")!!)),
            quietHours = QuietHours(time("23:00"), time("07:00")),
            notifications = NotificationPrefs(),
        )
        assertEquals(Reason.UNAVAILABLE_PERIOD, availability.blockingReason(now))
        availability = availability.copy(unavailable = emptyList())
        assertEquals(Reason.QUIET_HOURS, availability.blockingReason(now))
        availability = availability.copy(quietHours = null)
        assertEquals(Reason.DAY_NOT_AVAILABLE, availability.blockingReason(now))
        availability = availability.copy(days = Weekday.entries.toSet())
        assertEquals(Reason.OUTSIDE_PREFERRED_WINDOWS, availability.blockingReason(now))
        availability = availability.copy(preferredWindows = emptyList())
        assertNull(availability.blockingReason(now))
    }

    @Test
    fun gateWireNamesRoundTrip() {
        for (gate in CallGate.all()) assertEquals(gate, CallGate.fromWire(gate.wire()))
        for (bad in listOf("open:quiet_hours", "needs_override", "needs_override:nope", "")) {
            assertNull(bad, CallGate.fromWire(bad))
        }
    }
}
