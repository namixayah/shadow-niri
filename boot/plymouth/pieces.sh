#!/usr/bin/env bash
# Builds the Plymouth theme's images into $1 from SVG, at $2 times their 1920×1080 size (default 1),
# so a 2560×1600 panel gets sharp pictures instead of stretched ones.
set -euo pipefail
out=$1; zoom=${2:-1}; mkdir -p "$out"
png() { rsvg-convert -z "$zoom" -o "$out/$1.png" /dev/stdin; }

# Paper, night: a seal-red stamp with 桜 in the middle, a washi hairline circle turning round it with one short
# seal arc, the wordmark in serif. @role@ colours are painted by boot/install-boot.sh (shadow-theme paint night).
SERIF='Noto Serif CJK JP, Noto Serif JP, IBM Plex Serif, serif'
SANS='IBM Plex Sans, Noto Sans CJK JP, sans-serif'
cat <<EOF | png frame
<svg xmlns="http://www.w3.org/2000/svg" width="320" height="320" viewBox="0 0 320 320">
  <g transform="rotate(-3 160 160)">
    <rect x="112" y="112" width="96" height="96" fill="@signal@"/>
    <rect x="117" y="117" width="86" height="86" fill="none" stroke="@void@" stroke-opacity=".35" stroke-width="1.5"/>
    <text x="160" y="186" text-anchor="middle" font-size="66" fill="@void@" font-family="$SERIF">桜</text>
  </g>
</svg>
EOF

cat <<'EOF' | png ring
<svg xmlns="http://www.w3.org/2000/svg" width="264" height="264" viewBox="0 0 264 264">
  <circle cx="132" cy="132" r="124" fill="none" stroke="@fg@" stroke-opacity=".22" stroke-width="1"/>
  <path d="M132 8 A124 124 0 0 1 220 44" fill="none" stroke="@signal@" stroke-width="2"/>
</svg>
EOF

cat <<EOF | png wordmark
<svg xmlns="http://www.w3.org/2000/svg" width="520" height="48" viewBox="0 0 520 48">
  <text x="260" y="34" text-anchor="middle" fill="@fg@" font-family="$SERIF"
        font-size="28" letter-spacing="1">shdntw<tspan fill="@signal@">//</tspan>sakura</text>
</svg>
EOF

echo '<svg xmlns="http://www.w3.org/2000/svg" width="4" height="2"><rect width="4" height="2" fill="@line@"/></svg>' | png bar_bg
echo '<svg xmlns="http://www.w3.org/2000/svg" width="4" height="2"><rect width="4" height="2" fill="@fg@"/></svg>' | png bar_fg
# the passphrase: a hairline to write on, not a box
echo '<svg xmlns="http://www.w3.org/2000/svg" width="400" height="46"><rect width="400" height="46" fill="@void@" fill-opacity="0"/><rect y="45" width="400" height="1" fill="@fg@" fill-opacity=".6"/></svg>' | png box
echo '<svg xmlns="http://www.w3.org/2000/svg" width="8" height="8"><circle cx="4" cy="4" r="3" fill="@fg@"/></svg>' | png bullet
echo '<svg xmlns="http://www.w3.org/2000/svg" width="8" height="8"><circle cx="4" cy="4" r="3" fill="@signal@"/></svg>' | png bullet_signal

# status lines and percent digits in Plex Sans, as images: the initramfs has no fonts
# to speak of, so text drawn at boot time would fall back to whatever plymouth finds
txt() {   # txt NAME COLOUR TEXT [SIZE] [WIDTH]
  local sz=${4:-14} w=${5:-760}
  printf '<svg xmlns="http://www.w3.org/2000/svg" width="%s" height="%s"><text x="0" y="%s" fill="%s" font-family="IBM Plex Sans, Noto Sans CJK JP, sans-serif" font-size="%s" letter-spacing="1">%s</text></svg>' \
    "$w" $((sz + 8)) $((sz + 1)) "$2" "$sz" "$3" | png "$1"
}
txt st_boot    '@dim@' 'starting'
txt st_pass    '@dim@' 'waiting for the disk passphrase'
txt st_handoff '@dim@' 'opening the desktop'
txt st_halt    '@dim@' 'shutting down'
txt st_reboot  '@dim@' 'restarting'
txt st_update  '@gold@' 'installing updates — please keep the power on'
txt decrypt    '@fg@' 'Disk passphrase' 16
for d in 0 1 2 3 4 5 6 7 8 9; do txt "d$d" '@dim@' "$d" 14 16; done
txt dpct '@dim@' '%' 14 16

# the mark that replaces Arch's logo in plymouth's own themes (spinner, bgrt): the seal stamp and the wordmark,
# shown only if one of those themes ever runs instead of ours
cat <<SVG | png logo
<svg xmlns="http://www.w3.org/2000/svg" width="412" height="72" viewBox="0 0 412 72">
  <rect x="8" y="12" width="48" height="48" fill="@signal@"/>
  <text x="32" y="48" text-anchor="middle" font-size="33" fill="@void@" font-family="$SERIF">桜</text>
  <text x="74" y="46" fill="@fg@" font-family="$SERIF" font-size="26" letter-spacing="1">shdntw<tspan fill="@signal@">//</tspan>sakura</text>
</svg>
SVG
