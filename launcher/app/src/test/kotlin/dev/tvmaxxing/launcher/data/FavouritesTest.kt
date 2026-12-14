package dev.tvmaxxing.launcher.data

import org.junit.Assert.assertEquals
import org.junit.Test

class FavouritesTest {
    private fun app(pkg: String, tv: Boolean = true, cls: String = "$pkg.Main") = AppEntry(pkg, pkg, cls, tv)

    @Test
    fun firstRunPicksTheKnownAppsInOrder() {
        val installed = listOf(
            app("com.apple.atve.androidtv.appletv"), app("a.other"), app("com.netflix.ninja"),
            app("com.wbd.stream"), app("com.google.android.youtube.tv"),
        )
        assertEquals(
            listOf("com.netflix.ninja", "com.google.android.youtube.tv", "com.wbd.stream", "com.apple.atve.androidtv.appletv"),
            Favourites.defaults(installed).map { it.packageName },
        )
        assertEquals(emptyList<AppEntry>(), Favourites.defaults(listOf(app("a.other"))))
    }

    @Test
    fun savedFavouritesKeepTheirOrderAndDropRemovedApps() {
        val installed = listOf(app("a"), app("b"), app("c", cls = "c.NewMain"))
        val saved = listOf("c/c.OldMain", "gone/gone.Main", "a/a.Main", "a/a.Main")
        assertEquals(listOf("c", "a"), Favourites.resolve(saved, installed).map { it.packageName })
    }
}
