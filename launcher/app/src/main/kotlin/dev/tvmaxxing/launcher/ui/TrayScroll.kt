package dev.tvmaxxing.launcher.ui

/** Which favourite the tray shows first (docs/design.md §7, "Scrolling"). Pure logic, unit tested. */
object TrayScroll {
    /**
     * Keeps the focused card out of the last visible slot unless it is the last favourite, and
     * never leaves empty slots while there are cards to fill them.
     */
    fun start(current: Int, focus: Int, count: Int, visible: Int = 5): Int {
        if (count <= visible) return 0
        val last = count - 1
        var s = current.coerceIn(0, count - visible)
        if (focus < s) s = focus
        if (focus - s > visible - 2 && focus < last) s = focus - (visible - 2)
        if (focus == last) s = count - visible
        return s.coerceIn(0, count - visible)
    }
}
