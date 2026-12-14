package dev.tvmaxxing.launcher.data

/** Which apps are favourites. Pure logic, unit tested. */
object Favourites {
    /** First run: these, in this order, when installed (docs/design.md, "States"). */
    val DEFAULT_PACKAGES = listOf(
        listOf("com.netflix.ninja"),
        listOf("com.google.android.youtube.tv", "com.google.android.youtube.tvunplugged"),
        listOf("com.wbd.stream", "com.hbo.hbonow"),
        listOf("com.amazon.amazonvideo.livingroom"),
        listOf("com.disney.disneyplus"),
        listOf("com.apple.atve.androidtv.appletv"),
    )
    const val MAX_DEFAULTS = 6

    fun key(app: AppEntry) = app.packageName + "/" + app.className

    /** The first-run favourites among the installed apps. */
    fun defaults(installed: List<AppEntry>): List<AppEntry> =
        DEFAULT_PACKAGES.mapNotNull { names ->
            names.firstNotNullOfOrNull { name ->
                installed.firstOrNull { it.packageName == name && it.isTvApp }
                    ?: installed.firstOrNull { it.packageName == name }
            }
        }.take(MAX_DEFAULTS)

    /**
     * The saved favourites that are still installed, in their saved order. An app whose entry
     * point changed (same package, new class) is kept.
     */
    fun resolve(saved: List<String>, installed: List<AppEntry>): List<AppEntry> {
        val byKey = installed.associateBy { key(it) }
        val seen = HashSet<String>()
        return saved.mapNotNull { k ->
            byKey[k] ?: installed.firstOrNull { it.packageName == k.substringBefore('/') }
        }.filter { seen.add(key(it)) }
    }
}
