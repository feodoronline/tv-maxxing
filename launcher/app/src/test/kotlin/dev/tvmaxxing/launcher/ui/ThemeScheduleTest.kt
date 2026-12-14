package dev.tvmaxxing.launcher.ui

import dev.tvmaxxing.launcher.data.Settings
import dev.tvmaxxing.launcher.data.ThemeMode
import dev.tvmaxxing.launcher.data.ThemeOverride
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class ThemeScheduleTest {
    private fun at(h: Int, m: Int = 0) = h * 60 + m

    @Test
    fun automaticIsLightFromSevenToEight() {
        assertTrue(ThemeSchedule.scheduledDark(at(6, 59), at(7), at(20)))
        assertFalse(ThemeSchedule.scheduledDark(at(7), at(7), at(20)))
        assertFalse(ThemeSchedule.scheduledDark(at(19, 59), at(7), at(20)))
        assertTrue(ThemeSchedule.scheduledDark(at(20), at(7), at(20)))
        // Hours that cross midnight: light from 22:00 to 06:00.
        assertFalse(ThemeSchedule.scheduledDark(at(23), at(22), at(6)))
        assertTrue(ThemeSchedule.scheduledDark(at(12), at(22), at(6)))
    }

    @Test
    fun theToggleLastsUntilItsDeadline() {
        val auto = Settings()
        val override = ThemeOverride(dark = true, untilMillis = 1_000)
        assertTrue(ThemeSchedule.isDark(auto, at(12), 999, override))
        assertFalse(ThemeSchedule.isDark(auto, at(12), 1_000, override))
        assertTrue(ThemeSchedule.isDark(Settings(theme = ThemeMode.DARK), at(12), 5_000, null))
    }

    @Test
    fun nextSwitch() {
        assertEquals(60, ThemeSchedule.minutesToNextSwitch(at(19), at(7), at(20)))
        assertEquals(11 * 60, ThemeSchedule.minutesToNextSwitch(at(20), at(7), at(20)))
        assertEquals(24 * 60, ThemeSchedule.minutesToNextSwitch(at(5), at(7), at(7)))
    }
}
