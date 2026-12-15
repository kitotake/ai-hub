package dev.aihub.android.core

/**
 * Palette officielle « OLED black × burnt orange × dark copper » : seule source des couleurs du thème de l'appli.
 * (À ne pas confondre avec [Palette], qui range les teintes au choix des instances.)
 * `ui/Ui.kt` la reprend telle quelle ; `res/values/colors.xml` en recopie les valeurs utilisées par le thème Android
 * (`ThemePaletteTest` vérifie que les deux restent identiques). Kotlin pur, sans Android : testable sur JVM.
 */
object ThemePalette {
    val BG: Int = 0xFF080706.toInt()
    val BG_ALT: Int = 0xFF100D0A.toInt()
    val CARD: Int = 0xFF17110D.toInt()
    val ELEVATED: Int = 0xFF21160F.toInt()

    /** Orange brûlé : accent principal (texte blanc dessus à 5,2:1). */
    val BURNT: Int = 0xFFB84A08.toInt()

    /** Orange cuivre : détails décoratifs et séparations (trop sombre pour du texte ou un état à lui seul). */
    val COPPER: Int = 0xFF8C3B16.toInt()

    /** Ambre sombre : éléments secondaires et états actifs (6,2:1 sur [BG]). */
    val AMBER: Int = 0xFFD47720.toInt()
    val TEXT: Int = 0xFFF2ECE5.toInt()
    val TEXT_MUTED: Int = 0xFFA69A90.toInt()
    val BORDER: Int = 0xFF382419.toInt()
    val SUCCESS: Int = 0xFF39966A.toInt()
    val ERROR: Int = 0xFFCF554B.toInt()

    // Dérivées : fonds de bandeaux et bouton « Fermer ». L'erreur et l'ambre officiels y seraient trop clairs pour du texte blanc.
    val ERROR_CONTAINER: Int = 0xFF622A25.toInt()
    val WARNING_CONTAINER: Int = 0xFF5A3410.toInt()

    /** Bouton « Fermer » : plus profond que [ERROR], dont le texte blanc ne ferait que 4,1:1. */
    val CLOSE_RED: Int = 0xFFC62828.toInt()
    val WHITE: Int = 0xFFFFFFFF.toInt()

    /** Assombrit une couleur opaque : `factor` 0,85 = 15 % plus sombre (état pressé des boutons). */
    fun darken(color: Int, factor: Float): Int {
        val r = (((color shr 16) and 0xFF) * factor).toInt()
        val g = (((color shr 8) and 0xFF) * factor).toInt()
        val b = ((color and 0xFF) * factor).toInt()
        return (0xFF shl 24) or (r shl 16) or (g shl 8) or b
    }
}
