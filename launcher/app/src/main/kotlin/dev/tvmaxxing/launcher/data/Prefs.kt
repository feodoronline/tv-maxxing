package dev.tvmaxxing.launcher.data

import android.content.Context
import android.content.SharedPreferences

enum class ThemeMode { AUTO, LIGHT, DARK }
enum class BackgroundMode { PHOTO, GLOW, PLAIN }
enum class PhotoSet { MIST_PEAK, AGAVE }
enum class CardStyle { BANNER, ICON }
enum class TextSize(val scale: Float, val displayScale: Float) {
    NORMAL(1.0f, 1.0f), LARGE(1.15f, 1.1f), EXTRA_LARGE(1.3f, 1.15f)
}

/** What the user can change (the Settings screen comes in L4). Defaults are those of docs/design.md. */
data class Settings(
    val theme: ThemeMode = ThemeMode.AUTO,
    /** Minutes after midnight when the automatic theme turns light, and dark. */
    val lightFrom: Int = 7 * 60,
    val darkFrom: Int = 20 * 60,
    val background: BackgroundMode = BackgroundMode.PHOTO,
    val photos: PhotoSet = PhotoSet.MIST_PEAK,
    val cards: CardStyle = CardStyle.BANNER,
    val textSize: TextSize = TextSize.NORMAL,
    val reducedMotion: Boolean = false,
    /** null: follow the TV's 12/24 h setting. */
    val clock24: Boolean? = null,
    val showDate: Boolean = true,
)

/** A temporary theme from the sun/moon toggle, valid until the next scheduled change. */
data class ThemeOverride(val dark: Boolean, val untilMillis: Long)

/** Settings, favourites and the theme override, in one small private preferences file. */
class Prefs(context: Context) {
    private val sp: SharedPreferences = context.getSharedPreferences("maxx", Context.MODE_PRIVATE)

    fun settings(): Settings {
        val d = Settings()
        return Settings(
            theme = enumOr(sp.getString("theme", null), d.theme),
            lightFrom = sp.getInt("light_from", d.lightFrom).coerceIn(0, MINUTES_PER_DAY - 1),
            darkFrom = sp.getInt("dark_from", d.darkFrom).coerceIn(0, MINUTES_PER_DAY - 1),
            background = enumOr(sp.getString("background", null), d.background),
            photos = enumOr(sp.getString("photos", null), d.photos),
            cards = enumOr(sp.getString("cards", null), d.cards),
            textSize = enumOr(sp.getString("text_size", null), d.textSize),
            reducedMotion = sp.getBoolean("reduced_motion", d.reducedMotion),
            clock24 = if (sp.contains("clock24")) sp.getBoolean("clock24", true) else null,
            showDate = sp.getBoolean("show_date", d.showDate),
        )
    }

    /** Favourites as "package/class" keys, in order; null until they were first chosen. */
    var favourites: List<String>?
        get() = sp.getString("favourites", null)?.split('\n')?.filter { it.isNotBlank() }
        set(value) = sp.edit().putString("favourites", value?.joinToString("\n")).apply()

    var themeOverride: ThemeOverride?
        get() = if (sp.contains("override_until")) {
            ThemeOverride(sp.getBoolean("override_dark", false), sp.getLong("override_until", 0))
        } else {
            null
        }
        set(value) {
            val e = sp.edit()
            if (value == null) {
                e.remove("override_dark").remove("override_until")
            } else {
                e.putBoolean("override_dark", value.dark).putLong("override_until", value.untilMillis)
            }
            e.apply()
        }

    private inline fun <reified T : Enum<T>> enumOr(name: String?, default: T): T =
        enumValues<T>().firstOrNull { it.name == name } ?: default

    companion object {
        const val MINUTES_PER_DAY = 24 * 60
    }
}
