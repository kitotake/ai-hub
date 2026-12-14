package dev.aihub.android.ui

import android.content.Context
import android.graphics.Canvas
import android.graphics.Paint
import android.view.View

/**
 * Logo AI Hub dessiné dans l'accent orange brûlé : un centre relié à trois satellites, avec exactement la géométrie de l'icône
 * du lanceur (`ic_launcher_foreground`, repère de 108 unités). L'icône d'origine n'est pas modifiée : cette vue ne fait que
 * la reprendre dans les couleurs de l'interface (version compacte dans la barre du haut, grande version dans le menu AI Hub).
 */
class LogoView(context: Context, color: Int = Ui.ORANGE) : View(context) {
    private val lines = Paint(Paint.ANTI_ALIAS_FLAG)
    private val dots = Paint(Paint.ANTI_ALIAS_FLAG)

    init {
        lines.style = Paint.Style.STROKE
        lines.strokeCap = Paint.Cap.ROUND
        lines.strokeWidth = 3f
        lines.color = color
        dots.style = Paint.Style.FILL
        dots.color = color
        contentDescription = "Logo AI Hub"
    }

    override fun onDraw(canvas: Canvas) {
        val scale = minOf(width, height).toFloat() / FRAME
        canvas.save()
        canvas.translate(width / 2f - CENTER_X * scale, height / 2f - CENTER_Y * scale)
        canvas.scale(scale, scale)
        canvas.drawLine(54f, 54f, 54f, 31f, lines)
        canvas.drawLine(54f, 54f, 34f, 66f, lines)
        canvas.drawLine(54f, 54f, 74f, 66f, lines)
        canvas.drawCircle(54f, 54f, 9f, dots)
        canvas.drawCircle(54f, 31f, 6f, dots)
        canvas.drawCircle(34f, 66f, 6f, dots)
        canvas.drawCircle(74f, 66f, 6f, dots)
        canvas.restore()
    }

    private companion object {
        // Le motif occupe x 28..80 et y 25..72 : on le centre dans un cadre carré de 58 unités.
        const val FRAME = 58f
        const val CENTER_X = 54f
        const val CENTER_Y = 48.5f
    }
}
