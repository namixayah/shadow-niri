#!/usr/bin/env bash
# Builds the GRUB theme's pixmaps into $1 (selection bar, console box) from tiny SVGs.
set -euo pipefail
out=$1; mkdir -p "$out"
svg() { rsvg-convert -w "$2" -h "$3" -o "$out/$1.png" /dev/stdin; }

# selected row: solid ember fill, 4px white bar on the left (prism)
echo '<svg xmlns="http://www.w3.org/2000/svg" width="8" height="8"><rect width="8" height="8" fill="#E8491D"/></svg>' | svg select_c 8 8
echo '<svg xmlns="http://www.w3.org/2000/svg" width="4" height="8"><rect width="4" height="8" fill="#ECECE8"/></svg>' | svg select_w 4 8
echo '<svg xmlns="http://www.w3.org/2000/svg" width="2" height="8"><rect width="2" height="8" fill="#E8491D"/></svg>' | svg select_e 2 8

# console (C key) box: void fill, 1px FG frame
echo '<svg xmlns="http://www.w3.org/2000/svg" width="8" height="8"><rect width="8" height="8" fill="#141414" fill-opacity=".96"/></svg>' | svg terminal_c 8 8
for s in n s; do echo '<svg xmlns="http://www.w3.org/2000/svg" width="8" height="1"><rect width="8" height="1" fill="#ECECE8"/></svg>' | svg terminal_$s 8 1; done
for s in e w; do echo '<svg xmlns="http://www.w3.org/2000/svg" width="1" height="8"><rect width="1" height="8" fill="#ECECE8"/></svg>' | svg terminal_$s 1 8; done
for s in ne nw se sw; do echo '<svg xmlns="http://www.w3.org/2000/svg" width="1" height="1"><rect width="1" height="1" fill="#ECECE8"/></svg>' | svg terminal_$s 1 1; done
