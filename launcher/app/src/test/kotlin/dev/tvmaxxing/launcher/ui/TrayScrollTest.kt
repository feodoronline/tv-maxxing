package dev.tvmaxxing.launcher.ui

import org.junit.Assert.assertEquals
import org.junit.Test

class TrayScrollTest {
    @Test
    fun aRowThatFitsNeverScrolls() {
        for (focus in 0 until 5) assertEquals(0, TrayScroll.start(0, focus, 5))
        // Favourites dropped from 8 to 3 while scrolled: back to the first card.
        assertEquals(0, TrayScroll.start(3, 1, 3))
    }

    @Test
    fun theFocusNeverSitsInTheFifthSlotUnlessLast() {
        assertEquals(0, TrayScroll.start(0, 3, 8)) // 4th slot: no scroll yet
        assertEquals(1, TrayScroll.start(0, 4, 8)) // would be 5th: scroll one
        assertEquals(3, TrayScroll.start(1, 7, 8)) // the last one may sit in the 5th slot
        assertEquals(2, TrayScroll.start(3, 2, 8)) // moving left past the first visible
    }
}
