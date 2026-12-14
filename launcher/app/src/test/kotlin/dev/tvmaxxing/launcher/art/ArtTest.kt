package dev.tvmaxxing.launcher.art

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class ArtTest {
    private fun rgb(r: Int, g: Int, b: Int) = (0xFF shl 24) or (r shl 16) or (g shl 8) or b

    @Test
    fun aSmallRedLogoOnBlackWins() {
        val pixels = IntArray(576) { rgb(10, 10, 10) }
        for (i in 0 until 40) pixels[i] = rgb(229, 9, 20)
        val c = ColorPick.dominant(pixels)
        assertTrue((c shr 16 and 0xFF) > 200 && (c shr 8 and 0xFF) < 40)
    }

    @Test
    fun greyGivesTheNeutralColour() {
        assertEquals(ColorPick.NEUTRAL, ColorPick.dominant(IntArray(100) { rgb(128, 128, 128) }))
        assertEquals(ColorPick.NEUTRAL, ColorPick.dominant(IntArray(0)))
    }

    @Test
    fun blurSpreadsAPointAndKeepsAFlatImage() {
        val w = 9
        val flat = IntArray(w * w) { rgb(100, 150, 200) }
        Blur.gaussian(flat, w, w, 2f)
        assertTrue(flat.all { it == rgb(100, 150, 200) })
        val dot = IntArray(w * w) { rgb(0, 0, 0) }
        dot[4 * w + 4] = rgb(255, 255, 255)
        Blur.gaussian(dot, w, w, 2f)
        assertTrue((dot[4 * w + 4] and 0xFF) in 1..254)
        assertTrue((dot[4 * w + 5] and 0xFF) > 0)
    }
}
