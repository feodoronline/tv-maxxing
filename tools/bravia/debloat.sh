#!/bin/sh
# Desactiva (sin borrar) rastreo, anuncios y apps inútiles en una Sony BRAVIA con Android TV,
# y acelera las animaciones a 0,5x. Reversible con restore.sh.
# Requiere: Depuración USB activada en la TV y el aviso "Permitir depuración" aceptado.
# Uso: ./debloat.sh <ip-de-la-tv>
set -eu
TV="${1:?Uso: $0 <ip-de-la-tv>}:5555"
LIST="$(dirname "$0")/disabled-packages.txt"

adb connect "$TV" >/dev/null
grep -v '^\s*#' "$LIST" | while read -r pkg; do
  [ -n "$pkg" ] && printf '%s: ' "$pkg" && adb -s "$TV" shell pm disable-user --user 0 "$pkg" </dev/null
done
for k in window_animation_scale transition_animation_scale animator_duration_scale; do
  adb -s "$TV" shell settings put global "$k" 0.5 </dev/null
done
