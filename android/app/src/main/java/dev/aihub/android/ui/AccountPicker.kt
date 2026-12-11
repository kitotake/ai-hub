package dev.aihub.android.ui

import android.accounts.AccountManager
import android.app.Activity
import android.app.AlertDialog
import android.content.ActivityNotFoundException
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import dev.aihub.android.core.EmailChoice

/**
 * Connexion Google bloquée : propose de se connecter par e-mail avec une adresse déjà présente sur le téléphone.
 * Le sélecteur de comptes du système ne demande aucune permission : l'app ne reçoit que l'adresse choisie, rien d'autre.
 */
class AccountPicker(private val activity: Activity) {
    private var dialog: AlertDialog? = null

    /** Remplace l'ancien toast : une seule boîte à la fois, même si le site tente plusieurs popups. */
    fun explainGoogleBlocked(onOpenExternal: () -> Unit) {
        if (dialog?.isShowing == true) return
        dialog = AlertDialog.Builder(activity)
            .setTitle("Connexion Google impossible ici")
            .setMessage(
                "Google refuse la connexion dans une appli intégrée.\n\n" +
                    "Connectez-vous plutôt avec votre adresse e-mail : c'est le même compte si l'adresse est la même. " +
                    "« Choisir mon adresse » copie l'adresse de votre choix, à coller dans le champ e-mail du site.\n\n" +
                    "Gemini exige un compte Google : utilisez-le dans le navigateur."
            )
            .setPositiveButton("Choisir mon adresse") { _, _ -> launch() }
            .setNeutralButton("Navigateur") { _, _ -> onOpenExternal() }
            .setNegativeButton("Fermer", null)
            .show()
    }

    fun launch() {
        val intent = AccountManager.newChooseAccountIntent(
            null, null, arrayOf(GOOGLE_ACCOUNT_TYPE),
            "Adresse à utiliser pour la connexion par e-mail", null, null, null
        )
        try {
            activity.startActivityForResult(intent, REQUEST_CODE)
        } catch (e: ActivityNotFoundException) {
            Ui.toast(activity, "Sélecteur de comptes indisponible sur ce téléphone.")
        }
    }

    /** À appeler depuis onActivityResult ; renvoie vrai si le résultat venait du sélecteur. */
    fun handleResult(requestCode: Int, resultCode: Int, data: Intent?): Boolean {
        if (requestCode != REQUEST_CODE) return false
        if (resultCode != Activity.RESULT_OK) return true
        val email = EmailChoice.fromAccountName(data?.getStringExtra(AccountManager.KEY_ACCOUNT_NAME))
        if (email == null) {
            Ui.toast(activity, "Ce compte n'a pas d'adresse e-mail utilisable.")
            return true
        }
        val clipboard = activity.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
        clipboard.setPrimaryClip(ClipData.newPlainText("AI Hub - adresse e-mail", email))
        Ui.toast(activity, "$email copiée. Appuyez longuement sur le champ e-mail du site, puis « Coller ».")
        return true
    }

    companion object {
        const val REQUEST_CODE = 4101
        private const val GOOGLE_ACCOUNT_TYPE = "com.google"
    }
}
