#!/usr/bin/env bash
# Builds Maxx Launcher and works with it on a device over ADB (the emulator or a TV).
#
#   ANDROID_SERIAL=<device> tools/dev/deploy.sh [--tv] [--release] [--install] [--home]
#                       [--restore-home [COMPONENT]] [--shot FILE] [--measure]
#
#   --install        build and install (the default when no other action is given)
#   --release        the release build (minified), signed with the local debug key: for
#                    measuring only, never for publishing
#   --home           make Maxx Launcher the home screen; the previous one is saved first
#   --restore-home   put back the saved home screen (or COMPONENT, if given)
#   --shot FILE      save a screenshot as FILE (PNG)
#   --measure        cold start time, frames drawn in 10 s of idle, and memory (PSS) once settled
#   --tv             needed when the device is not an emulator: a real TV is a deliberate choice
#
# ANDROID_SERIAL is required (for example emulator-5554, or the TV's address:5555), so the script
# never acts on whichever device ADB happens to pick. Never write a TV's address in this file or
# anywhere in the repository.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
STATE="$ROOT/tools/dev/.state"
PKG="dev.tvmaxxing.launcher"
COMPONENT="$PKG/.MainActivity"
VARIANT="debug"
install=0 home=0 restore=0 restore_to="" shot="" measure=0 tv=0

while [ $# -gt 0 ]; do
  case "$1" in
    --tv) tv=1 ;;
    --release) VARIANT="release" ;;
    --install) install=1 ;;
    --home) home=1 ;;
    --restore-home)
      restore=1
      if [ $# -gt 1 ] && [ "${2#--}" = "$2" ]; then restore_to="$2"; shift; fi ;;
    --shot) shot="${2:?--shot needs a file}"; shift ;;
    --measure) measure=1 ;;
    -h|--help) sed -n '2,19p' "$0"; exit 0 ;;
    *) echo "unknown option: $1" >&2; exit 2 ;;
  esac
  shift
done
if [ $home = 0 ] && [ $restore = 0 ] && [ -z "$shot" ] && [ $measure = 0 ]; then install=1; fi

fail() { echo "deploy.sh: $*" >&2; exit 1; }

# --- which device ----------------------------------------------------------------------------
[ -n "${ANDROID_SERIAL:-}" ] || fail "set ANDROID_SERIAL to the device (adb devices lists them)"
case "$ANDROID_SERIAL" in
  emulator-*) ;;
  *) [ $tv = 1 ] || fail "$ANDROID_SERIAL is not an emulator; add --tv to act on a real device" ;;
esac
model=$(adb shell getprop ro.product.model | tr -d '\r') || fail "cannot reach $ANDROID_SERIAL"
sdk=$(adb shell getprop ro.build.version.sdk | tr -d '\r')
case "$sdk" in ''|*[!0-9]*) fail "could not read the Android version of $ANDROID_SERIAL" ;; esac
echo "device: $model (API $sdk, $ANDROID_SERIAL)"

current_home() {
  adb shell cmd package resolve-activity --brief -a android.intent.action.MAIN -c android.intent.category.HOME \
    | tail -n 1 | tr -d '\r'
}

# Android 10+ makes the home screen a role; Android 9 (the reference TV) uses the preferred activity.
# With "quiet" it only records the choice and does not bring the home screen to the front.
set_home() {
  if [ "$sdk" -ge 29 ]; then
    adb shell cmd role add-role-holder android.app.role.HOME "${1%%/*}" >/dev/null
  else
    adb shell cmd package set-home-activity "$1" >/dev/null
  fi
  [ "${2:-}" = quiet ] || adb shell am start -W -a android.intent.action.MAIN -c android.intent.category.HOME >/dev/null
}

saved_home="$STATE/$(echo "$ANDROID_SERIAL" | tr -c 'A-Za-z0-9.-' '_').previous-home"

# --- actions ---------------------------------------------------------------------------------
if [ $install = 1 ]; then
  home_before=$(current_home)
  if [ "$VARIANT" = release ]; then
    (cd "$ROOT/launcher" && ./gradlew -q :app:assembleRelease)
    out="$ROOT/launcher/app/build/outputs/apk/release"
    signer="$(find "${ANDROID_HOME:?set ANDROID_HOME}/build-tools" -mindepth 1 -maxdepth 1 -type d | sort -V | tail -n 1)/apksigner"
    "$signer" sign --ks "$HOME/.android/debug.keystore" --ks-pass pass:android \
      --out "$out/app-release-devsigned.apk" "$out/app-release-unsigned.apk"
    file="$out/app-release-devsigned.apk"
    echo "release APK: $(wc -c < "$out/app-release-unsigned.apk" | tr -d ' ') bytes unsigned," \
      "$(wc -c < "$file" | tr -d ' ') bytes signed with the debug key"
  else
    (cd "$ROOT/launcher" && ./gradlew -q :app:assembleDebug)
    file="$ROOT/launcher/app/build/outputs/apk/debug/app-debug.apk"
    echo "debug APK: $(wc -c < "$file" | tr -d ' ') bytes"
  fi
  # A debug and a release build are signed differently: replace rather than fail.
  adb install -r "$file" >/dev/null 2>&1 || { adb uninstall "$PKG" >/dev/null; adb install "$file" >/dev/null; }
  echo "installed $PKG ($VARIANT)"
  # Android 9: a second app that can be the home screen clears the chosen one, and the Home
  # button would then ask which to use. Put the chosen one back.
  case "$home_before" in
    ''|android/*|*ResolverActivity*) ;;
    *) if [ "$(current_home)" != "$home_before" ]; then
         set_home "$home_before" quiet
         echo "home screen kept: $home_before"
       fi ;;
  esac
fi

if [ $home = 1 ]; then
  previous=$(current_home)
  case "$previous" in
    ''|android/*|*ResolverActivity*) fail "could not tell the current home screen ($previous); nothing changed" ;;
  esac
  if [ "$previous" = "$COMPONENT" ]; then
    echo "already the home screen (saved previous one kept: $(cat "$saved_home" 2>/dev/null || echo none))"
  else
    mkdir -p "$STATE"
    echo "$previous" > "$saved_home"
    echo "previous home screen saved: $previous"
    set_home "$COMPONENT"
  fi
  echo "home screen: $(current_home)"
fi

if [ $restore = 1 ]; then
  if [ -z "$restore_to" ]; then
    restore_to=$(cat "$saved_home" 2>/dev/null) || fail "no saved home screen for $ANDROID_SERIAL; give one"
  fi
  set_home "$restore_to"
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
  # Memory peaks while the photo and banners are decoded, then settles within ~15 s of the start.
  adb shell sleep 8
  pss=$(adb shell dumpsys meminfo "$PKG" | tr -d '\r' | sed -n 's/^ *TOTAL PSS: *\([0-9]*\).*/\1/p; s/^ *TOTAL: *\([0-9]*\).*/\1/p' | head -n 1)
  if [ -n "$pss" ]; then echo "memory (PSS): $(( pss / 1024 )) MB"; else echo "memory (PSS): ?"; fi
fi

if [ -n "$shot" ]; then
  adb exec-out screencap -p > "$shot"
  echo "screenshot: $shot"
fi
