#!/usr/bin/env bash
# Builds the Plymouth theme's images into $1 from SVG.
set -euo pipefail
out=$1; mkdir -p "$out"
png() { rsvg-convert -o "$out/$1.png" /dev/stdin; }

cat <<'EOF' | png frame
<svg xmlns="http://www.w3.org/2000/svg" width="320" height="320" viewBox="0 0 320 320">
  <!-- prism: four tilted glass panels (pink / green / cyan / amber) around an ember core -->
  <defs><filter id="g" x="-50%" y="-50%" width="200%" height="200%"><feGaussianBlur stdDeviation="5"/></filter></defs>
  <rect x="40" y="40" width="240" height="240" fill="none" stroke="#ECECE8" stroke-opacity=".12"/>
  <g stroke-width="3">
    <polygon points="78,92 144,80 160,250 94,254" fill="#FF2E88" fill-opacity=".14"/>
    <line x1="78" y1="92" x2="94" y2="254" stroke="#FF2E88" stroke-width="8" opacity=".45" filter="url(#g)"/>
    <line x1="78" y1="92" x2="94" y2="254" stroke="#FF2E88"/>
    <polygon points="118,87 184,75 200,248 134,252" fill="#2EE86B" fill-opacity=".14"/>
    <line x1="118" y1="87" x2="134" y2="252" stroke="#2EE86B" stroke-width="8" opacity=".45" filter="url(#g)"/>
    <line x1="118" y1="87" x2="134" y2="252" stroke="#2EE86B"/>
    <polygon points="158,81 224,69 240,246 174,250" fill="#22E5F0" fill-opacity=".14"/>
    <line x1="158" y1="81" x2="174" y2="250" stroke="#22E5F0" stroke-width="8" opacity=".45" filter="url(#g)"/>
    <line x1="158" y1="81" x2="174" y2="250" stroke="#22E5F0"/>
    <polygon points="198,75 264,63 280,244 214,248" fill="#FFB31A" fill-opacity=".14"/>
    <line x1="198" y1="75" x2="214" y2="248" stroke="#FFB31A" stroke-width="8" opacity=".45" filter="url(#g)"/>
    <line x1="198" y1="75" x2="214" y2="248" stroke="#FFB31A"/>
  </g>
  <rect x="148" y="148" width="24" height="24" fill="#E8491D"/>
</svg>
EOF

cat <<'EOF' | png ring
<svg xmlns="http://www.w3.org/2000/svg" width="264" height="264" viewBox="0 0 264 264">
  <circle cx="132" cy="132" r="124" fill="none" stroke="#ECECE8" stroke-opacity=".35" stroke-dasharray="2 8"/>
  <path d="M132 40 A92 92 0 0 1 224 132" fill="none" stroke="#E8491D" stroke-width="3"/>
</svg>
EOF

cat <<'EOF' | png wordmark
<svg xmlns="http://www.w3.org/2000/svg" width="520" height="48" viewBox="0 0 520 48">
  <text x="260" y="34" text-anchor="middle" fill="#ECECE8" font-family="Chakra Petch, JetBrains Mono, monospace"
        font-weight="700" font-size="30" letter-spacing="10">shdntw<tspan fill="#E8491D">//</tspan>sakura</text>
</svg>
EOF

echo '<svg xmlns="http://www.w3.org/2000/svg" width="4" height="2"><rect width="4" height="2" fill="#2C2C2C"/></svg>' | png bar_bg
echo '<svg xmlns="http://www.w3.org/2000/svg" width="4" height="2"><rect width="4" height="2" fill="#E8491D"/></svg>' | png bar_fg
echo '<svg xmlns="http://www.w3.org/2000/svg" width="400" height="46"><rect x=".5" y=".5" width="399" height="45" fill="#141414" stroke="#E8491D"/></svg>' | png box
echo '<svg xmlns="http://www.w3.org/2000/svg" width="8" height="8"><rect width="8" height="8" fill="#ECECE8"/></svg>' | png bullet
echo '<svg xmlns="http://www.w3.org/2000/svg" width="8" height="8"><rect width="8" height="8" fill="#E8491D"/></svg>' | png bullet_signal
