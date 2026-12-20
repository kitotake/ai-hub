package dev.aihub.android.core.companion

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class CompanionTextTest {
    @Test
    fun contractCases() {
        val cases = ContractFixtures.json("text-cases.json").getJSONArray("cases").objects()
        assertTrue(cases.size >= 20)
        for (case in cases) {
            val input = case.getString("input")
            assertEquals("entrée : ${input.map { it.code }}", case.getString("output"), CompanionText.clean(input))
        }
    }

    @Test
    fun lengthCountsCodePointsNotUtf16Units() {
        assertEquals(2, CompanionText.length("é😀"))
        assertEquals(40, CompanionText.length("😀".repeat(40)))
        assertEquals("😀".repeat(40), CompanionText.bounded("😀".repeat(40), 40))
        assertEquals(null, CompanionText.bounded("😀".repeat(41), 40))
    }

    @Test
    fun boundedRefusesWhatIsEmptyOnceCleaned() {
        assertEquals(null, CompanionText.bounded("  \u200B ", 10))
        assertEquals("a b", CompanionText.bounded(" a\u00A0 b ", 10))
    }

    @Test
    fun theRuleDoesNotDependOnTheJdkWhitespaceTables() {
        // Java considère U+001F comme une espace et U+0085 comme un simple contrôle ; la règle commune
        // supprime les deux sans laisser d'espace (cf. text-cases.json).
        assertEquals("xy", CompanionText.clean("x\u001Fy"))
        assertEquals("xy", CompanionText.clean("x\u0085y"))
    }
}
