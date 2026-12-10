package dev.aihub.android.core

/** Nom d'instance : sans caractères de contrôle ni de format Unicode (bidi, largeur nulle), espaces réduits, 40 caractères max. */
object Names {
    const val MAX_CHARS = 40

    fun normalize(raw: String): String {
        val withoutHidden = StringBuilder()
        var i = 0
        while (i < raw.length) {
            val cp = raw.codePointAt(i)
            i += Character.charCount(cp)
            if (!isHidden(cp)) withoutHidden.appendCodePoint(cp)
        }

        val words = ArrayList<String>()
        val word = StringBuilder()
        val text = withoutHidden.toString()
        var j = 0
        while (j < text.length) {
            val cp = text.codePointAt(j)
            j += Character.charCount(cp)
            if (isSpace(cp)) {
                if (word.isNotEmpty()) {
                    words.add(word.toString())
                    word.setLength(0)
                }
            } else {
                word.appendCodePoint(cp)
            }
        }
        if (word.isNotEmpty()) words.add(word.toString())

        val collapsed = words.joinToString(" ")
        if (collapsed.isEmpty()) throw IllegalArgumentException("Le nom ne peut pas être vide.")
        if (collapsed.codePointCount(0, collapsed.length) > MAX_CHARS) {
            throw IllegalArgumentException("Nom trop long ($MAX_CHARS caractères maximum).")
        }
        return collapsed
    }

    private fun isHidden(codePoint: Int): Boolean {
        val type = Character.getType(codePoint)
        return type == Character.CONTROL.toInt() || type == Character.FORMAT.toInt()
    }

    private fun isSpace(codePoint: Int): Boolean =
        Character.isWhitespace(codePoint) || Character.isSpaceChar(codePoint)
}
