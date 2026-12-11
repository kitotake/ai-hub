package dev.aihub.android.ui

import android.app.Activity
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.graphics.Typeface
import android.view.View
import android.widget.FrameLayout
import android.widget.GridLayout
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import dev.aihub.android.data.TombstoneStore
import dev.aihub.android.lab.LabController
import dev.aihub.android.lab.LabDeletion
import dev.aihub.android.lab.LabLog
import dev.aihub.android.lab.LabReport
import dev.aihub.android.profiles.WebKitProfileGate
import java.io.File

/** Écran du laboratoire : environnement, isolation, persistance, suppression de profils. Le journal survit au redémarrage. */
class LabOverlay(
    private val activity: Activity,
    private val gate: WebKitProfileGate,
    private val tombstones: TombstoneStore,
    private val log: LabLog,
    filesDir: File,
    private val onQuit: () -> Unit
) {
    val view = FrameLayout(activity)
    private val logView = TextView(activity)
    private val logScroll = ScrollView(activity)
    private val probes = FrameLayout(activity)
    private val controller = LabController(activity, probes, gate, log, File(filesDir, "lab-expect.json"))
    private val deletion = LabDeletion(activity, probes, gate, tombstones, log)

    init {
        view.setBackgroundColor(Ui.BG)
        view.isClickable = true
        view.visibility = View.GONE
        view.addView(buildContent(), FrameLayout.LayoutParams(Ui.MATCH, Ui.MATCH))
        view.addView(probes, FrameLayout.LayoutParams(1, 1))
        log.onLine = { line -> appendLine(line) }
    }

    fun show() {
        view.visibility = View.VISIBLE
        logView.text = log.readAll()
        scrollToEnd()
    }

    fun hide() {
        view.visibility = View.GONE
    }

    fun isShown(): Boolean = view.visibility == View.VISIBLE

    private fun buildContent(): View {
        val pad = Ui.dp(activity, 12)
        val column = LinearLayout(activity)
        column.orientation = LinearLayout.VERTICAL
        column.setPadding(pad, pad, pad, pad)

        val header = LinearLayout(activity)
        header.orientation = LinearLayout.HORIZONTAL
        header.addView(Ui.text(activity, "Laboratoire d'isolation", 20f, Ui.TEXT, bold = true), LinearLayout.LayoutParams(0, Ui.WRAP, 1f))
        header.addView(Ui.closeButton(activity, "Fermer") { hide() })
        column.addView(header)

        val grid = GridLayout(activity)
        grid.columnCount = 2
        addButton(grid, "Environnement") { appendBlock(LabReport.environment(activity, gate, tombstones)) }
        addButton(grid, "Étape 1 · isolation") { controller.runIsolation() }
        addButton(grid, "Étape 2 · persistance") { controller.runPersistence() }
        addButton(grid, "D1 · suppression à chaud") { deletion.runImmediate() }
        addButton(grid, "D2 · suppression différée") { deletion.runDeferred() }
        addButton(grid, "Quitter complètement") { onQuit() }
        addButton(grid, "Copier le journal") { copyLog() }
        addButton(grid, "Effacer le journal") {
            log.clear()
            logView.text = ""
        }
        column.addView(grid, LinearLayout.LayoutParams(Ui.MATCH, Ui.WRAP))

        logView.typeface = Typeface.MONOSPACE
        logView.textSize = 11f
        logView.setTextColor(Ui.TEXT)
        logView.setTextIsSelectable(true)
        logScroll.addView(logView, FrameLayout.LayoutParams(Ui.MATCH, Ui.WRAP))
        val params = LinearLayout.LayoutParams(Ui.MATCH, 0, 1f)
        params.topMargin = Ui.dp(activity, 8)
        column.addView(logScroll, params)
        return column
    }

    private fun addButton(grid: GridLayout, label: String, onClick: () -> Unit) {
        val button = Ui.button(activity, label, onClick)
        val params = GridLayout.LayoutParams()
        params.width = 0
        params.height = Ui.WRAP
        params.columnSpec = GridLayout.spec(GridLayout.UNDEFINED, 1f)
        val margin = Ui.dp(activity, 4)
        params.setMargins(margin, margin, margin, margin)
        grid.addView(button, params)
    }

    private fun appendBlock(text: String) {
        for (line in text.split("\n")) log.line(line)
    }

    private fun appendLine(line: String) {
        logView.append(line + "\n")
        scrollToEnd()
    }

    private fun scrollToEnd() {
        logScroll.post { logScroll.fullScroll(View.FOCUS_DOWN) }
    }

    private fun copyLog() {
        val clipboard = activity.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
        clipboard.setPrimaryClip(ClipData.newPlainText("AI Hub - journal du laboratoire", log.readAll()))
        Ui.toast(activity, "Journal copié.")
    }
}
