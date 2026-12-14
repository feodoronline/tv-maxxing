package dev.tvmaxxing.launcher.ui

import android.animation.ValueAnimator
import android.content.Context
import android.graphics.Canvas
import android.graphics.DashPathEffect
import android.graphics.LinearGradient
import android.graphics.Matrix
import android.graphics.Paint
import android.graphics.PorterDuff
import android.graphics.PorterDuffColorFilter
import android.graphics.RadialGradient
import android.graphics.RectF
import android.graphics.Shader
import android.text.Layout
import android.text.StaticLayout
import android.text.TextPaint
import android.view.accessibility.AccessibilityEvent
import android.view.accessibility.AccessibilityManager
import android.view.KeyEvent
import android.view.View
import android.view.animation.DecelerateInterpolator
import dev.tvmaxxing.launcher.R
import dev.tvmaxxing.launcher.art.AppArt
import dev.tvmaxxing.launcher.art.Backdrop
import dev.tvmaxxing.launcher.data.AppEntry
import dev.tvmaxxing.launcher.data.BackgroundMode
import dev.tvmaxxing.launcher.data.CardStyle
import dev.tvmaxxing.launcher.data.Settings
import dev.tvmaxxing.launcher.ui.Icons.Kind
import kotlin.math.max
import kotlin.math.min

/** An app on screen: what to open and what to draw. */
class Tile(val app: AppEntry, val art: AppArt?)

/**
 * Home and All apps (docs/design.md §7–§10), drawn with Canvas on a 960×540 dp layout. It asks
 * for frames only while an animation runs; idle, it draws nothing. Settings and organise mode
 * come in L4.
 */
class HomeView(context: Context) : View(context) {

    interface Listener {
        fun onOpen(app: AppEntry)
        fun onSearch()
        fun onSettings()
        fun onThemeToggle(dark: Boolean)
    }

    var listener: Listener? = null

    // --- state set from outside -----------------------------------------------------------
    private var favourites: List<Tile> = emptyList()
    private var all: List<Tile> = emptyList()
    private var loaded = false
    private var settings = Settings()
    private var dark = false
    private var backdrop: Backdrop? = null
    private var clockText = ""
    private var dateText = ""
    private var message: String? = null

    // --- focus -----------------------------------------------------------------------------
    private enum class Area { TOP, TRAY, CHIP, GRID }
    private enum class Top { HOME, SUN, MOON, GEAR, SEARCH }

    private var allApps = false
    private var area = Area.TRAY
    private var trayFocus = 0
    private var gridFocus = 0
    private var top = Top.SEARCH

