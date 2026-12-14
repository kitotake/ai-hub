package dev.aihub.android.ui

import android.app.Activity
import android.app.AlertDialog
import android.content.ClipboardManager
import android.content.Context
import android.text.InputFilter
import android.view.View
import android.widget.EditText
import android.widget.FrameLayout
import android.widget.GridLayout
import dev.aihub.android.core.Account
import dev.aihub.android.core.HubEngine
import dev.aihub.android.core.MemoryPolicy
import dev.aihub.android.core.Names
import dev.aihub.android.core.Palette
import dev.aihub.android.core.Provider
import dev.aihub.android.core.Providers

/** Boîtes de dialogue des actions d'instance (ajouter, renommer, couleur, déplacer, supprimer, lien collé, mémoire, orphelins). */
class HubDialogs(
    private val activity: Activity,
    private val engine: HubEngine
) {

    fun addInstance() {
        val providers = Providers.all
        val labels = providers.map { it.name }.toTypedArray()
        AlertDialog.Builder(activity)
            .setTitle("Choisir un fournisseur")
            .setItems(labels) { _, which -> askName(providers[which]) }
            .show()
    }

    /** Ajoute une instance du fournisseur choisi depuis l'accueil, sans repasser par la liste. */
    fun addInstanceFor(provider: Provider) {
        askName(provider)
    }

    fun instanceMenu(account: Account, index: Int, count: Int) {
        val entries = ArrayList<Pair<String, () -> Unit>>()
        entries.add("Renommer" to { rename(account) })
        entries.add("Couleur…" to { pickColor(account) })
        if (index > 0) entries.add("Monter" to { Ui.guard(activity) { engine.move(account.id, -1) } })
        if (index < count - 1) entries.add("Descendre" to { Ui.guard(activity) { engine.move(account.id, 1) } })
        entries.add("Recharger" to { Ui.guard(activity) { engine.reload(account.id) } })
        entries.add("Page d'accueil" to { Ui.guard(activity) { engine.home(account.id) } })
        entries.add("Ouvrir dans le navigateur" to { openInBrowser(account) })
        entries.add("Coller un lien…" to { pasteLink(account) })
        entries.add("Supprimer…" to { askDelete(account) })
        AlertDialog.Builder(activity)
            .setTitle(account.name)
            .setItems(entries.map { it.first }.toTypedArray()) { _, which -> entries[which].second() }
            .show()
    }

    fun memoryPolicy(current: MemoryPolicy) {
        val policies = MemoryPolicy.values()
        val labels = policies.map { StatusText.policyLabel(it) }.toTypedArray()
        AlertDialog.Builder(activity)
            .setTitle("Mémoire des instances cachées")
            .setSingleChoiceItems(labels, policies.indexOf(current)) { dialog, which ->
                dialog.dismiss()
                Ui.guard(activity) { engine.setMemoryPolicy(policies[which]) }
            }
            .setNegativeButton("Annuler", null)
            .show()
    }

    /** Recherche des profils sans compte, puis purge en deux confirmations. */
    fun orphans() {
        val ids = engine.scanOrphans()
        if (ids.isEmpty()) {
            Ui.toast(activity, "Aucun profil orphelin.")
            return
        }
        confirm(
            "${ids.size} profil(s) orphelin(s)",
            "Ces profils de session n'appartiennent à aucune instance. Les purger ?",
            "Continuer"
        ) {
            confirm(
                "Confirmer la purge",
                "Dernière confirmation : ${ids.size} profil(s) seront supprimés définitivement.",
                "Purger"
            ) {
                Ui.guard(activity) { engine.purgeOrphans(ids) }
            }
        }
    }

    private fun askName(provider: Provider) {
        val sameProvider = engine.snapshot().accounts.count { it.provider == provider.id }
        promptText("Nom de l'instance", "${provider.name} ${sameProvider + 1}", Names.MAX_CHARS) { name ->
            Ui.guard(activity) { engine.create(name, provider.id) }
        }
    }

    private fun rename(account: Account) {
        promptText("Renommer l'instance", account.name, Names.MAX_CHARS) { name ->
            Ui.guard(activity) { engine.rename(account.id, name) }
        }
    }

    private fun pickColor(account: Account) {
        val grid = GridLayout(activity)
        grid.columnCount = 4
        val pad = Ui.dp(activity, 12)
        grid.setPadding(pad, pad, pad, pad)
        var dialog: AlertDialog? = null
        for (hue in Palette.SWATCH_HUES) {
            val swatch = View(activity)
            swatch.background = Ui.circle(Ui.hueColor(hue))
            swatch.setOnClickListener {
                dialog?.dismiss()
                Ui.guard(activity) { engine.setColor(account.id, hue) }
            }
            val params = GridLayout.LayoutParams()
            params.width = Ui.dp(activity, 48)
            params.height = Ui.dp(activity, 48)
            params.setMargins(Ui.dp(activity, 8), Ui.dp(activity, 8), Ui.dp(activity, 8), Ui.dp(activity, 8))
            grid.addView(swatch, params)
        }
        dialog = AlertDialog.Builder(activity)
            .setTitle("Couleur")
            .setView(grid)
            .setNegativeButton("Annuler", null)
            .show()
    }

    private fun askDelete(account: Account) {
        confirm(
            "Supprimer « ${account.name} » ?",
            "La session de ce compte (connexion, cookies, stockage) sera effacée de l'appareil. Action définitive.",
            "Supprimer"
        ) {
            Ui.guard(activity) { engine.remove(account.id) }
        }
    }

    private fun openInBrowser(account: Account) {
        val url = Providers.byIdOrDefault(account.provider).homeUrl
        if (!Browser.open(activity, url)) Ui.toast(activity, "Aucun navigateur disponible.")
    }

    fun pasteLink(account: Account) {
        val clipboard = activity.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
        val clip = clipboard.primaryClip
        val copied = if (clip != null && clip.itemCount > 0) clip.getItemAt(0).coerceToText(activity).toString().trim() else ""
        val provider = Providers.byIdOrDefault(account.provider)
        promptText("Lien ${provider.name} (https)", copied, LINK_MAX_CHARS) { url ->
            Ui.guard(activity) { engine.navigate(account.id, url) }
        }
    }

    private fun promptText(title: String, initial: String, maxChars: Int, onOk: (String) -> Unit) {
        val input = EditText(activity)
        input.filters = arrayOf<InputFilter>(InputFilter.LengthFilter(maxChars))
        input.setSingleLine(true)
        input.setText(initial)
        input.setSelection(input.text.length)
        Ui.styleInput(activity, input)
        val box = FrameLayout(activity)
        box.setPadding(Ui.dp(activity, 20), Ui.dp(activity, 8), Ui.dp(activity, 20), 0)
        box.addView(input, FrameLayout.LayoutParams(Ui.MATCH, Ui.WRAP))
        AlertDialog.Builder(activity)
            .setTitle(title)
            .setView(box)
            .setPositiveButton("OK") { _, _ -> onOk(input.text.toString()) }
            .setNegativeButton("Annuler", null)
            .show()
    }

    private fun confirm(title: String, message: String, positive: String, onConfirm: () -> Unit) {
        AlertDialog.Builder(activity)
            .setTitle(title)
            .setMessage(message)
            .setPositiveButton(positive) { _, _ -> onConfirm() }
            .setNegativeButton("Annuler", null)
            .show()
    }

    private companion object {
        const val LINK_MAX_CHARS = 2048
    }
}
