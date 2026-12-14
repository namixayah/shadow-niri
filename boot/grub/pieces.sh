#!/usr/bin/env bash
# Builds the GRUB theme's pixmaps into $1 (selection bar, console box) from tiny SVGs.
set -euo pipefail
out=$1; mkdir -p "$out"
svg() { rsvg-convert -w "$2" -h "$3" -o "$out/$1.png" /dev/stdin; }

# selected row: solid ember fill, 4px white bar on the left (prism)
echo '<svg xmlns="http://www.w3.org/2000/svg" width="8" height="8"><rect width="8" height="8" fill="#E8491D"/></svg>' | svg select_c 8 8
echo '<svg xmlns="http://www.w3.org/2000/svg" width="4" height="8"><rect width="4" height="8" fill="#ECECE8"/></svg>' | svg select_w 4 8
echo '<svg xmlns="http://www.w3.org/2000/svg" width="2" height="8"><rect width="2" height="8" fill="#E8491D"/></svg>' | svg select_e 2 8

# console (C / E keys, and the moment an entry boots): no box — GRUB draws its full-screen console over the
# dimmed wallpaper (terminal-bg.png, set by /etc/grub.d/06_shdntw_background), so booting an entry fades the
# menu into the wallpaper instead of leaving a black square over it
