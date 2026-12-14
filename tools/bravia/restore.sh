#!/bin/sh
# Deshace debloat.sh: reactiva las apps desactivadas y devuelve las animaciones a 1x.
# Uso: ./restore.sh <ip-de-la-tv>
set -eu
TV="${1:?Uso: $0 <ip-de-la-tv>}:5555"
LIST="$(dirname "$0")/disabled-packages.txt"

adb connect "$TV" >/dev/null
grep -v '^\s*#' "$LIST" | while read -r pkg; do
  [ -n "$pkg" ] && adb -s "$TV" shell pm enable "$pkg" </dev/null
done
for k in window_animation_scale transition_animation_scale animator_duration_scale; do
  adb -s "$TV" shell settings delete global "$k" </dev/null
done
echo "Listo. Pulsa Home en la TV."
