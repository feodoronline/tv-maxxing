package dev.tvmaxxing.launcher.data

import android.content.Context
import android.content.Intent
import java.text.Collator
import java.util.Locale

/** An app the launcher can open. */
data class AppEntry(
    val label: String,
    val packageName: String,
    val className: String,
    /** True when it has a TV (leanback) entry point, the one TV apps expect to be opened with. */
    val isTvApp: Boolean,
)

/** The list logic, kept free of Android classes so it can be unit tested. */
object AppList {
    /**
     * Every TV entry point, plus the ordinary entry points of packages that have no TV one,
     * without the launcher itself and without duplicates, sorted by label the way the given
     * language sorts.
     */
    fun merge(tv: List<AppEntry>, other: List<AppEntry>, self: String, locale: Locale): List<AppEntry> {
        val tvPackages = tv.mapTo(HashSet()) { it.packageName }
        val all = tv + other.filter { it.packageName !in tvPackages }
        val unique = all.filter { it.packageName != self }.distinctBy { it.packageName to it.className }
        val collator = Collator.getInstance(locale)
        return unique.sortedWith(compareBy(collator) { it.label })
    }
}

/** Reads the installed apps from the package manager. Slow (labels): call it off the main thread. */
class AppRepository(private val context: Context) {
    fun load(): List<AppEntry> {
        val pm = context.packageManager
        fun query(category: String, tv: Boolean): List<AppEntry> {
            val intent = Intent(Intent.ACTION_MAIN).addCategory(category)
            @Suppress("DEPRECATION") // the flags overload is API 33+; this one works everywhere
            val found = pm.queryIntentActivities(intent, 0)
            return found.map {
                AppEntry(it.loadLabel(pm).toString().trim(), it.activityInfo.packageName, it.activityInfo.name, tv)
            }
        }
        return AppList.merge(
            query(Intent.CATEGORY_LEANBACK_LAUNCHER, tv = true),
            query(Intent.CATEGORY_LAUNCHER, tv = false),
            context.packageName,
            context.resources.configuration.locales[0],
        )
    }
}
