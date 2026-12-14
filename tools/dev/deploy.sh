#!/usr/bin/env bash
# Builds Maxx Launcher and works with it on a device over ADB (the emulator or a TV).
#
#   tools/dev/deploy.sh [--release] [--install] [--home] [--restore-home COMPONENT]
#                       [--shot FILE] [--measure]
#
#   --install        build and install (the default when no other action is given)
#   --release        use the release build (minified) instead of the debug one
#   --home           make Maxx Launcher the home screen; prints the previous one first
#   --restore-home C put back the home screen C (as printed by --home)
#   --shot FILE      save a screenshot as FILE (PNG)
#   --measure        cold start time, frames drawn in 10 s of idle, and memory (PSS)
#
# The device is the one ADB picks, or ANDROID_SERIAL (for example emulator-5554 or the TV's
# address:5555). Never write a TV's address in this file or in the repository.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
PKG="dev.tvmaxxing.launcher"
COMPONENT="$PKG/.MainActivity"
VARIANT="debug"
install=0 home=0 restore="" shot="" measure=0

while [ $# -gt 0 ]; do
  case "$1" in
    --release) VARIANT="release" ;;
    --install) install=1 ;;
    --home) home=1 ;;
    --restore-home) restore="${2:?--restore-home needs a component}"; shift ;;
    --shot) shot="${2:?--shot needs a file}"; shift ;;
    --measure) measure=1 ;;
    -h|--help) sed -n '2,17p' "$0"; exit 0 ;;
    *) echo "unknown option: $1" >&2; exit 2 ;;
  esac
  shift
done
if [ $home = 0 ] && [ -z "$restore" ] && [ -z "$shot" ] && [ $measure = 0 ]; then install=1; fi

current_home() {
  adb shell cmd package resolve-activity --brief -a android.intent.action.MAIN -c android.intent.category.HOME | tail -n 1 | tr -d '\r'
}

# Android 10+ makes the home screen a role; Android 9 (the reference TV) uses the preferred activity.
set_home() {
  local sdk
  sdk=$(adb shell getprop ro.build.version.sdk | tr -d '\r')
  if [ "$sdk" -ge 29 ]; then
    adb shell cmd role add-role-holder android.app.role.HOME "${1%%/*}" >/dev/null
  else
    adb shell cmd package set-home-activity "$1" >/dev/null
  fi
  adb shell am start -W -a android.intent.action.MAIN -c android.intent.category.HOME >/dev/null
}

if [ $install = 1 ]; then
  task="assembleDebug"; apk="app-debug.apk"
  if [ "$VARIANT" = release ]; then task="assembleRelease"; apk="app-release.apk"; fi
  (cd "$ROOT/launcher" && ./gradlew -q ":app:$task")
  file="$ROOT/launcher/app/build/outputs/apk/$VARIANT/$apk"
  [ -f "$file" ] || { echo "no signed APK at $file (a release build needs a signing key)" >&2; exit 1; }
  echo "APK: $(wc -c < "$file" | tr -d ' ') bytes"
  adb install -r "$file" >/dev/null
  echo "installed $PKG ($VARIANT)"
fi

if [ $home = 1 ]; then
  echo "previous home screen: $(current_home)  (to put it back: --restore-home <that>)"
  set_home "$COMPONENT"
  echo "home screen: $(current_home)"
fi

if [ -n "$restore" ]; then
  set_home "$restore"
  echo "home screen: $(current_home)"
fi

if [ $measure = 1 ]; then
  # Stop and start in one shell call: as the home screen, Android restarts it at once otherwise.
  start=$(adb shell "am force-stop $PKG; am start -W -n $COMPONENT -a android.intent.action.MAIN -c android.intent.category.HOME" | tr -d '\r')
  echo "cold start: $(echo "$start" | sed -n 's/^TotalTime: //p') ms"
  adb shell sleep 2
  adb shell dumpsys gfxinfo "$PKG" reset >/dev/null
  adb shell sleep 10
  frames=$(adb shell dumpsys gfxinfo "$PKG" | tr -d '\r' | sed -n 's/^ *Total frames rendered: //p' | head -n 1)
  echo "frames drawn in 10 s of idle: ${frames:-?}"
  pss=$(adb shell dumpsys meminfo "$PKG" | tr -d '\r' | sed -n 's/^ *TOTAL PSS: *\([0-9]*\).*/\1/p; s/^ *TOTAL: *\([0-9]*\).*/\1/p' | head -n 1)
  echo "memory (PSS): $(( ${pss:-0} / 1024 )) MB"
fi

if [ -n "$shot" ]; then
  adb exec-out screencap -p > "$shot"
  echo "screenshot: $shot"
fi
