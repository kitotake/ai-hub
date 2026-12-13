package dev.aihub.android.ui

import android.app.Activity
import android.app.AlertDialog
import android.widget.CheckBox
import android.widget.LinearLayout
import dev.aihub.android.core.HubPreferences

/**
 * Fenêtre affichée quand on dépasse la dernière instance. Une fois « Ne plus afficher cette page » coché (et validé par l'un
 * des deux boutons), le réglage est enregistré durablement et un balayage au bout de la liste revient à la première instance.
 * Le réglage se réactive dans le menu AI Hub, section Paramètres.
 */
class EndOfListDialog(
    private val activity: Activity,
    private val prefs: HubPreferences,
    private val onCreateInstance: () -> Unit
) {
    private var dialog: AlertDialog? = null

    fun show() {
        if (dialog?.isShowing == true) return
        val box = LinearLayout(activity)
        box.orientation = LinearLayout.VERTICAL
        box.setPadding(Ui.dp(activity, 24), Ui.dp(activity, 8), Ui.dp(activity, 24), 0)
        box.addView(
            Ui.text(activity, "Vous êtes arrivé à la dernière de vos instances. Voulez-vous en créer une nouvelle ?", 15f, Ui.TEXT)
        )
        val never = CheckBox(activity)
        never.text = "Ne plus afficher cette page"
        never.setTextColor(Ui.MUTED)
        box.addView(never, LinearLayout.LayoutParams(Ui.MATCH, Ui.WRAP))
        dialog = AlertDialog.Builder(activity)
            .setTitle("Fin de vos instances")
            .setView(box)
            .setPositiveButton("Créer une nouvelle instance") { _, _ ->
                remember(never.isChecked)
                onCreateInstance()
            }
            .setNegativeButton("Rester ici") { _, _ -> remember(never.isChecked) }
            .show()
    }

    private fun remember(neverShowAgain: Boolean) {
        if (neverShowAgain) prefs.hideEndOfListDialog = true
    }
}
