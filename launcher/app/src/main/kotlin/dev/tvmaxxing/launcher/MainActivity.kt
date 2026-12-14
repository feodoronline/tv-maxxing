package dev.tvmaxxing.launcher

import android.app.Activity
import android.app.SearchManager
import android.content.ActivityNotFoundException
import android.content.BroadcastReceiver
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.LauncherApps
import android.content.res.Configuration
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.os.UserHandle
import android.provider.Settings as SystemSettings
import android.text.format.DateFormat
import android.util.Log
import dev.tvmaxxing.launcher.art.ArtworkLoader
import dev.tvmaxxing.launcher.art.Backdrop
import dev.tvmaxxing.launcher.art.BackdropLoader
import dev.tvmaxxing.launcher.data.AppEntry
import dev.tvmaxxing.launcher.data.AppRepository
import dev.tvmaxxing.launcher.data.BackgroundMode
import dev.tvmaxxing.launcher.data.Favourites
import dev.tvmaxxing.launcher.data.PhotoSet
import dev.tvmaxxing.launcher.data.Prefs
import dev.tvmaxxing.launcher.data.Settings
import dev.tvmaxxing.launcher.data.ThemeOverride
import dev.tvmaxxing.launcher.ui.HomeView
import dev.tvmaxxing.launcher.ui.ThemeSchedule
import dev.tvmaxxing.launcher.ui.Tile
import java.text.SimpleDateFormat
import java.util.Calendar
import java.util.Date
import java.util.concurrent.ExecutorService
import java.util.concurrent.Executors
import java.util.concurrent.RejectedExecutionException

/** The home screen. Survives configuration changes without being recreated (see the manifest). */
class MainActivity : Activity(), HomeView.Listener {

    private lateinit var home: HomeView
    private lateinit var prefs: Prefs
    private lateinit var artwork: ArtworkLoader
    private val worker: ExecutorService = Executors.newSingleThreadExecutor()
    /** Photos decode on their own thread, so the apps never wait for them. */
    private val photoWorker: ExecutorService = Executors.newSingleThreadExecutor()
    private val mainThread = Handler(Looper.getMainLooper())
    private val launcherApps by lazy { getSystemService(LauncherApps::class.java) }

    private var settings = Settings()
    private var dark: Boolean? = null
    private var backdropName: String? = null
    private var backdrop: Backdrop? = null
    /** The photo being decoded, so that a second request does not decode it again. */
    private var loadingName: String? = null

    /** Installs, removes and updates arrive here: no polling. */
    private val packagesChanged = object : LauncherApps.Callback() {
        override fun onPackageRemoved(packageName: String, user: UserHandle) = changed(packageName)
        override fun onPackageAdded(packageName: String, user: UserHandle) = changed(packageName)
        override fun onPackageChanged(packageName: String, user: UserHandle) = changed(packageName)
        override fun onPackagesAvailable(packageNames: Array<out String>, user: UserHandle, replacing: Boolean) =
            packageNames.forEach { changed(it) }
        override fun onPackagesUnavailable(packageNames: Array<out String>, user: UserHandle, replacing: Boolean) =
            packageNames.forEach { changed(it) }
    }

