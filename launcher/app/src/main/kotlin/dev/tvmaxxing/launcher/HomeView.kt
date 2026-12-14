package dev.tvmaxxing.launcher

import android.content.Context
import android.graphics.Canvas
import android.graphics.Paint
import android.view.KeyEvent
import android.view.View

/**
 * L2 skeleton of the home screen: a plain list of apps, moved with the remote. It draws only when
 * something changes (invalidate), so it costs nothing while idle. The real design comes in L3.
 */
class HomeView(context: Context) : View(context) {

    var onOpen: ((AppEntry) -> Unit)? = null

    /** Setting a new list keeps the focus on the same app, wherever it moved to. */
    var apps: List<AppEntry>? = null
        set(value) {
            val focused = field?.getOrNull(focus)
            field = value
            val kept = focused?.let { f -> value?.indexOfFirst { it.packageName == f.packageName && it.className == f.className } } ?: -1
            focus = if (kept >= 0) kept else focus.coerceIn(0, ((value?.size ?: 1) - 1).coerceAtLeast(0))
            invalidate()
        }

    private var focus = 0
    private var top = 0
    private var dp = 1f
    private var rowHeight = 0f
    private var margin = 0f
    private val textPaint = paint(0xFFF5F6F8.toInt())
    private val focusedTextPaint = paint(0xFF15171A.toInt())
    private val focusPaint = paint(0xFFF5F6F8.toInt())

    init {
        isFocusable = true
        isFocusableInTouchMode = true
        setBackgroundColor(0xFF111114.toInt())
        updateMetrics()
    }

    /** Sizes follow the screen density and the TV's font size; call again when they change. */
    fun updateMetrics() {
        val metrics = resources.displayMetrics
        dp = metrics.density
        rowHeight = 40 * dp
        margin = 48 * dp
        val textSize = 20 * metrics.density * resources.configuration.fontScale
        textPaint.textSize = textSize
        focusedTextPaint.textSize = textSize
        invalidate()
    }

    /** The Home key on the home screen brings the focus back to the top. */
    fun focusFirst() {
        focus = 0
        top = 0
        invalidate()
    }

    override fun onDraw(canvas: Canvas) {
        val list = apps
        val baseline = margin + rowHeight * 0.65f
        if (list == null || list.isEmpty()) {
            val message = if (list == null) R.string.loading else R.string.no_apps
            canvas.drawText(context.getString(message), margin, baseline, textPaint)
            return
        }
        val visible = ((height - 2 * margin) / rowHeight).toInt().coerceAtLeast(1)
        if (focus < top) top = focus
        if (focus >= top + visible) top = focus - visible + 1
        for (i in top until minOf(list.size, top + visible)) {
            val y = margin + (i - top) * rowHeight
            val focused = i == focus
            if (focused) {
                canvas.drawRoundRect(margin - 14 * dp, y, width - margin, y + rowHeight - 4 * dp, 18 * dp, 18 * dp, focusPaint)
            }
            canvas.drawText(list[i].label, margin, y + rowHeight * 0.65f, if (focused) focusedTextPaint else textPaint)
        }
    }

    override fun onKeyDown(keyCode: Int, event: KeyEvent): Boolean = when (keyCode) {
        KeyEvent.KEYCODE_DPAD_DOWN -> move(1)
        KeyEvent.KEYCODE_DPAD_UP -> move(-1)
        KeyEvent.KEYCODE_DPAD_CENTER, KeyEvent.KEYCODE_ENTER, KeyEvent.KEYCODE_NUMPAD_ENTER -> {
            // Holding OK repeats the key: open the app once.
            if (event.repeatCount == 0) apps?.getOrNull(focus)?.let { onOpen?.invoke(it) }
            true
        }
        // Back on the home screen does nothing: there is nowhere to go back to.
        KeyEvent.KEYCODE_BACK -> true
        else -> super.onKeyDown(keyCode, event)
    }

    private fun move(step: Int): Boolean {
        val size = apps?.size ?: 0
        val next = (focus + step).coerceIn(0, (size - 1).coerceAtLeast(0))
        if (next != focus) {
            focus = next
            invalidate()
        }
        return true
    }

    private fun paint(color: Int) = Paint(Paint.ANTI_ALIAS_FLAG).apply { this.color = color }
}
