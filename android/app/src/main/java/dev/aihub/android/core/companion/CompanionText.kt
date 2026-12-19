package dev.aihub.android.core.companion

/**
 * Nettoyage du texte saisi (nom, surnoms, centres d'intérêt…). Miroir de `ai-companion-core::text`,
 * vérifié par `contract/companion/text-cases.json`.
 *
 * Les listes sont explicites : on ne s'appuie ni sur `Character.isWhitespace` ni sur les catégories Unicode
 * du JDK, qui diffèrent de Rust (par exemple U+001C à U+001F, U+0085) et changent d'une version à l'autre.
 */
object CompanionText {
    /** Séparateurs : deviennent une espace, les suites sont réduites. */
    private fun isSpace(cp: Int): Boolean = when (cp) {
        in 0x09..0x0D, 0x20, 0xA0, 0x1680, in 0x2000..0x200A, 0x2028, 0x2029, 0x202F, 0x205F, 0x3000 -> true
        else -> false
    }

    private fun isControl(cp: Int): Boolean = cp in 0x00..0x1F || cp in 0x7F..0x9F

    /** Invisibles et spoofing bidi ; U+200C et U+200D restent permis (écritures et emojis composés). */
    private fun isHiddenFormat(cp: Int): Boolean = when (cp) {
        0xAD, 0x61C, 0x200B, 0x200E, 0x200F, in 0x202A..0x202E, in 0x2060..0x206F,
        0xFEFF, in 0xFFF9..0xFFFB, 0xE0001, in 0xE0020..0xE007F -> true
        else -> false
    }

    /** Séparateurs réduits à une espace, autres contrôles et invisibles supprimés sans laisser d'espace. */
    fun clean(raw: String): String {
        val out = StringBuilder(raw.length)
        var pendingSpace = false
        var index = 0
        while (index < raw.length) {
            val cp = raw.codePointAt(index)
            index += Character.charCount(cp)
            if (isSpace(cp)) {
                pendingSpace = true
                continue
            }
            if (isControl(cp) || isHiddenFormat(cp)) continue
            if (pendingSpace && out.isNotEmpty()) out.append(' ')
            pendingSpace = false
            out.appendCodePoint(cp)
        }
        return out.toString()
    }

    /** Longueur en points de code (pas en unités UTF-16 : un emoji compte pour 1). */
    fun length(text: String): Int = text.codePointCount(0, text.length)

    /** Texte nettoyé de 1 à [maxChars] caractères, sinon `null`. */
    fun bounded(raw: String, maxChars: Int): String? {
        val text = clean(raw)
        return if (length(text) in 1..maxChars) text else null
    }
}
