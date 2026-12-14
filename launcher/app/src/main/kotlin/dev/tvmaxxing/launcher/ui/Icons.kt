package dev.tvmaxxing.launcher.ui

import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RectF
import kotlin.math.cos
import kotlin.math.sin

/**
 * Line icons drawn for the project (docs/design.md §12): round caps, 1.8–2.2 dp strokes, on a
 * 24-unit grid scaled to the requested size. Paths are built once.
 */
class Icons(private val dp: Float) {
    enum class Kind { MIC, GEAR, SUN, MOON, DOWN, LEFT, RIGHT, STAR, PLUS }

    private val line = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeCap = Paint.Cap.ROUND
        strokeJoin = Paint.Join.ROUND
    }
    private val solid = Paint(Paint.ANTI_ALIAS_FLAG)
    private val oval = RectF() // used by build(): must exist before paths
    private val paths = Kind.entries.associateWith { build(it) }

    /** Draws [kind] in a [sizeDp] square whose top-left corner is at ([x], [y]) px. */
    fun draw(c: Canvas, kind: Kind, x: Float, y: Float, sizeDp: Float, color: Int) {
        val unit = sizeDp * dp / 24f
        c.save()
        c.translate(x, y)
        c.scale(unit, unit)
        line.color = color
        line.strokeWidth = (if (kind == Kind.GEAR) 1.8f else 2.1f) * 24f / sizeDp
        if (kind == Kind.STAR) {
            solid.color = color
            c.drawPath(paths.getValue(kind), solid)
        } else {
            c.drawPath(paths.getValue(kind), line)
        }
        c.restore()
    }

    private fun build(kind: Kind): Path = Path().apply {
        when (kind) {
            Kind.MIC -> {
                addRoundRect(RectF(9f, 2f, 15f, 15f), 3f, 3f, Path.Direction.CW)
                oval.set(5f, 3f, 19f, 17f)
                arcTo(oval, 0f, 180f, true)
                moveTo(12f, 17f); lineTo(12f, 21.5f)
                moveTo(8.5f, 21.5f); lineTo(15.5f, 21.5f)
            }
            Kind.GEAR -> {
                // A cog: eight square teeth on a ring, and the hole in the middle.
                addCircle(12f, 12f, 3f, Path.Direction.CW)
                val teeth = 8
                for (i in 0 until teeth * 4) {
                    val tooth = i % 4 == 1 || i % 4 == 2
                    val r = if (tooth) 10f else 7.6f
                    val a = Math.toRadians(i * 360.0 / (teeth * 4) - 360.0 / (teeth * 8))
                    val px = 12f + r * cos(a).toFloat()
                    val py = 12f + r * sin(a).toFloat()
                    if (i == 0) moveTo(px, py) else lineTo(px, py)
                }
                close()
            }
            Kind.SUN -> {
                addCircle(12f, 12f, 4.5f, Path.Direction.CW)
                for (i in 0 until 8) {
                    val a = Math.toRadians(i * 45.0)
                    moveTo(12f + 8f * cos(a).toFloat(), 12f + 8f * sin(a).toFloat())
                    lineTo(12f + 10.5f * cos(a).toFloat(), 12f + 10.5f * sin(a).toFloat())
                }
            }
            Kind.MOON -> {
                // A crescent: the outer circle minus an inner one offset up and right.
                moveTo(20.5f, 13.2f)
                cubicTo(19.4f, 17.6f, 15.4f, 21f, 10.8f, 20.6f)
                cubicTo(6f, 20.2f, 2.6f, 16f, 3f, 11.2f)
                cubicTo(3.4f, 6.6f, 6.9f, 3.4f, 11.2f, 3f)
                cubicTo(9.6f, 5.4f, 9.6f, 8.8f, 11.6f, 11.1f)
                cubicTo(13.8f, 13.6f, 17.6f, 14.4f, 20.5f, 13.2f)
                close()
            }
            Kind.DOWN -> { moveTo(6f, 9f); lineTo(12f, 15f); lineTo(18f, 9f) }
            Kind.LEFT -> { moveTo(15f, 6f); lineTo(9f, 12f); lineTo(15f, 18f) }
            Kind.RIGHT -> { moveTo(9f, 6f); lineTo(15f, 12f); lineTo(9f, 18f) }
            Kind.STAR -> {
                for (i in 0 until 10) {
                    val r = if (i % 2 == 0) 10f else 4.2f
                    val a = Math.toRadians(-90.0 + i * 36.0)
                    val px = 12f + r * cos(a).toFloat()
                    val py = 12.5f + r * sin(a).toFloat()
                    if (i == 0) moveTo(px, py) else lineTo(px, py)
                }
                close()
            }
            Kind.PLUS -> { moveTo(12f, 5f); lineTo(12f, 19f); moveTo(5f, 12f); lineTo(19f, 12f) }
        }
    }
}
