package dev.tvmaxxing.launcher.ui

import android.graphics.Bitmap
import android.graphics.BitmapShader
import android.graphics.Canvas
import android.graphics.Matrix
import android.graphics.Paint
import android.graphics.RectF
import android.graphics.Shader
import android.text.TextPaint
import android.text.TextUtils
import dev.tvmaxxing.launcher.art.AppArt

/**
 * Drawing helpers shared by the screens. Everything is in px; [dp] converts. Paints and objects
 * are reused, so drawing a frame allocates nothing.
 */
class Painter(private val dp: Float) {
    private val fill = Paint(Paint.ANTI_ALIAS_FLAG)
    private val stroke = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.STROKE }
    private val shadow = Paint(Paint.ANTI_ALIAS_FLAG)
    private val frost = Paint(Paint.ANTI_ALIAS_FLAG or Paint.FILTER_BITMAP_FLAG)
    private val bitmapPaint = Paint(Paint.ANTI_ALIAS_FLAG or Paint.FILTER_BITMAP_FLAG)
    private val shaderMatrix = Matrix()
    private val tmp = RectF()
    private val bannerShaders = java.util.WeakHashMap<Bitmap, BitmapShader>()

    /** The frosted backdrop behind every glass panel, scaled to a [width]×[height] screen. */
    fun setFrost(frosted: Bitmap?, width: Int, height: Int) {
        if (frosted == null || width == 0) {
            frost.shader = null
            return
        }
        frost.shader = BitmapShader(frosted, Shader.TileMode.CLAMP, Shader.TileMode.CLAMP).apply {
            shaderMatrix.setScale(width / frosted.width.toFloat(), height / frosted.height.toFloat())
            setLocalMatrix(shaderMatrix)
        }
    }

    /** A frosted-glass panel (docs/design.md §5). */
    fun glass(c: Canvas, r: RectF, radius: Float, p: Palette, alpha: Int = 255) {
        // The shadow is cast by an opaque shape, then covered: by the frosted photo, or (no photo)
        // the shape itself is the plain background colour under the tint.
        shadow.color = scaleAlpha(p.plain, alpha)
        shadow.setShadowLayer(30 * dp, 0f, 10 * dp, scaleAlpha(p.glassShadow, alpha))
        c.drawRoundRect(r, radius, radius, shadow)
        if (frost.shader != null) {
            frost.alpha = alpha
            c.drawRoundRect(r, radius, radius, frost)
        }
        fill.color = scaleAlpha(p.glass, alpha)
        c.drawRoundRect(r, radius, radius, fill)
        stroke.strokeWidth = 1 * dp
        stroke.color = scaleAlpha(p.glassLine, alpha)
        tmp.set(r.left + 0.5f * dp, r.top + 0.5f * dp, r.right - 0.5f * dp, r.bottom - 0.5f * dp)
        c.drawRoundRect(tmp, radius, radius, stroke)
        // The highlight along the top edge, inside the border.
        c.save()
        c.clipRect(r.left, r.top, r.right, r.top + radius * 0.6f)
        stroke.color = scaleAlpha(p.glassHighlight, alpha)
        tmp.set(r.left + 1.5f * dp, r.top + 1.5f * dp, r.right - 1.5f * dp, r.bottom - 1.5f * dp)
        c.drawRoundRect(tmp, radius - dp, radius - dp, stroke)
        c.restore()
    }

    /** A plain filled rounded rect. */
    fun pill(c: Canvas, r: RectF, color: Int) {
        fill.color = color
        c.drawRoundRect(r, r.height() / 2, r.height() / 2, fill)
    }

    fun ring(c: Canvas, r: RectF, radius: Float, width: Float, color: Int) {
        stroke.strokeWidth = width
        stroke.color = color
        c.drawRoundRect(r, radius, radius, stroke)
    }

    /**
     * An app card at its rest size [r], grown by [lift] (0 at rest, 1 focused): scale ×1.1, a
     * white ring, a soft halo and a large shadow (docs/design.md §7, "App card").
     */
    fun card(
        c: Canvas, r: RectF, art: AppArt?, name: String?, iconStyle: Boolean, lift: Float, p: Palette,
        nameText: TextPaint, alpha: Int = 255,
    ) {
        val radius = 14 * dp
        c.save()
        val s = 1f + 0.1f * lift
        c.scale(s, s, r.centerX(), r.centerY())
        // Shadow: from rest (y 2, blur 7) to focused (y 18, blur 38).
        val blur = (7 + 31 * lift) * dp
        val dy = (2 + 16 * lift) * dp
        val shadowColor = if (lift > 0f) mix(p.cardShadow, 0x66000000, lift) else p.cardShadow
        // Cast by an opaque shape slightly inside the card, so the card covers it.
        shadow.color = scaleAlpha(0xFF000000.toInt(), alpha)
        shadow.setShadowLayer(blur, 0f, dy, scaleAlpha(shadowColor, alpha))
        tmp.set(r.left + 3 * dp, r.top + 3 * dp, r.right - 3 * dp, r.bottom - 3 * dp)
        c.drawRoundRect(tmp, radius, radius, shadow)

        val banner = art?.banner
        if (banner != null && !iconStyle) {
            val shader = bannerShaders.getOrPut(banner) {
                BitmapShader(banner, Shader.TileMode.CLAMP, Shader.TileMode.CLAMP)
            }
            shaderMatrix.setScale(r.width() / banner.width, r.height() / banner.height)
            shaderMatrix.postTranslate(r.left, r.top)
            shader.setLocalMatrix(shaderMatrix)
            bitmapPaint.shader = shader
            bitmapPaint.alpha = alpha
            c.drawRoundRect(r, radius, radius, bitmapPaint)
            bitmapPaint.shader = null
        } else {
            fill.color = scaleAlpha(0xEBFFFFFF.toInt(), alpha)
            c.drawRoundRect(r, radius, radius, fill)
            // Icon style: the icon and, unless the name is written elsewhere, the name under it.
            val icon = art?.icon
            val size = (if (name == null) 48 else 40) * dp
            val top = if (name == null) r.centerY() - size / 2 else r.top + (r.height() - size - 8 * dp - nameText.textSize) / 2
            if (icon != null) {
                tmp.set(r.centerX() - size / 2, top, r.centerX() + size / 2, top + size)
                bitmapPaint.alpha = alpha
                c.drawBitmap(icon, null, tmp, bitmapPaint)
            }
            if (name != null) {
                nameText.color = scaleAlpha(0xFF15171A.toInt(), alpha)
                val label = ellipsize(name, nameText, r.width() - 16 * dp)
                c.drawText(label, r.centerX() - nameText.measureText(label) / 2, top + size + 8 * dp + nameText.textSize * 0.8f, nameText)
            }
        }
        if (lift > 0f) {
            val a = (lift * alpha).toInt()
            tmp.set(r.left - 5 * dp, r.top - 5 * dp, r.right + 5 * dp, r.bottom + 5 * dp)
            ring(c, tmp, radius + 5 * dp, 7 * dp, scaleAlpha(p.halo, a))
            tmp.set(r.left - 1.5f * dp, r.top - 1.5f * dp, r.right + 1.5f * dp, r.bottom + 1.5f * dp)
            ring(c, tmp, radius + 1.5f * dp, 3 * dp, scaleAlpha(0xFFFFFFFF.toInt(), a))
        }
        c.restore()
    }

    companion object {
        fun ellipsize(text: String, paint: TextPaint, width: Float): String =
            TextUtils.ellipsize(text, paint, width, TextUtils.TruncateAt.END).toString()

        fun scaleAlpha(color: Int, alpha: Int): Int {
            val a = ((color ushr 24) * alpha) / 255
            return (a shl 24) or (color and 0x00FFFFFF)
        }

        /** Linear mix of two ARGB colours, t from 0 (a) to 1 (b). */
        fun mix(a: Int, b: Int, t: Float): Int {
            fun ch(shift: Int) = (((a ushr shift) and 0xFF) + (((b ushr shift) and 0xFF) - ((a ushr shift) and 0xFF)) * t).toInt()
            return (ch(24) shl 24) or (ch(16) shl 16) or (ch(8) shl 8) or ch(0)
        }
    }
}
