package dev.tvmaxxing.launcher.art

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Canvas
import android.graphics.ColorMatrix
import android.graphics.ColorMatrixColorFilter
import android.graphics.Paint

/**
 * A background photo and its frosted copy. [photo] is drawn full screen; [frosted] is small (1/8)
 * and drawn scaled up behind glass panels, which looks the same as blurring at full size and costs
 * nothing per frame. Both are computed once, when the photo is chosen.
 */
class Backdrop(val photo: Bitmap, val frosted: Bitmap)

object BackdropLoader {
    /** Gaussian σ of the frost at full size, in px of a 1920-wide photo (24 dp at density 2 = 48 px). */
    private const val SIGMA_FULL_PX = 48f
    private const val SCALE = 8
    private const val SATURATION = 1.6f

    fun load(context: Context, name: String): Backdrop {
        val path = "photos/$name.webp"
        val photo = context.assets.open(path).use { stream ->
            BitmapFactory.decodeStream(stream, null, BitmapFactory.Options().apply {
                // Kept on the GPU: it is only ever drawn, never read.
                inPreferredConfig = Bitmap.Config.HARDWARE
            })
        } ?: error("cannot decode $path")
        val small = context.assets.open(path).use { stream ->
            BitmapFactory.decodeStream(stream, null, BitmapFactory.Options().apply {
                inSampleSize = SCALE
                inPreferredConfig = Bitmap.Config.ARGB_8888
                inMutable = true
            })
        } ?: error("cannot decode $path")
        val pixels = IntArray(small.width * small.height)
        small.getPixels(pixels, 0, small.width, 0, 0, small.width, small.height)
        Blur.gaussian(pixels, small.width, small.height, SIGMA_FULL_PX / SCALE)
        small.setPixels(pixels, 0, small.width, 0, 0, small.width, small.height)
        val frosted = Bitmap.createBitmap(small.width, small.height, Bitmap.Config.ARGB_8888)
        val saturate = Paint(Paint.FILTER_BITMAP_FLAG).apply {
            colorFilter = ColorMatrixColorFilter(ColorMatrix().apply { setSaturation(SATURATION) })
        }
        Canvas(frosted).drawBitmap(small, 0f, 0f, saturate)
        small.recycle()
        return Backdrop(photo, frosted)
    }
}

/** A Gaussian blur approximated by three box blurs. Pure logic, unit tested. */
object Blur {
    fun gaussian(pixels: IntArray, w: Int, h: Int, sigma: Float) {
        // Box radius whose three passes give the requested σ (standard approximation).
        val radius = ((Math.sqrt(12.0 * sigma * sigma / 3 + 1) - 1) / 2).toInt().coerceAtLeast(1)
        val tmp = IntArray(pixels.size)
        repeat(3) {
            boxHorizontal(pixels, tmp, w, h, radius)
            boxVertical(tmp, pixels, w, h, radius)
        }
    }

    private fun boxHorizontal(src: IntArray, dst: IntArray, w: Int, h: Int, r: Int) {
        for (y in 0 until h) {
            val row = y * w
            for (x in 0 until w) {
                var a = 0; var rr = 0; var gg = 0; var bb = 0
                for (k in -r..r) {
                    val p = src[row + (x + k).coerceIn(0, w - 1)]
                    a += p ushr 24; rr += (p shr 16) and 0xFF; gg += (p shr 8) and 0xFF; bb += p and 0xFF
                }
                val n = 2 * r + 1
                dst[row + x] = ((a / n) shl 24) or ((rr / n) shl 16) or ((gg / n) shl 8) or (bb / n)
            }
        }
    }

    private fun boxVertical(src: IntArray, dst: IntArray, w: Int, h: Int, r: Int) {
        for (x in 0 until w) {
            for (y in 0 until h) {
                var a = 0; var rr = 0; var gg = 0; var bb = 0
                for (k in -r..r) {
                    val p = src[(y + k).coerceIn(0, h - 1) * w + x]
                    a += p ushr 24; rr += (p shr 16) and 0xFF; gg += (p shr 8) and 0xFF; bb += p and 0xFF
                }
                val n = 2 * r + 1
                dst[y * w + x] = ((a / n) shl 24) or ((rr / n) shl 16) or ((gg / n) shl 8) or (bb / n)
            }
        }
    }
}