    /** The TV waking up is when the automatic theme may switch (never while the screen idles). */
    private val screenOn = object : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) = applyTheme(animate = false)
    }

    private val tick = object : Runnable {
        override fun run() {
            updateClock()
            val now = System.currentTimeMillis()
            mainThread.postDelayed(this, MINUTE - now % MINUTE + 50)
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        prefs = Prefs(this)
        artwork = ArtworkLoader(this)
        settings = prefs.settings()
        home = HomeView(this).also { it.listener = this; it.setSettings(settings) }
        setContentView(home)
        home.requestFocus()
        launcherApps.registerCallback(packagesChanged, mainThread)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            registerReceiver(screenOn, IntentFilter(Intent.ACTION_SCREEN_ON), RECEIVER_NOT_EXPORTED)
        } else {
            registerReceiver(screenOn, IntentFilter(Intent.ACTION_SCREEN_ON))
        }
        applyTheme(animate = false)
        reload()
    }

    override fun onStart() {
        super.onStart()
        settings = prefs.settings()
        home.setSettings(settings)
        applyTheme(animate = true)
        mainThread.removeCallbacks(tick)
        tick.run()
    }

    override fun onStop() {
        mainThread.removeCallbacks(tick)
        super.onStop()
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        if (intent.hasCategory(Intent.CATEGORY_HOME)) {
            home.goHome()
            applyTheme(animate = true)
        }
    }

    /**
     * The activity is never recreated (see the manifest), so a new language, density or font
     * size is applied here: labels, their order, the date and the text sizes.
     */
    override fun onConfigurationChanged(newConfig: Configuration) {
        super.onConfigurationChanged(newConfig)
        home.setSettings(settings)
        home.refreshText()
        updateClock()
        reload()
    }

    override fun onDestroy() {
        launcherApps.unregisterCallback(packagesChanged)
        unregisterReceiver(screenOn)
        mainThread.removeCallbacksAndMessages(null)
        worker.shutdownNow()
        photoWorker.shutdownNow()
        super.onDestroy()
    }

    // ------------------------------------------------------------------ apps

    private fun changed(packageName: String) {
        artwork.forget(packageName)
        reload()
    }

    /** Reads the apps, then the favourites' artwork (shown at once), then everyone else's. */
    private fun reload() {
        if (worker.isShutdown) return // a package event queued before onDestroy
        try {
            worker.execute {
                try {
                    val apps = AppRepository(this).load()
                    val saved = prefs.favourites
                    val favApps = if (saved == null) {
                        Favourites.defaults(apps).also { first -> prefs.favourites = first.map { Favourites.key(it) } }
                    } else {
                        Favourites.resolve(saved, apps)
                    }
                    val favTiles = favApps.map { Tile(it, artwork.load(it)) }
                    val known = favTiles.associateBy { it.app }
                    post(favTiles, apps.map { known[it] ?: Tile(it, null) })
                    post(favTiles, apps.map { known[it] ?: Tile(it, artwork.load(it)) })
                } catch (e: RuntimeException) {
                    // A failing package manager must not take the home screen down: keep the old
                    // list (or show an empty one, so the top bar works) and try again shortly.
                    Log.w(TAG, "could not read the installed apps", e)
                    mainThread.post { if (!isDestroyed && !home.hasApps()) home.setApps(emptyList(), emptyList()) }
                    mainThread.postDelayed({ reload() }, RETRY_MS)
                }
            }
        } catch (e: RejectedExecutionException) {
            Log.w(TAG, "reload after shutdown", e)
        }
    }

    private fun post(favourites: List<Tile>, all: List<Tile>) =
        mainThread.post { if (!isDestroyed) home.setApps(favourites, all) }

    // ------------------------------------------------------------------ theme and background

    /** Light or dark now, and the matching photo; the photo is decoded off the main thread. */
    private fun applyTheme(animate: Boolean) {
        val now = Calendar.getInstance()
        val minute = now.get(Calendar.HOUR_OF_DAY) * 60 + now.get(Calendar.MINUTE)
        val override = prefs.themeOverride?.takeIf { now.timeInMillis < it.untilMillis }
        if (override == null) prefs.themeOverride = null
        val d = ThemeSchedule.isDark(settings, minute, now.timeInMillis, override)
        val name = when {
            settings.background != BackgroundMode.PHOTO -> null
            !d -> "mist"
            settings.photos == PhotoSet.AGAVE -> "agave"
            else -> "peak"
        }
        if (d == dark && (name == backdropName || name == loadingName)) return
        dark = d
        if (name == null || name == backdropName) {
            if (name == null) {
                backdrop = null
                backdropName = null
            }
            loadingName = null
            home.setLook(d, backdrop, animate)
            return
        }
        if (name == loadingName) return
        loadingName = name
        // Until the photo is decoded, the plain colour of the right theme (never white at night).
        if (backdrop == null) home.setLook(d, null, animate = false)
        photoWorker.execute {
            val loaded = try {
                BackdropLoader.load(this, name)
            } catch (e: RuntimeException) {
                Log.w(TAG, "could not load the photo $name", e)
                null
            }
            mainThread.post {
                if (loadingName == name) loadingName = null
                if (isDestroyed || dark != d) return@post
                // The first photo fades in over the plain colour instead of appearing at once.
                val fade = animate || backdrop == null
                backdropName = if (loaded != null) name else null
                backdrop = loaded
                home.setLook(d, loaded, fade)
            }
        }
    }

    /** The sun/moon toggle: this theme until the next scheduled change, automatic stays on. */
    override fun onThemeToggle(dark: Boolean) {
        if (dark == this.dark) return
        val now = Calendar.getInstance()
        val minute = now.get(Calendar.HOUR_OF_DAY) * 60 + now.get(Calendar.MINUTE)
        val minutes = ThemeSchedule.minutesToNextSwitch(minute, settings.lightFrom, settings.darkFrom)
        val until = now.timeInMillis - now.timeInMillis % MINUTE + minutes * MINUTE
        prefs.themeOverride = ThemeOverride(dark, until)
        applyTheme(animate = true)
    }

    // ------------------------------------------------------------------ clock

    private fun updateClock() {
        val locale = resources.configuration.locales[0]
        val is24 = settings.clock24 ?: DateFormat.is24HourFormat(this)
        val now = Date()
        val time = SimpleDateFormat(if (is24) "HH:mm" else "h:mm", locale).format(now)
        val date = SimpleDateFormat(DateFormat.getBestDateTimePattern(locale, "EEEEdMMMM"), locale).format(now)
        home.setClock(time, date)
    }

    // ------------------------------------------------------------------ actions

    override fun onOpen(app: AppEntry) {
        val category = if (app.isTvApp) Intent.CATEGORY_LEANBACK_LAUNCHER else Intent.CATEGORY_LAUNCHER
        val intent = Intent(Intent.ACTION_MAIN)
            .addCategory(category)
            .setComponent(ComponentName(app.packageName, app.className))
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_RESET_TASK_IF_NEEDED)
        if (!start(intent)) home.showMessage(getString(R.string.cannot_open, app.label))
    }

    /** Voice search: the TV's assistant (as the remote's microphone), else the global search. */
    override fun onSearch() {
        val assist = Intent(Intent.ACTION_ASSIST)
            .putExtra(Intent.EXTRA_ASSIST_INPUT_HINT_KEYBOARD, false)
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        val global = Intent(SearchManager.INTENT_ACTION_GLOBAL_SEARCH).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        if (!start(assist) && !start(global)) home.showMessage(getString(R.string.search_unavailable))
    }

    /** L3: the TV's own settings. The launcher's Settings panel replaces this in L4. */
    override fun onSettings() {
        if (!start(Intent(SystemSettings.ACTION_SETTINGS).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))) {
            home.showMessage(getString(R.string.cannot_open, getString(R.string.settings)))
        }
    }

    private fun start(intent: Intent): Boolean = try {
        startActivity(intent)
        true
    } catch (e: ActivityNotFoundException) {
        false
    } catch (e: SecurityException) {
        false
    }

    private companion object {
        const val TAG = "MaxxLauncher"
        const val MINUTE = 60_000L
        const val RETRY_MS = 5_000L
    }
}
