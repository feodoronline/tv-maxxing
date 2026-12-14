package dev.tvmaxxing.launcher

import android.app.Activity
import android.content.ActivityNotFoundException
import android.content.ComponentName
import android.content.Intent
import android.content.pm.LauncherApps
import android.content.res.Configuration
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.os.UserHandle
import android.util.Log
import android.widget.Toast
import java.util.concurrent.ExecutorService
import java.util.concurrent.Executors
import java.util.concurrent.RejectedExecutionException

/** The home screen. Survives configuration changes without being recreated (see the manifest). */
class MainActivity : Activity() {

    private lateinit var home: HomeView
    private val worker: ExecutorService = Executors.newSingleThreadExecutor()
    private val mainThread = Handler(Looper.getMainLooper())
    private val launcherApps by lazy { getSystemService(LauncherApps::class.java) }

    /** Installs, removes and updates arrive here: no polling. */
    private val packagesChanged = object : LauncherApps.Callback() {
        override fun onPackageRemoved(packageName: String, user: UserHandle) = reload()
        override fun onPackageAdded(packageName: String, user: UserHandle) = reload()
        override fun onPackageChanged(packageName: String, user: UserHandle) = reload()
        override fun onPackagesAvailable(packageNames: Array<out String>, user: UserHandle, replacing: Boolean) = reload()
        override fun onPackagesUnavailable(packageNames: Array<out String>, user: UserHandle, replacing: Boolean) = reload()
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        home = HomeView(this).also { it.onOpen = ::open }
        setContentView(home)
        home.requestFocus()
        launcherApps.registerCallback(packagesChanged, mainThread)
        reload()
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        if (intent.hasCategory(Intent.CATEGORY_HOME)) home.focusFirst()
    }

    /**
     * The activity is never recreated (see the manifest), so a new language, density or font
     * size is applied here: labels and their order are read again and the sizes recomputed.
     */
    override fun onConfigurationChanged(newConfig: Configuration) {
        super.onConfigurationChanged(newConfig)
        home.updateMetrics()
        reload()
    }

    override fun onDestroy() {
        launcherApps.unregisterCallback(packagesChanged)
        worker.shutdownNow()
        super.onDestroy()
    }

    private fun reload() {
        if (worker.isShutdown) return // a package event queued before onDestroy
        try {
            worker.execute {
                // A failing package manager must not take the home screen down: keep the old list.
                val apps = try {
                    AppRepository(this).load()
                } catch (e: RuntimeException) {
                    Log.w(TAG, "could not read the installed apps", e)
                    null
                }
                if (apps != null) mainThread.post { if (!isDestroyed) home.apps = apps }
            }
        } catch (e: RejectedExecutionException) {
            Log.w(TAG, "reload after shutdown", e)
        }
    }

    private fun open(app: AppEntry) {
        val category = if (app.isTvApp) Intent.CATEGORY_LEANBACK_LAUNCHER else Intent.CATEGORY_LAUNCHER
        val intent = Intent(Intent.ACTION_MAIN)
            .addCategory(category)
            .setComponent(ComponentName(app.packageName, app.className))
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_RESET_TASK_IF_NEEDED)
        try {
            startActivity(intent)
        } catch (e: ActivityNotFoundException) {
            Toast.makeText(this, getString(R.string.cannot_open, app.label), Toast.LENGTH_SHORT).show()
        } catch (e: SecurityException) {
            Toast.makeText(this, getString(R.string.cannot_open, app.label), Toast.LENGTH_SHORT).show()
        }
    }

    private companion object {
        const val TAG = "MaxxLauncher"
    }
}
