package dev.tvmaxxing.launcher.ui

import dev.tvmaxxing.launcher.data.Settings
import dev.tvmaxxing.launcher.data.ThemeMode
import dev.tvmaxxing.launcher.data.ThemeOverride

/** Light or dark at a given time. Pure logic, unit tested. */
object ThemeSchedule {
    private const val DAY = 24 * 60

    /** Automatic: light from [lightFrom] (inclusive) to [darkFrom] (exclusive), across midnight too. */
    fun scheduledDark(minuteOfDay: Int, lightFrom: Int, darkFrom: Int): Boolean = when {
        lightFrom == darkFrom -> false
        lightFrom < darkFrom -> minuteOfDay !in lightFrom until darkFrom
        else -> minuteOfDay in darkFrom until lightFrom
    }

    /**
     * Whether the theme is dark now. The sun/moon toggle wins until its deadline (the next
     * scheduled change), then the schedule takes over again.
     */
    fun isDark(settings: Settings, minuteOfDay: Int, nowMillis: Long, override: ThemeOverride?): Boolean =
        when (settings.theme) {
            ThemeMode.LIGHT -> override?.takeIf { nowMillis < it.untilMillis }?.dark ?: false
            ThemeMode.DARK -> override?.takeIf { nowMillis < it.untilMillis }?.dark ?: true
            ThemeMode.AUTO -> override?.takeIf { nowMillis < it.untilMillis }?.dark
                ?: scheduledDark(minuteOfDay, settings.lightFrom, settings.darkFrom)
        }

    /** Minutes from [minuteOfDay] to the next scheduled switch (1..1440). */
    fun minutesToNextSwitch(minuteOfDay: Int, lightFrom: Int, darkFrom: Int): Int {
        if (lightFrom == darkFrom) return DAY // the same hour twice: no switch ever happens
        fun until(target: Int) = ((target - minuteOfDay) % DAY + DAY) % DAY
        val next = listOf(until(lightFrom), until(darkFrom)).filter { it > 0 }.minOrNull()
        return next ?: DAY
    }
}
