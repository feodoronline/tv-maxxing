package dev.tvmaxxing.launcher.data

import org.junit.Assert.assertEquals
import org.junit.Test
import java.util.Locale

class AppListTest {
    private fun app(label: String, pkg: String, tv: Boolean) = AppEntry(label, pkg, "$pkg.Main", tv)

    @Test
    fun oneEntryPerPackagePreferringTheTvOne() {
        val tv = listOf(app("Netflix", "com.netflix.ninja", tv = true))
        val other = listOf(app("Netflix", "com.netflix.ninja", tv = false), app("Files", "a.files", tv = false))
        val merged = AppList.merge(tv, other, "dev.tvmaxxing.launcher", Locale.ENGLISH)
        assertEquals(listOf("Files", "Netflix"), merged.map { it.label })
        assertEquals(true, merged.first { it.packageName == "com.netflix.ninja" }.isTvApp)
    }

    @Test
    fun keepsEveryTvEntryOfAPackage() {
        val tv = listOf(
            AppEntry("Sony Music", "sony", "sony.Music", true),
            AppEntry("Sony Radio", "sony", "sony.Radio", true),
        )
        val other = listOf(AppEntry("Sony phone", "sony", "sony.Phone", false), AppEntry("A", "a", "a.Main", false))
        val merged = AppList.merge(tv, other, "self", Locale.ENGLISH)
        assertEquals(listOf("A", "Sony Music", "Sony Radio"), merged.map { it.label })
    }

    @Test
    fun leavesItselfOut() {
        val tv = listOf(app("Maxx Launcher", "dev.tvmaxxing.launcher", tv = true), app("YouTube", "yt", tv = true))
        assertEquals(listOf("YouTube"), AppList.merge(tv, emptyList(), "dev.tvmaxxing.launcher", Locale.ENGLISH).map { it.label })
    }

    @Test
    fun sortsTheWayTheLanguageDoes() {
        val apps = listOf(app("Zeta", "z", true), app("Ábaco", "a", true), app("apple", "b", true), app("Яндекс", "y", true), app("Видео", "v", true))
        val es = AppList.merge(apps, emptyList(), "self", Locale.forLanguageTag("es")).map { it.label }
        assertEquals(listOf("Ábaco", "apple", "Zeta", "Видео", "Яндекс"), es)
    }
}
