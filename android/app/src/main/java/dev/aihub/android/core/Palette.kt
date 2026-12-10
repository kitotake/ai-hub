package dev.aihub.android.core

/** Teintes (0..359) des avatars. Les nouvelles instances reçoivent la teinte la plus éloignée des existantes. */
object Palette {
    val SWATCH_HUES: List<Int> = listOf(0, 30, 60, 90, 120, 150, 180, 210, 240, 270, 300, 330)
    const val DEFAULT_HUE = 210

    fun normalizeHue(raw: Int): Int = ((raw % 360) + 360) % 360

    fun circularDistance(a: Int, b: Int): Int {
        val d = Math.abs(normalizeHue(a) - normalizeHue(b))
        return Math.min(d, 360 - d)
    }

    fun nextHue(existing: List<Int>): Int {
        if (existing.isEmpty()) return DEFAULT_HUE
        var best = DEFAULT_HUE
        var bestGap = -1
        var candidate = 0
        while (candidate < 360) {
            var gap = 360
            for (hue in existing) gap = Math.min(gap, circularDistance(candidate, hue))
            if (gap > bestGap) {
                bestGap = gap
                best = candidate
            }
            candidate += 5
        }
        return best
    }
}