    // --- drawing ---------------------------------------------------------------------------
    private val dp = resources.displayMetrics.density
    private val type = Type(context)
    private val painter = Painter(dp)
    private val icons = Icons(dp)
    private var palette = Palette.LIGHT
    private val r = RectF()
    private val r2 = RectF()
    private val bgPaint = Paint(Paint.ANTI_ALIAS_FLAG or Paint.FILTER_BITMAP_FLAG)
    private val scrimPaint = Paint()
    private val oldScrimPaint = Paint()
    private val veilPaint = Paint(Paint.ANTI_ALIAS_FLAG)
    private var veilKey = ""
    private var hintLayout: StaticLayout? = null
    private var hintKey = ""
    private val glowPaint = Paint(Paint.ANTI_ALIAS_FLAG)
    private val dashed = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        pathEffect = DashPathEffect(floatArrayOf(6 * dp, 5 * dp), 0f)
    }
    private val nameOnCard = TextPaint(Paint.ANTI_ALIAS_FLAG).apply { typeface = type.interSemiBold }
    private val screen = RectF()

    // --- animation state (all driven by animators, read by onDraw) -------------------------
    private var lift = FloatArray(0)          // per favourite: 0 rest .. 1 focused
    private var gridLift = FloatArray(0)
    private var trayShift = 0f                // first visible card, animated
    private var trayStart = 0
    private var gridRow = 0                   // first visible row of All apps
    private var allT = 0f                     // 0 home .. 1 all apps
    private var titleT = 1f                   // crossfade of the app name
    private var previousTitle = ""
    private var glowColor = 0
    private var themeT = 1f                   // crossfade of the theme
    private var oldBackdrop: Backdrop? = null
    private var oldPlain = 0
    private val animators = HashMap<String, ValueAnimator>()

    init {
        isFocusable = true
        isFocusableInTouchMode = true
        applyTextSize()
    }

    // ====================================================================== public interface

    fun setApps(favourites: List<Tile>, all: List<Tile>) {
        val focused = this.favourites.getOrNull(trayFocus)?.app
        val gridFocused = this.all.getOrNull(gridFocus)?.app
        this.favourites = favourites
        this.all = all
        loaded = true
        trayFocus = focused?.let { f -> favourites.indexOfFirst { it.app == f } }?.takeIf { it >= 0 }
            ?: trayFocus.coerceIn(0, max(0, favourites.size - 1))
        gridFocus = gridFocused?.let { f -> all.indexOfFirst { it.app == f } }?.takeIf { it >= 0 }
            ?: gridFocus.coerceIn(0, max(0, all.size - 1))
        lift = FloatArray(max(1, favourites.size)) { if (it == trayFocus && area == Area.TRAY) 1f else 0f }
        gridLift = FloatArray(max(1, all.size)) { if (it == gridFocus && area == Area.GRID) 1f else 0f }
        scrollTray(animate = false)
        scrollGrid()
        previousTitle = currentTitle()
        updateGlow(animate = false)
        updateAccessibility()
        invalidate()
    }

    fun setSettings(s: Settings) {
        val textChanged = s.textSize != settings.textSize
        settings = s
        if (textChanged) applyTextSize()
        updateGlow(animate = false)
        invalidate()
    }

    /** Theme and background; crossfades (400 ms) from the previous ones unless [animate] is false. */
    fun setLook(dark: Boolean, backdrop: Backdrop?, animate: Boolean) {
        if (animate && (dark != this.dark || backdrop !== this.backdrop)) {
            oldBackdrop = this.backdrop
            oldPlain = palette.plain
            oldScrimPaint.shader = scrimPaint.shader
            val from = palette
            val to = if (dark) Palette.DARK else Palette.LIGHT
            run("theme", 400, linear = true) { t ->
                themeT = t
                palette = lerp(from, to, t)
                if (t >= 1f) {
                    oldBackdrop = null
                    oldScrimPaint.shader = null
                }
            }
        } else {
            palette = if (dark) Palette.DARK else Palette.LIGHT
            themeT = 1f
            oldBackdrop = null
            oldScrimPaint.shader = null
        }
        this.dark = dark
        this.backdrop = backdrop
        painter.setFrost(backdrop?.frosted, width, height)
        updateScrim(if (dark) Palette.DARK else Palette.LIGHT)
        updateGlow(animate = false)
        invalidate()
    }

    fun setClock(time: String, date: String) {
        if (time == clockText && date == dateText) return
        clockText = time
        dateText = date
        // Only the top bar changes: redraw just that band.
        invalidate(0, 0, width, (TOP_Y + TOP_H + 12).px.toInt())
    }

    /** A short message on a glass pill for 3 s (e.g. voice search not available). */
    fun showMessage(text: String) {
        message = text
        invalidate()
        removeCallbacks(hideMessage)
        postDelayed(hideMessage, 3000)
    }

    /** The Home key: back to Home, focus on the first favourite. */
    fun goHome() {
        if (allApps) closeAllApps(animate = false)
        moveTo(Area.TRAY)
        setTrayFocus(0)
    }

    fun isShowingAllApps() = allApps

    fun hasApps() = loaded

    /** The TV's language or font size changed: text sizes are measured again. */
    fun refreshText() {
        applyTextSize()
        invalidate()
    }

    // ====================================================================== keys

    override fun onKeyDown(keyCode: Int, event: KeyEvent): Boolean {
        // Back on the home screen does nothing, even before the apps are read.
        if (!loaded) return keyCode == KeyEvent.KEYCODE_BACK || super.onKeyDown(keyCode, event)
        val ok = keyCode == KeyEvent.KEYCODE_DPAD_CENTER || keyCode == KeyEvent.KEYCODE_ENTER ||
            keyCode == KeyEvent.KEYCODE_NUMPAD_ENTER
        if (ok) {
            // Holding OK repeats the key: act once. (Hold-to-organise comes in L4.)
            if (event.repeatCount == 0) activate()
            return true
        }
        val handled = when (keyCode) {
            KeyEvent.KEYCODE_DPAD_LEFT -> horizontal(-1)
            KeyEvent.KEYCODE_DPAD_RIGHT -> horizontal(1)
            KeyEvent.KEYCODE_DPAD_UP -> up()
            KeyEvent.KEYCODE_DPAD_DOWN -> down()
            KeyEvent.KEYCODE_BACK -> {
                if (allApps) closeAllApps(animate = true)
                true // Back on Home does nothing
            }
            else -> false
        }
        return handled || super.onKeyDown(keyCode, event)
    }

    private fun topItems(): List<Top> =
        if (allApps) listOf(Top.HOME, Top.SUN, Top.MOON, Top.GEAR, Top.SEARCH)
        else listOf(Top.SUN, Top.MOON, Top.GEAR, Top.SEARCH)

    private fun horizontal(step: Int): Boolean {
        when (area) {
            Area.TRAY -> setTrayFocus((trayFocus + step).coerceIn(0, max(0, favourites.size - 1)))
            Area.GRID -> {
                val col = gridFocus % COLUMNS
                val next = gridFocus + step
                if ((step < 0 && col > 0) || (step > 0 && col < COLUMNS - 1 && next < all.size)) setGridFocus(next)
            }
            Area.TOP -> {
                val items = topItems()
                val i = (items.indexOf(top) + step).coerceIn(0, items.size - 1)
                top = items[i]
                updateAccessibility()
                invalidate()
            }
            Area.CHIP -> {}
        }
        return true
    }

    private fun up(): Boolean {
        when (area) {
            Area.TRAY -> { top = Top.SEARCH; moveTo(Area.TOP) }
            Area.CHIP -> moveTo(Area.TRAY)
            Area.GRID -> if (gridFocus < COLUMNS) { top = Top.SEARCH; moveTo(Area.TOP) } else setGridFocus(gridFocus - COLUMNS)
            Area.TOP -> {}
        }
        return true
    }

    private fun down(): Boolean {
        when (area) {
            Area.TOP -> moveTo(if (allApps) Area.GRID else Area.TRAY)
            Area.TRAY -> moveTo(Area.CHIP)
            Area.CHIP -> openAllApps()
            Area.GRID -> if (gridFocus + COLUMNS < all.size) setGridFocus(gridFocus + COLUMNS)
                else if (gridFocus / COLUMNS < (all.size - 1) / COLUMNS) setGridFocus(all.size - 1)
        }
        return true
    }

    private fun activate() {
        when (area) {
            Area.TRAY -> favourites.getOrNull(trayFocus)?.let { listener?.onOpen(it.app) } ?: openAllApps()
            Area.GRID -> all.getOrNull(gridFocus)?.let { listener?.onOpen(it.app) }
            Area.CHIP -> openAllApps()
            Area.TOP -> when (top) {
                Top.HOME -> closeAllApps(animate = true)
                Top.SUN -> listener?.onThemeToggle(false)
                Top.MOON -> listener?.onThemeToggle(true)
                Top.GEAR -> listener?.onSettings()
                Top.SEARCH -> listener?.onSearch()
            }
        }
    }

    // ====================================================================== focus and motion

    private fun moveTo(next: Area) {
        val wasTray = area == Area.TRAY
        val wasGrid = area == Area.GRID
        area = next
        updateAccessibility()
        if (wasTray != (next == Area.TRAY)) animateLift(lift, trayFocus, if (next == Area.TRAY) 1f else 0f, "tray-area")
        if (wasGrid != (next == Area.GRID)) animateLift(gridLift, gridFocus, if (next == Area.GRID) 1f else 0f, "grid-area")
        invalidate()
    }

    private fun setTrayFocus(index: Int) {
        if (index == trayFocus && area == Area.TRAY) return
        val old = trayFocus
        previousTitle = currentTitle()
        trayFocus = index
        if (area == Area.TRAY && old != index) {
            animateLift(lift, old, 0f, "tray-old")
            animateLift(lift, index, 1f, "tray-new")
        }
        run("title", 150, linear = true) { titleT = it }
        scrollTray(animate = true)
        updateGlow(animate = true)
        updateAccessibility()
        invalidate()
    }

    private fun setGridFocus(index: Int) {
        if (index == gridFocus) return
        val old = gridFocus
        gridFocus = index
        animateLift(gridLift, old, 0f, "grid-old")
        animateLift(gridLift, index, 1f, "grid-new")
        scrollGrid()
        updateGlow(animate = true)
        updateAccessibility()
        invalidate()
    }

    private fun animateLift(values: FloatArray, index: Int, to: Float, name: String) {
        if (index !in values.indices) return
        val from = values[index]
        if (settings.reducedMotion) {
            values[index] = to
            return
        }
        run(name + index, 180) { t -> if (index in values.indices) values[index] = from + (to - from) * t }
    }

    /** The focused card never sits in the 5th slot unless it is the last one (§7 "Scrolling"). */
    private fun scrollTray(animate: Boolean) {
        val start = TrayScroll.start(trayStart, trayFocus, favourites.size)
        if (start == trayStart && trayShift == start.toFloat()) return
        val from = trayShift
        trayStart = start
        if (!animate || settings.reducedMotion) trayShift = start.toFloat()
        else run("tray-scroll", 180) { t -> trayShift = from + (start - from) * t }
    }

    /** Keeps the focused row among the two rows fully inside the safe area. */
    private fun scrollGrid() {
        val row = gridFocus / COLUMNS
        if (row < gridRow) gridRow = row
        if (row > gridRow + 1) gridRow = row - 1
    }

    private fun openAllApps() {
        if (allApps || all.isEmpty()) return
        allApps = true
        moveTo(Area.GRID)
        run("all", 250) { allT = it }
        updateGlow(animate = true)
    }

    private fun closeAllApps(animate: Boolean) {
        if (!allApps) return
        allApps = false
        moveTo(Area.TRAY)
        if (animate && !settings.reducedMotion) run("all", 250) { allT = 1f - it } else allT = 0f
        if (!animate) animators.remove("all")?.cancel()
        updateGlow(animate = animate)
        invalidate()
    }

    private val hideMessage = Runnable { message = null; invalidate() }

    /** Runs a named animation (restarting it if it runs), redrawing on each frame. */
    private fun run(name: String, ms: Long, linear: Boolean = false, update: (Float) -> Unit) {
        animators.remove(name)?.cancel()
        val a = ValueAnimator.ofFloat(0f, 1f).setDuration(ms)
        if (!linear) a.interpolator = DecelerateInterpolator()
        a.addUpdateListener {
            update(it.animatedValue as Float)
            invalidate()
        }
        animators[name] = a
        a.start()
    }

    // ====================================================================== look

    private fun applyTextSize() {
        type.resize(dp * resources.configuration.fontScale, settings.textSize)
        nameOnCard.textSize = type.small.textSize
    }

    private fun currentTitle(): String = when {
        !loaded -> ""
        favourites.isEmpty() -> context.getString(R.string.no_favourites_title)
        else -> favourites[trayFocus].app.label
    }

    /** The glow takes the focused app's colour, crossfading in 250 ms. */
    private fun updateGlow(animate: Boolean) {
        val tile = if (allApps) all.getOrNull(gridFocus) else favourites.getOrNull(trayFocus)
        val target = Painter.scaleAlpha(tile?.art?.color ?: 0xFF8A8F98.toInt(), (palette.glowAlpha * 255).toInt())
        if (!animate || glowColor == 0) {
            setGlow(target)
            return
        }
        val from = glowColor
        run("glow", 250, linear = true) { t -> setGlow(Painter.mix(from, target, t)) }
    }

    private fun setGlow(color: Int) {
        glowColor = color
        glowPaint.colorFilter = PorterDuffColorFilter(color, PorterDuff.Mode.SRC_IN)
    }

    /** The scrim of the theme being shown (or being faded to). */
    private fun updateScrim(p: Palette) {
        if (width == 0) return
        scrimPaint.shader = LinearGradient(
            0f, 0f, width * p.scrimEnd, height * 0.18f,
            p.scrim, p.scrim and 0x00FFFFFF, Shader.TileMode.CLAMP,
        )
    }

    override fun onSizeChanged(w: Int, h: Int, oldw: Int, oldh: Int) {
        screen.set(0f, 0f, w.toFloat(), h.toFloat())
        painter.setFrost(backdrop?.frosted, w, h)
        updateScrim(if (dark) Palette.DARK else Palette.LIGHT)
        val rx = w * 0.58f
        val ry = h * 0.70f
        glowPaint.shader = RadialGradient(0f, 0f, rx, intArrayOf(0xFFFFFFFF.toInt(), 0x00FFFFFF), floatArrayOf(0f, 0.72f), Shader.TileMode.CLAMP).apply {
            setLocalMatrix(Matrix().apply { setScale(1f, ry / rx); postTranslate(w * 0.72f, h * 0.34f) })
        }
    }

    // ====================================================================== drawing

    override fun onDraw(c: Canvas) {
        drawBackground(c)
        if (!loaded) return
        val p = palette
        val homeAlpha = ((1f - allT) * 255).toInt()
        val allAlpha = (allT * 255).toInt()
        if (homeAlpha > 0) {
            if (homeAlpha < 255) c.saveLayerAlpha(screen, homeAlpha)
            drawHome(c, p)
            if (homeAlpha < 255) c.restore()
        }
        if (allAlpha > 0) {
            if (allAlpha < 255) c.saveLayerAlpha(screen, allAlpha)
            c.save()
            c.translate(0f, (1f - allT) * 24 * dp)
            drawAllApps(c, p)
            c.restore()
            if (allAlpha < 255) c.restore()
        }
        drawTopBar(c, p)
        message?.let { drawMessage(c, p, it) }
    }

    private fun drawBackground(c: Canvas) {
        fun one(b: Backdrop?, plain: Int, alpha: Int) {
            if (b != null && settings.background == BackgroundMode.PHOTO) {
                bgPaint.alpha = alpha
                c.drawBitmap(b.photo, null, screen, bgPaint)
            } else {
                bgPaint.alpha = 255
                c.drawColor(Painter.scaleAlpha(plain, alpha))
            }
        }
        one(backdrop, palette.plain, 255)
        if (themeT < 1f) one(oldBackdrop, oldPlain, ((1f - themeT) * 255).toInt())
        when (settings.background) {
            BackgroundMode.PHOTO -> if (backdrop != null) {
                scrimPaint.alpha = (themeT * 255).toInt()
                c.drawRect(screen, scrimPaint)
                if (themeT < 1f && oldScrimPaint.shader != null) {
                    oldScrimPaint.alpha = ((1f - themeT) * 255).toInt()
                    c.drawRect(screen, oldScrimPaint)
                }
            }
            BackgroundMode.GLOW -> c.drawRect(screen, glowPaint)
            BackgroundMode.PLAIN -> {}
        }
    }

    private fun drawTopBar(c: Canvas, p: Palette) {
        r.set(48.px, TOP_Y.px, (960 - 48).px, (TOP_Y + TOP_H).px)
        painter.glass(c, r, 26.px, p)
        val cy = r.centerY()
        // Clock and date, baselines aligned.
        val base = cy - (type.clock.fontMetrics.ascent + type.clock.fontMetrics.descent) / 2
        type.clock.color = p.ink
        var x = r.left + 22.px
        c.drawText(clockText, x, base, type.clock)
        x += type.clock.measureText(clockText) + 10.px
        if (settings.showDate) {
            type.small.color = p.ink2
            c.drawText(dateText, x, base, type.small)
            x += type.small.measureText(dateText)
        }
        if (allApps || allT > 0f) {
            val a = (allT * 255).toInt()
            x += 16.px
            painter.pill(c, r2.apply { set(x, cy - 12.px, x + 1.px, cy + 12.px) }, Painter.scaleAlpha(p.glassLine, a))
            x += 1.px + 8.px
            val label = context.getString(R.string.home)
            val w = 18.px + 4.px + type.value.measureText(label) + 12.px
            r2.set(x, cy - 17.px, x + w, cy + 17.px)
            val focused = area == Area.TOP && top == Top.HOME
            if (focused) painter.pill(c, r2, Painter.scaleAlpha(p.cta, a))
            val ink = Painter.scaleAlpha(if (focused) p.ctaInk else p.ink2, a)
            icons.draw(c, Kind.LEFT, x + 4.px, cy - 9.px, 18f, ink)
            type.value.color = ink
            c.drawText(label, x + 24.px, base, type.value)
        }
        // Right side, from the right edge: Search, Settings, theme toggle.
        var right = r.right - 7.px
        val searchLabel = context.getString(R.string.search)
        val sw = 14.px + 17.px + 8.px + type.button.measureText(searchLabel) + 18.px
        r2.set(right - sw, cy - 19.px, right, cy + 19.px)
        val searchFocused = area == Area.TOP && top == Top.SEARCH
        c.save()
        if (searchFocused) c.scale(1.06f, 1.06f, r2.right - 6.5f.px, r2.centerY())
        painter.pill(c, r2, p.cta)
        if (searchFocused) {
            r.set(r2.left - 3.5f.px, r2.top - 3.5f.px, r2.right + 3.5f.px, r2.bottom + 3.5f.px)
            painter.ring(c, r, r.height() / 2, 3.px, p.ink)
        }
        icons.draw(c, Kind.MIC, r2.left + 14.px, cy - 8.5f.px, 17f, p.ctaInk)
        type.button.color = p.ctaInk
        c.drawText(searchLabel, r2.left + 14.px + 17.px + 8.px, base, type.button)
        c.restore()
        right = r2.left - 16.px
        // Settings
        r2.set(right - 38.px, cy - 19.px, right, cy + 19.px)
        val gearFocused = area == Area.TOP && top == Top.GEAR
        if (gearFocused) painter.pill(c, r2, p.cta)
        icons.draw(c, Kind.GEAR, r2.left + 9.5f.px, cy - 9.5f.px, 19f, if (gearFocused) p.ctaInk else p.ink)
        right = r2.left - 16.px
        // Theme toggle: a track with two buttons; the active theme shows the knob.
        r2.set(right - 72.px, cy - 18.px, right, cy + 18.px)
        painter.pill(c, r2, p.toggleBg)
        for ((i, kind) in listOf(Kind.SUN, Kind.MOON).withIndex()) {
            val bx = r2.left + 3.px + i * 34.px
            r.set(bx, cy - 15.px, bx + 32.px, cy + 15.px)
            val item = if (i == 0) Top.SUN else Top.MOON
            val focused = area == Area.TOP && top == item
            val active = (i == 1) == dark
            when {
                focused -> painter.pill(c, r, p.cta)
                active -> painter.pill(c, r, p.knob)
            }
            icons.draw(c, kind, r.centerX() - 8.px, cy - 8.px, 16f, if (focused) p.ctaInk else p.ink)
        }
    }

    private fun drawHome(c: Canvas, p: Palette) {
        // Title area: kicker, name, hint (on the scrim).
        // On a photo, a soft oval veil behind the title block keeps it readable on snow or rock.
        if (settings.background == BackgroundMode.PHOTO && backdrop != null) {
            val hint = context.getString(if (favourites.isEmpty()) R.string.no_favourites_hint else R.string.home_hint)
            val w = max(type.display.measureText(currentTitle()), hintLayout(hint).let { l -> (0 until l.lineCount).maxOf { l.getLineWidth(it) } })
            c.drawRect(screen, titleVeil(min(w, 640.px), p))
        }
        drawTitleArea(c, p)

        // Tray, bleeding off the right edge.
        r.set(32.px, 300.px, width + 40.px, 432.px)
        painter.glass(c, r, 30.px, p)
        c.save()
        c.clipRect(r.left, r.top - 40.px, width.toFloat(), r.bottom + 40.px)
        if (favourites.isEmpty()) {
            r.set(48.px, 321.px, 208.px, 411.px)
            val focused = area == Area.TRAY
            dashed.color = if (focused) p.ink else p.glassLine
            dashed.strokeWidth = (if (focused) 3f else 1.5f).px
            c.drawRoundRect(r, 14.px, 14.px, dashed)
            icons.draw(c, Kind.PLUS, r.centerX() - 12.px, r.top + 18.px, 24f, p.ink)
            type.smallBold.color = p.ink
            val label = context.getString(R.string.add_favourites)
            c.drawText(label, r.centerX() - type.smallBold.measureText(label) / 2, r.top + 68.px, type.smallBold)
        } else {
            val iconStyle = settings.cards == CardStyle.ICON
            val order = favourites.indices.sortedBy { lift.getOrElse(it) { 0f } }
            for (i in order) {
                val x = 48.px + (i - trayShift) * (CARD_W + CARD_GAP).px
                if (x > width + 20.px || x + CARD_W.px < 0) continue
                r.set(x, 321.px, x + CARD_W.px, 411.px)
                val tile = favourites[i]
                painter.card(c, r, tile.art, tile.app.label, iconStyle || tile.art?.banner == null, lift.getOrElse(i) { 0f }, p, nameOnCard)
            }
        }
        c.restore()

        // "All apps" chip.
        val label = context.getString(R.string.all_apps)
        val chipFocused = area == Area.CHIP
        r.set(48.px, 456.px, 48.px + 12.px + 16.px + 6.px + type.smallBold.measureText(label) + 16.px, 492.px)
        if (chipFocused) painter.pill(c, r, p.cta) else painter.glass(c, r, 18.px, p)
        val ink = if (chipFocused) p.ctaInk else p.ink
        icons.draw(c, Kind.DOWN, r.left + 12.px, r.centerY() - 8.px, 16f, ink)
        type.smallBold.color = ink
        c.drawText(label, r.left + 34.px, r.centerY() - (type.smallBold.fontMetrics.ascent + type.smallBold.fontMetrics.descent) / 2, type.smallBold)
    }

    private fun drawTitleArea(c: Canvas, p: Palette) {
        val left = 48.px
        var y = 128.px
        val paints = arrayOf<Paint>(type.kicker, type.display, type.body)
        for (paint in paints) paint.setShadowLayer(12 * dp, 0f, 0f, p.textShadow)
        val ink2 = p.ink2
        type.kicker.color = ink2
        val kicker = if (favourites.isEmpty()) "" else context.getString(R.string.favourites_position, trayFocus + 1, favourites.size)
        c.drawText(kicker, left, y - type.kicker.fontMetrics.ascent, type.kicker)
        y += type.kicker.textSize * 1.2f + 8.px
        val title = currentTitle()
        drawDisplay(c, previousTitle, left, y, p, ((1f - titleT) * 255).toInt())
        drawDisplay(c, title, left, y, p, (titleT * 255).toInt())
        y += type.display.textSize + 14.px
        type.body.color = ink2
        val hint = context.getString(if (favourites.isEmpty()) R.string.no_favourites_hint else R.string.home_hint)
        c.save()
        c.translate(left, y)
        hintLayout(hint).draw(c)
        c.restore()
        for (paint in paints) paint.clearShadowLayer()
    }

    /** The app name in Display: one line, shrinking down to 48 sp, then cut with an ellipsis. */
    private fun drawDisplay(c: Canvas, text: String, x: Float, top: Float, p: Palette, alpha: Int) {
        if (alpha <= 0 || text.isEmpty()) return
        val paint = type.display
        val full = paint.textSize
        val max = 640.px
        val min = full * 48f / 76f
        while (paint.measureText(text) > max && paint.textSize > min) paint.textSize -= 4 * dp
        val shown = if (paint.measureText(text) > max) Painter.ellipsize(text, type.display, max) else text
        paint.color = Painter.scaleAlpha(p.ink, alpha)
        c.drawText(shown, x, top - paint.fontMetrics.ascent * 0.92f, paint)
        paint.textSize = full
    }

    private fun drawAllApps(c: Canvas, p: Palette) {
        val title = context.getString(R.string.all_apps)
        shadowOn(p, type.title, type.value)
        type.title.color = p.ink
        val base = 96.px - type.title.fontMetrics.ascent * 0.92f
        c.drawText(title, 48.px, base, type.title)
        type.value.color = p.ink2
        c.drawText(
            resources.getQuantityString(R.plurals.apps_count, all.size, all.size),
            48.px + type.title.measureText(title) + 14.px, base, type.value,
        )
        shadowOff(type.title, type.value)
        r.set(32.px, 152.px, (960 - 32).px, height + 40.px)
        painter.glass(c, r, 30.px, p)
        c.save()
        c.clipRect(r.left, r.top + 1.px, r.right, height.toFloat())
        val iconStyle = settings.cards == CardStyle.ICON
        val rowH = (CARD_H + 8 + 17 + 14).px
        val order = all.indices.sortedBy { gridLift.getOrElse(it) { 0f } }
        for (i in order) {
            val row = i / COLUMNS - gridRow
            if (row < 0 || row > 2) continue
            val x = 48.px + (i % COLUMNS) * (CARD_W + 16).px
            val y = 168.px + row * rowH
            r.set(x, y, x + CARD_W.px, y + CARD_H.px)
            val tile = all[i]
            val l = gridLift.getOrElse(i) { 0f }
            // The name is written under the card here, so an icon card shows only the icon.
            painter.card(c, r, tile.art, null, iconStyle || tile.art?.banner == null, l, p, nameOnCard)
            val focused = i == gridFocus && area == Area.GRID
            val paint = if (focused) type.smallBold else type.small
            paint.color = if (focused) p.ink else Painter.scaleAlpha(p.ink, if (dark) 235 else 199)
            var tx = x
            val ty = y + CARD_H.px + 8.px + 5.px * l - paint.fontMetrics.ascent
            if (favourites.any { it.app == tile.app }) {
                icons.draw(c, Kind.STAR, tx, ty - 11.px, 11f, paint.color)
                tx += 15.px
            }
            c.drawText(Painter.ellipsize(tile.app.label, if (focused) type.smallBold else type.small, CARD_W.px - (tx - x)), tx, ty, paint)
        }
        c.restore()
    }

    private fun drawMessage(c: Canvas, p: Palette, text: String) {
        val w = type.smallBold.measureText(text) + 32.px
        r.set((960 - 48).px - w, 252.px, (960 - 48).px, 288.px)
        painter.glass(c, r, 18.px, p)
        type.smallBold.color = p.ink
        c.drawText(text, r.left + 16.px, r.centerY() - (type.smallBold.fontMetrics.ascent + type.smallBold.fontMetrics.descent) / 2, type.smallBold)
    }

    // ====================================================================== helpers

    private fun shadowOn(p: Palette, vararg paints: Paint) {
        for (paint in paints) paint.setShadowLayer(12 * dp, 0f, 0f, p.textShadow)
    }

    private fun shadowOff(vararg paints: Paint) {
        for (paint in paints) paint.clearShadowLayer()
    }

    /**
     * The oval veil behind the title block, [width] px wide: the theme's text-shadow colour,
     * solid over the middle of the block and fading out past its edges. Rebuilt only when the
     * width or the theme changes.
     */
    private fun titleVeil(width: Float, p: Palette): Paint {
        val key = width.toInt().toString() + "|" + p.textShadow
        if (key != veilKey) {
            val cx = 48.px + width / 2
            val cy = 212.px
            val rx = width / 2 + 140.px
            val ry = 150.px
            val solid = (p.textShadow and 0x00FFFFFF) or (if (dark) 0x8C000000.toInt() else 0xA6000000.toInt())
            veilPaint.shader = RadialGradient(
                0f, 0f, rx, intArrayOf(solid, solid, solid and 0x00FFFFFF), floatArrayOf(0f, 0.6f, 1f), Shader.TileMode.CLAMP,
            ).apply { setLocalMatrix(Matrix().apply { setScale(1f, ry / rx); postTranslate(cx, cy) }) }
            veilKey = key
        }
        return veilPaint
    }

    /** The hint, on up to two lines (Russian and Spanish are long), cut with "…" after that. */
    private fun hintLayout(text: String): StaticLayout {
        val width = 640.px.toInt()
        val key = text + "|" + type.body.textSize + "|" + width
        hintLayout?.takeIf { key == hintKey }?.let { return it }
        val layout = StaticLayout.Builder.obtain(text, 0, text.length, type.body, width)
            .setAlignment(Layout.Alignment.ALIGN_NORMAL)
            .setLineSpacing(0f, 1.15f)
            .setMaxLines(2)
            .setEllipsize(android.text.TextUtils.TruncateAt.END)
            .build()
        hintLayout = layout
        hintKey = key
        return layout
    }

    // ---------------------------------------------------------------- accessibility

    /**
     * What has the focus, for TalkBack: the view describes the focused item and announces each
     * move. (A full virtual node tree per item is planned for L5.)
     */
    private fun updateAccessibility() {
        val text = when (area) {
            Area.TRAY -> favourites.getOrNull(trayFocus)?.app?.label?.let {
                it + ", " + context.getString(R.string.favourite)
            } ?: context.getString(R.string.add_favourites)
            Area.GRID -> all.getOrNull(gridFocus)?.let { tile ->
                val fav = favourites.any { it.app == tile.app }
                tile.app.label + if (fav) ", " + context.getString(R.string.favourite) else ""
            } ?: ""
            Area.CHIP -> context.getString(R.string.all_apps)
            Area.TOP -> context.getString(
                when (top) {
                    Top.HOME -> R.string.home
                    Top.SUN -> R.string.theme_light
                    Top.MOON -> R.string.theme_dark
                    Top.GEAR -> R.string.settings
                    Top.SEARCH -> R.string.search
                },
            )
        }
        if (text == contentDescription) return
        contentDescription = text
        val am = context.getSystemService(AccessibilityManager::class.java)
        if (am?.isEnabled == true) sendAccessibilityEvent(AccessibilityEvent.TYPE_VIEW_FOCUSED)
    }

    private val Int.px get() = this * dp
    private val Float.px get() = this * dp

    private fun lerp(a: Palette, b: Palette, t: Float) = Palette(
        ink = Painter.mix(a.ink, b.ink, t), ink2 = Painter.mix(a.ink2, b.ink2, t),
        glass = Painter.mix(a.glass, b.glass, t), glassLine = Painter.mix(a.glassLine, b.glassLine, t),
        glassHighlight = Painter.mix(a.glassHighlight, b.glassHighlight, t),
        glassShadow = Painter.mix(a.glassShadow, b.glassShadow, t), solid = Painter.mix(a.solid, b.solid, t),
        cta = Painter.mix(a.cta, b.cta, t), ctaInk = Painter.mix(a.ctaInk, b.ctaInk, t),
        toggleBg = Painter.mix(a.toggleBg, b.toggleBg, t), knob = Painter.mix(a.knob, b.knob, t),
        scrim = Painter.mix(a.scrim, b.scrim, t), scrimEnd = a.scrimEnd + (b.scrimEnd - a.scrimEnd) * t,
        cardShadow = Painter.mix(a.cardShadow, b.cardShadow, t), halo = Painter.mix(a.halo, b.halo, t),
        plain = Painter.mix(a.plain, b.plain, t), glowAlpha = a.glowAlpha + (b.glowAlpha - a.glowAlpha) * t,
        textShadow = Painter.mix(a.textShadow, b.textShadow, t),
    )

    companion object {
        const val COLUMNS = 5
        const val CARD_W = 160
        const val CARD_H = 90
        const val CARD_GAP = 16
        const val TOP_Y = 24
        const val TOP_H = 52
    }
}
