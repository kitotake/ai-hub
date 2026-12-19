package dev.aihub.android.core.companion

/** Jour de la semaine, du lundi au dimanche (nom JSON dans [wire]). */
enum class Weekday(val wire: String) {
    MON("mon"), TUE("tue"), WED("wed"), THU("thu"), FRI("fri"), SAT("sat"), SUN("sun");

    companion object {
        fun fromWire(value: String): Weekday? = entries.firstOrNull { it.wire == value }
    }
}

/** Exactement [length] chiffres ASCII à partir de [start] (ni signe, ni chiffres d'un autre alphabet). */
private fun digits(text: String, start: Int, length: Int): Int? {
    if (start < 0 || start + length > text.length) return null
    var value = 0
    for (index in start until start + length) {
        val c = text[index]
        if (c !in '0'..'9') return null
        value = value * 10 + (c - '0')
    }
    return value
}

private fun pad(value: Int, width: Int): String = value.toString().padStart(width, '0')

/**
 * Date du calendrier grégorien, valide par construction, ordonnée chronologiquement.
 * Les dates sont « murales » : pas de fuseau, c'est la plateforme qui convertit l'heure courante.
 */
data class CivilDate(val year: Int, val month: Int, val day: Int) : Comparable<CivilDate> {
    init {
        require(isValid(year, month, day)) { "Date inexistante : $year-$month-$day" }
    }

    override fun compareTo(other: CivilDate): Int = when {
        year != other.year -> year.compareTo(other.year)
        month != other.month -> month.compareTo(other.month)
        else -> day.compareTo(other.day)
    }

    /** Algorithme de Sakamoto, identique au Rust ; les tests le comparent à `java.time`. */
    fun weekday(): Weekday {
        val y = if (month < 3) year - 1 else year
        val sundayFirst = Math.floorMod(y + y / 4 - y / 100 + y / 400 + OFFSETS[month - 1] + day, 7)
        return when (sundayFirst) {
            0 -> Weekday.SUN
            1 -> Weekday.MON
            2 -> Weekday.TUE
            3 -> Weekday.WED
            4 -> Weekday.THU
            5 -> Weekday.FRI
            else -> Weekday.SAT
        }
    }

    override fun toString(): String = "${pad(year, 4)}-${pad(month, 2)}-${pad(day, 2)}"

    companion object {
        const val MIN_YEAR = 2000
        const val MAX_YEAR = 2999
        private val OFFSETS = intArrayOf(0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4)

        fun isLeapYear(year: Int): Boolean = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0

        fun daysInMonth(year: Int, month: Int): Int = when (month) {
            1, 3, 5, 7, 8, 10, 12 -> 31
            4, 6, 9, 11 -> 30
            else -> if (isLeapYear(year)) 29 else 28
        }

        fun isValid(year: Int, month: Int, day: Int): Boolean =
            year in MIN_YEAR..MAX_YEAR && month in 1..12 && day in 1..daysInMonth(year, month)

        fun of(year: Int, month: Int, day: Int): CivilDate? =
            if (isValid(year, month, day)) CivilDate(year, month, day) else null

        /** `AAAA-MM-JJ` strict. */
        fun parse(text: String): CivilDate? {
            if (text.length != 10 || text[4] != '-' || text[7] != '-') return null
            val year = digits(text, 0, 4) ?: return null
            val month = digits(text, 5, 2) ?: return null
            val day = digits(text, 8, 2) ?: return null
            return of(year, month, day)
        }
    }
}

/** Heure du jour à la minute, de `00:00` à `23:59`. */
data class TimeOfDay(val minutes: Int) : Comparable<TimeOfDay> {
    init {
        require(minutes in 0 until 1440) { "Heure hors journée : $minutes minutes" }
    }

    override fun compareTo(other: TimeOfDay): Int = minutes.compareTo(other.minutes)

    override fun toString(): String = "${pad(minutes / 60, 2)}:${pad(minutes % 60, 2)}"

    companion object {
        /** `HH:MM` strict (`24:00` et `7:05` sont refusés). */
        fun parse(text: String): TimeOfDay? {
            if (text.length != 5 || text[2] != ':') return null
            val hours = digits(text, 0, 2) ?: return null
            val mins = digits(text, 3, 2) ?: return null
            if (hours > 23 || mins > 59) return null
            return TimeOfDay(hours * 60 + mins)
        }
    }
}

/** Un instant local : date et heure murales, ordonnés chronologiquement. */
data class LocalMoment(val date: CivilDate, val time: TimeOfDay) : Comparable<LocalMoment> {
    override fun compareTo(other: LocalMoment): Int {
        val byDate = date.compareTo(other.date)
        return if (byDate != 0) byDate else time.compareTo(other.time)
    }

    override fun toString(): String = "${date}T${time}"

    companion object {
        /** `AAAA-MM-JJTHH:MM` strict. */
        fun parse(text: String): LocalMoment? {
            if (text.length != 16 || text[10] != 'T') return null
            val date = CivilDate.parse(text.substring(0, 10)) ?: return null
            val time = TimeOfDay.parse(text.substring(11)) ?: return null
            return LocalMoment(date, time)
        }
    }
}
