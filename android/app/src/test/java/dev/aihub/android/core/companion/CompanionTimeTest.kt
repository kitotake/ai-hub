package dev.aihub.android.core.companion

import java.time.LocalDate
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class CompanionTimeTest {
    @Test
    fun weekdayMatchesJavaTimeForEveryDayFrom2000To2999() {
        var date = LocalDate.of(CivilDate.MIN_YEAR, 1, 1)
        val last = LocalDate.of(CivilDate.MAX_YEAR, 12, 31)
        var days = 0
        while (!date.isAfter(last)) {
            val mine = CivilDate(date.year, date.monthValue, date.dayOfMonth)
            assertEquals(date.toString(), date.dayOfWeek.value - 1, mine.weekday().ordinal)
            date = date.plusDays(1)
            days++
        }
        assertTrue(days > 365_000)
    }

    @Test
    fun existenceOfADateMatchesJavaTime() {
        for (year in listOf(2000, 2024, 2026, 2028, 2100, 2400, 2999)) {
            for (month in 0..13) {
                for (day in 0..32) {
                    val reference = month in 1..12 && day >= 1 &&
                        day <= LocalDate.of(year, month, 1).lengthOfMonth()
                    assertEquals("$year-$month-$day", reference, CivilDate.isValid(year, month, day))
                }
            }
        }
        assertEquals(false, CivilDate.isValid(1999, 12, 31))
        assertEquals(false, CivilDate.isValid(3000, 1, 1))
    }

    @Test
    fun anInvalidDateCannotBeBuilt() {
        val refused = try {
            CivilDate(2026, 2, 29)
            false
        } catch (e: IllegalArgumentException) {
            true
        }
        assertTrue(refused)
    }

    @Test
    fun parsingIsStrict() {
        assertEquals(CivilDate(2026, 12, 18), CivilDate.parse("2026-12-18"))
        for (bad in listOf("2026-1-01", "2026/12/18", "2026-12-18 ", "2026-02-30", "26-12-18", "+026-12-18", "2026-12-1é", "")) {
            assertNull(bad, CivilDate.parse(bad))
        }
        assertEquals(0, TimeOfDay.parse("00:00")?.minutes)
        assertEquals(1439, TimeOfDay.parse("23:59")?.minutes)
        for (bad in listOf("24:00", "7:05", "07:5", "07-05", "07:60", "٠٧:٠٥", "07:05 ", "")) {
            assertNull(bad, TimeOfDay.parse(bad))
        }
        assertEquals("2026-12-18T19:30", LocalMoment.parse("2026-12-18T19:30").toString())
        for (bad in listOf("2026-12-18 19:30", "2026-12-18T24:00", "2026-12-18T19:30:00", "2026-12-18t19:30")) {
            assertNull(bad, LocalMoment.parse(bad))
        }
    }

    @Test
    fun momentsAreOrderedChronologically() {
        val a = LocalMoment.parse("2026-12-31T23:59")!!
        val b = LocalMoment.parse("2027-01-01T00:00")!!
        val c = LocalMoment.parse("2027-01-01T00:01")!!
        assertTrue(a < b && b < c)
    }

    @Test
    fun knownWeekdays() {
        assertEquals(Weekday.FRI, CivilDate(2026, 12, 18).weekday())
        assertEquals(Weekday.SAT, CivilDate(2000, 1, 1).weekday())
        assertEquals(Weekday.TUE, CivilDate(2028, 2, 29).weekday())
    }
}
