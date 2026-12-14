package dev.tvmaxxing.launcher.ui

import android.content.Context
import android.graphics.Paint
import android.graphics.Typeface
import android.text.TextPaint
import dev.tvmaxxing.launcher.R
import dev.tvmaxxing.launcher.data.TextSize

/** The colour tokens of docs/design.md §3, for one theme. */
data class Palette(
    val ink: Int,
    val ink2: Int,
    val glass: Int,
    val glassLine: Int,
    val glassHighlight: Int,
    val glassShadow: Int,
    val solid: Int,
    val cta: Int,
    val ctaInk: Int,
    val toggleBg: Int,
    val knob: Int,
    val scrim: Int,
    /** Where the scrim has faded out, as a fraction of the screen width. */
    val scrimEnd: Float,
    val cardShadow: Int,
    val halo: Int,
    val plain: Int,
    val glowAlpha: Float,
    /** A soft glow under text that sits on the photo, so it stays readable on any part of it. */
    val textShadow: Int,
) {
    companion object {
        val LIGHT = Palette(
            ink = 0xFF15171A.toInt(), ink2 = 0xB815171A.toInt(),
            glass = 0xB3FFFFFF.toInt(), glassLine = 0xB3FFFFFF.toInt(), glassHighlight = 0xD9FFFFFF.toInt(),
            glassShadow = 0x24141E28, solid = 0xF0FAFAFC.toInt(),
            cta = 0xFF15171A.toInt(), ctaInk = 0xFFFFFFFF.toInt(),
            toggleBg = 0x1415171A, knob = 0xFFFFFFFF.toInt(),
            scrim = 0xD9FFFFFF.toInt(), scrimEnd = 0.80f,
            cardShadow = 0x2E141E28, halo = 0x408CAAFF, plain = 0xFFF2F1EE.toInt(), glowAlpha = 0.22f,
            textShadow = 0xCCFFFFFF.toInt(),
        )
        val DARK = Palette(
            ink = 0xFFF5F6F8.toInt(), ink2 = 0xBDF5F6F8.toInt(),
            glass = 0x6B16181E, glassLine = 0x29FFFFFF, glassHighlight = 0x24FFFFFF,
            glassShadow = 0x4D000000, solid = 0xEB282A32.toInt(),
            cta = 0xFFF5F6F8.toInt(), ctaInk = 0xFF15171A.toInt(),
            toggleBg = 0x40000000, knob = 0x3DFFFFFF,
            scrim = 0x99000000.toInt(), scrimEnd = 0.75f,
            cardShadow = 0x59000000, halo = 0x38AAC3FF, plain = 0xFF111114.toInt(), glowAlpha = 0.34f,
            textShadow = 0xB3000000.toInt(),
        )
    }
}

/** The fonts of docs/design.md §6, and paints for each text style at the current sizes. */
class Type(context: Context) {
    val interMedium: Typeface = context.resources.getFont(R.font.inter_medium)
    val interSemiBold: Typeface = context.resources.getFont(R.font.inter_semibold)
    val tightSemiBold: Typeface = context.resources.getFont(R.font.inter_tight_semibold)
    val tightBold: Typeface = context.resources.getFont(R.font.inter_tight_bold)

    val display = text(tightSemiBold, -0.035f)
    val title = text(tightSemiBold, -0.03f)
    val clock = text(tightSemiBold, -0.01f).apply { fontFeatureSettings = "tnum" }
    val body = text(interMedium)
    val value = text(interMedium)
    val button = text(interSemiBold)
    val small = text(interMedium)
    val smallBold = text(interSemiBold)
    val kicker = text(interSemiBold, 0.16f)

    /** Sizes in px from sp, the screen density, the TV's font scale and the text size setting. */
    fun resize(spPx: Float, size: TextSize) {
        val s = spPx * size.scale
        val d = spPx * size.displayScale
        display.textSize = 76 * d
        title.textSize = 40 * d
        clock.textSize = 21 * s
        body.textSize = 16 * s
        value.textSize = 15 * s
        button.textSize = 15 * s
        small.textSize = 13 * s
        smallBold.textSize = 14 * s
        kicker.textSize = 13 * s
    }

    private fun text(face: Typeface, tracking: Float = 0f) = TextPaint(Paint.ANTI_ALIAS_FLAG or Paint.SUBPIXEL_TEXT_FLAG).apply {
        typeface = face
        letterSpacing = tracking
    }
}
