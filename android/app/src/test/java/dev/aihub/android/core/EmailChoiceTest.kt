package dev.aihub.android.core

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class EmailChoiceTest {
    @Test
    fun keepsOrdinaryAddresses() {
        assertEquals("prenom.nom@gmail.com", EmailChoice.fromAccountName("prenom.nom@gmail.com"))
        assertEquals("a@b.fr", EmailChoice.fromAccountName("  a@b.fr "))
    }

    @Test
    fun rejectsAccountNamesThatAreNotAddresses() {
        for (name in listOf(null, "", "   ", "Prénom Nom", "+33612345678", "a@b", "@gmail.com", "a@@gmail.com",
            "a@gmail.com@x.fr", "a b@gmail.com", "a@.com", "a@gmail.")) {
            assertNull(name, EmailChoice.fromAccountName(name))
        }
    }
}
