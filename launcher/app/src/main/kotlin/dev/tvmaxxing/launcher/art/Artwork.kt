package dev.tvmaxxing.launcher.art

import android.content.ComponentName
import android.content.Context
import android.content.pm.PackageManager
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.drawable.Drawable
import dev.tvmaxxing.launcher.data.AppEntry
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt

/** What a card shows: the banner if the app has one, its icon, and its main colour. */
class AppArt(val banner: Bitmap?, val icon: Bitmap, val color: Int)

/**
 * Renders each app's banner and icon once, at the exact size a card draws them (no scaling while
 * drawing), and works out its main colour. Thread-safe; call [load] off the main thread.
 */
class ArtworkLoader(context: Context) {
    private val pm = context.packageManager
    private val density = context.resources.displayMetrics.density
    private val cache = HashMap<String, AppArt>()

    fun load(app: AppEntry): AppArt {
        val key = app.packageName + "/" + app.className
        synchronized(cache) { cache[key]?.let { return it } }
        val component = ComponentName(app.packageName, app.className)
        val bannerDrawable = if (app.isTvApp) {
            try {
                pm.getActivityBanner(component) ?: pm.getApplicationBanner(app.packageName)
            } catch (e: PackageManager.NameNotFoundException) {
                null
            }
        } else {
            null
        }
        val banner = bannerDrawable?.let { render(it, px(CARD_W), px(CARD_H)) }
        val iconDrawable = try {
            pm.getActivityIcon(component)
        } catch (e: PackageManager.NameNotFoundException) {
            pm.defaultActivityIcon
        }
        val icon = render(iconDrawable, px(ICON), px(ICON))
        val sample = Bitmap.createScaledBitmap(banner ?: icon, 32, 18, true)
        val pixels = IntArray(sample.width * sample.height)
        sample.getPixels(pixels, 0, sample.width, 0, 0, sample.width, sample.height)
        sample.recycle()
        val art = AppArt(banner, icon, ColorPick.dominant(pixels))
        synchronized(cache) { cache[key] = art }
        return art
    }

    /** Forget an app's artwork (it was updated or removed). */
    fun forget(packageName: String) = synchronized(cache) {
        cache.keys.removeAll { it.substringBefore('/') == packageName }
    }

    private fun px(dp: Int) = (dp * density).roundToInt()

    private fun render(drawable: Drawable, w: Int, h: Int): Bitmap {
        val bitmap = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888)
        drawable.setBounds(0, 0, w, h)
        drawable.draw(Canvas(bitmap))
        return bitmap
    }

    companion object {
        const val CARD_W = 160
        const val CARD_H = 90
        const val ICON = 40
    }
}

/** The main colour of an image. Pure logic (no Android classes), unit tested. */
object ColorPick {
    /** Used when an image has no colour of its own (black, white or grey). */
    const val NEUTRAL = 0xFF8A8F98.toInt()

    /**
     * The average colour of the strongest hue family: pixels are grouped by hue in 12 families,
     * each weighted by saturation × brightness, so a small red logo on a black banner still wins.
     */
    fun dominant(pixels: IntArray): Int {
        val weight = DoubleArray(12)
        val r = DoubleArray(12)
        val g = DoubleArray(12)
        val b = DoubleArray(12)
        for (p in pixels) {
            if ((p ushr 24) < 128) continue
            val pr = (p shr 16) and 0xFF
            val pg = (p shr 8) and 0xFF
            val pb = p and 0xFF
            val hi = max(pr, max(pg, pb))
            val lo = min(pr, min(pg, pb))
            if (hi == 0) continue
            val sat = (hi - lo) / hi.toDouble()
            val value = hi / 255.0
            if (sat < 0.25 || value < 0.2) continue
            val bucket = (hue(pr, pg, pb, hi, lo) / 30.0).toInt().coerceIn(0, 11)
            val w = sat * value
            weight[bucket] += w
            r[bucket] += pr * w
            g[bucket] += pg * w
            b[bucket] += pb * w
        }
        val best = weight.indices.maxByOrNull { weight[it] } ?: return NEUTRAL
        if (weight[best] <= 0.0 || weight[best] < pixels.size * 0.01) return NEUTRAL
        val w = weight[best]
        return (0xFF shl 24) or
            ((r[best] / w).roundToInt() shl 16) or
            ((g[best] / w).roundToInt() shl 8) or
            (b[best] / w).roundToInt()
    }

    private fun hue(r: Int, g: Int, b: Int, hi: Int, lo: Int): Double {
        val d = (hi - lo).toDouble()
        val h = when (hi) {
            r -> ((g - b) / d) % 6
            g -> (b - r) / d + 2
            else -> (r - g) / d + 4
        } * 60
        return if (h < 0) h + 360 else h
    }
}
