#!/usr/bin/env bash
# Builds the Plymouth theme's images into $1 from SVG.
set -euo pipefail
out=$1; mkdir -p "$out"
png() { rsvg-convert -o "$out/$1.png" /dev/stdin; }

cat <<'EOF' | png frame
<svg xmlns="http://www.w3.org/2000/svg" width="320" height="320" viewBox="0 0 320 320">
  <g fill="none" stroke="#ECECE8">
    <rect x="40" y="40" width="240" height="240" stroke-opacity=".2"/>
    <circle cx="160" cy="160" r="150" stroke-opacity=".14"/>
    <circle cx="160" cy="160" r="92" stroke-opacity=".9" stroke-width="1.2"/>
    <path d="M40 40 L280 280 M280 40 L40 280" stroke-opacity=".07"/>
  </g>
  <path d="M160 136 L166 154 L184 160 L166 166 L160 184 L154 166 L136 160 L154 154 Z" fill="#ECECE8"/>
</svg>
EOF

cat <<'EOF' | png ring
<svg xmlns="http://www.w3.org/2000/svg" width="264" height="264" viewBox="0 0 264 264">
  <circle cx="132" cy="132" r="124" fill="none" stroke="#ECECE8" stroke-opacity=".5" stroke-dasharray="2 8"/>
  <path d="M132 40 A92 92 0 0 1 224 132" fill="none" stroke="#E8491D" stroke-width="3"/>
</svg>
EOF

cat <<'EOF' | png wordmark
<svg xmlns="http://www.w3.org/2000/svg" width="520" height="48" viewBox="0 0 520 48">
  <text x="260" y="34" text-anchor="middle" fill="#ECECE8" font-family="Chakra Petch, JetBrains Mono, monospace"
        font-weight="700" font-size="30" letter-spacing="10">SHADOW<tspan fill="#E8491D">//</tspan>NIRI</text>
</svg>
EOF

echo '<svg xmlns="http://www.w3.org/2000/svg" width="4" height="2"><rect width="4" height="2" fill="#2C2C2C"/></svg>' | png bar_bg
echo '<svg xmlns="http://www.w3.org/2000/svg" width="4" height="2"><rect width="4" height="2" fill="#ECECE8"/></svg>' | png bar_fg
echo '<svg xmlns="http://www.w3.org/2000/svg" width="400" height="46"><rect x=".5" y=".5" width="399" height="45" fill="#141414" stroke="#ECECE8"/></svg>' | png box
echo '<svg xmlns="http://www.w3.org/2000/svg" width="8" height="8"><rect width="8" height="8" fill="#ECECE8"/></svg>' | png bullet
echo '<svg xmlns="http://www.w3.org/2000/svg" width="8" height="8"><rect width="8" height="8" fill="#E8491D"/></svg>' | png bullet_signal
