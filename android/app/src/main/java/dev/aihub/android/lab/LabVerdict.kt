package dev.aihub.android.lab

/** Ce qu'une sonde a lu dans un profil (chaque valeur : le jeton, null si absent, ou "ERR:..." si le stockage a échoué). */
data class ProbeRead(
    val origin: String?,
    val cookie: String?,
    val localStorage: String?,
    val indexedDb: String?,
    val cacheStorage: String?
) {
    fun stores(): List<Pair<String, String?>> = listOf(
        "cookie" to cookie,
        "localStorage" to localStorage,
        "IndexedDB" to indexedDb,
        "CacheStorage" to cacheStorage
    )

    companion object {
        fun failed(reason: String): ProbeRead {
            val text = "ERR:$reason"
            return ProbeRead(null, text, text, text, text)
        }
    }
}

data class Check(val label: String, val passed: Boolean, val detail: String)

/** Verdicts purs des tests du laboratoire (testés sur JVM ; les lectures viennent des vrais profils sur le téléphone). */
object LabVerdict {

    fun isolation(
        readA: ProbeRead,
        readB: ProbeRead,
        readDefault: ProbeRead?,
        tokenA: String,
        tokenB: String
    ): List<Check> {
        val checks = ArrayList<Check>()
        val a = readA.stores()
        val b = readB.stores()
        for (i in a.indices) {
            val store = a[i].first
            val valueA = a[i].second
            val valueB = b[i].second
            checks.add(Check("$store : le profil A retrouve son jeton", valueA == tokenA, "A=$valueA"))
            checks.add(Check("$store : le profil B retrouve son jeton", valueB == tokenB, "B=$valueB"))
            checks.add(Check("$store : A ne voit pas le jeton de B", valueA != tokenB, "A=$valueA"))
            checks.add(Check("$store : B ne voit pas le jeton de A", valueB != tokenA, "B=$valueB"))
        }
        if (readDefault != null) {
            for ((store, value) in readDefault.stores()) {
                val clean = value != tokenA && value != tokenB
                checks.add(Check("$store : le profil Default ne voit aucun jeton", clean, "Default=$value"))
            }
        }
        return checks
    }

    fun persistence(readA: ProbeRead, readB: ProbeRead, tokenA: String, tokenB: String): List<Check> {
        val checks = ArrayList<Check>()
        val a = readA.stores()
        val b = readB.stores()
        for (i in a.indices) {
            val store = a[i].first
            checks.add(Check("$store : A a conservé son jeton", a[i].second == tokenA, "A=${a[i].second}"))
            checks.add(Check("$store : B a conservé son jeton", b[i].second == tokenB, "B=${b[i].second}"))
        }
        return checks
    }

    /** Après effacement des données d'un profil, plus aucun stockage ne doit contenir le jeton. */
    fun cleared(read: ProbeRead, token: String): List<Check> =
        read.stores().map { (store, value) -> Check("$store : jeton effacé", value != token, "valeur=$value") }

    fun summary(checks: List<Check>): String {
        val failed = checks.count { !it.passed }
        return if (failed == 0) "PASS (${checks.size}/${checks.size})" else "FAIL ($failed échec(s) sur ${checks.size})"
    }
}
