#!/bin/sh
# shdntw//sakura — the boot screen's real size, so GRUB, the splash and the login are drawn for it
# instead of being stretched from 1920×1080 (blurry) or left tiny on a HiDPI laptop panel.
#
#   boot/screen.sh            "W H MMW MMH SCALE" for the built-in panel (else the first connected screen)
#   boot/screen.sh --scale    the scale alone (1, 1.25, 1.5 … 3: the desktop's rule, see lib/shdntw/screens.py)
#
# Read from /sys (modes + EDID), so it works from a text console, the installer and the greeter alike.
# Nothing connected / no EDID: "1920 1080 0 0 1".
SYS=${SHADOW_SYSFS:-/sys}

pick() {   # the connector to measure: eDP / LVDS / DSI first, then any connected one
  for pat in 'eDP' 'LVDS' 'DSI' ''; do
    for c in "$SYS"/class/drm/card*-*; do
      [ -r "$c/status" ] || continue
      case ${c##*/} in *-"$pat"*) ;; *) [ -z "$pat" ] || continue ;; esac
      [ "$(cat "$c/status" 2>/dev/null)" = connected ] || continue
      [ -s "$c/modes" ] || continue
      echo "$c"; return 0
    done
  done
  return 1
}

c=$(pick) || { [ "${1:-}" = --scale ] && echo 1 || echo "1920 1080 0 0 1"; exit 0; }
name=${c##*/}; name=${name#card*-}
mode=$(head -n1 "$c/modes")                    # the preferred (native) mode comes first: "2560x1600"
w=${mode%%x*}; h=${mode#*x}; h=${h%%[!0-9]*}
# EDID bytes 21 and 22: the screen's size in centimetres (od, not xxd: always there)
mmw=0; mmh=0
if [ -r "$c/edid" ] && [ "$(wc -c < "$c/edid")" -ge 128 ]; then
  set -- $(od -An -tu1 -j21 -N2 "$c/edid")
  mmw=$(( ${1:-0} * 10 )); mmh=$(( ${2:-0} * 10 ))
fi

# the desktop's scale rule (screens.auto_scale): steps of .25 from the density, laptops at 135 dpi a step,
# monitors at 110, never less than 1024 logical pixels across
scale=$(awk -v w="$w" -v mw="$mmw" -v mh="$mmh" -v n="$name" 'BEGIN {
  if (w <= 0 || mw < 180 || mh < 100) { print 1; exit }
  dpi = w / (mw / 25.4); base = (n ~ /^(eDP|LVDS|DSI)/) ? 135 : 110
  s = int(dpi / base * 4 + 0.5) / 4; if (s < 1) s = 1; if (s > 3) s = 3
  while (s > 1 && w / s < 1024) s -= 0.25
  print s }')

if [ "${1:-}" = --scale ]; then echo "$scale"; else echo "$w $h $mmw $mmh $scale"; fi
