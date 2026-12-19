package dev.aihub.android.core.companion

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** Rejoue `profiles.json`, le même fichier que le Rust. */
class CompanionProfileConformanceTest {
    private val doc = ContractFixtures.json("profiles.json")

    @Test
    fun allowedRelationshipsAndAffectionCapsMatchTheContract() {
        val allowed = doc.getJSONObject("allowed_relationships")
        for (age in allowed.keySet()) {
            val expected = allowed.getJSONArray(age).strings()
            assertEquals(age, expected, Relationship.allowedFor(AgeStatus.fromWire(age)!!).map { it.wire })
        }
        assertEquals(AgeStatus.entries.map { it.wire }.toSet(), allowed.keySet())

        val caps = doc.getJSONObject("affection_cap")
        for (age in caps.keySet()) {
            assertEquals(age, caps.getString(age), AffectionLevel.capFor(AgeStatus.fromWire(age)!!).wire)
        }
    }

    @Test
    fun everyCaseMatchesTheContract() {
        val cases = doc.getJSONArray("cases").objects()
        assertTrue(cases.size >= 50)
        for (case in cases) {
            val name = case.getString("name")
            val age = AgeStatus.fromWire(case.getString("age"))!!
            val expect = case.getJSONObject("expect")

            var normalized: org.json.JSONObject? = null
            val error: String? = try {
                when (val result = CompanionProfile.decode(case.getJSONObject("input")).normalize(age)) {
                    is Normalized.Ok -> {
                        normalized = result.profile.encode()
                        null
                    }
                    is Normalized.Refused -> result.error.wire
                }
            } catch (e: CompanionDecodeException) {
                "decode"
            }

            if (expect.has("ok")) {
                assertEquals("$name : refusé à tort", null, error)
                val wanted = expect.getJSONObject("ok")
                assertTrue("$name : $normalized ≠ $wanted", normalized!!.similar(wanted))
            } else {
                assertEquals(name, expect.getString("error"), error)
            }
        }
    }

    @Test
    fun aNormalizedProfileIsAFixedPointOfNormalization() {
        val input = doc.getJSONArray("cases").objects().first { it.getString("name") == "texts_are_cleaned" }
        val age = AgeStatus.ADULT
        val once = (CompanionProfile.decode(input.getJSONObject("input")).normalize(age) as Normalized.Ok).profile
        val twice = (once.normalize(age) as Normalized.Ok).profile
        assertEquals(once, twice)
    }
}
