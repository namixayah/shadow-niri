#!/usr/bin/env bash
# Builds the Plymouth theme's images into $1 from SVG, at $2 times their 1920×1080 size (default 1),
# so a 2560×1600 panel gets sharp pictures instead of stretched ones.
set -euo pipefail
out=$1; zoom=${2:-1}; mkdir -p "$out"
png() { rsvg-convert -z "$zoom" -o "$out/$1.png" /dev/stdin; }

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
  <text x="260" y="34" text-anchor="middle" fill="#ECECE8" font-family="shdntw sakura, JetBrains Mono, monospace"
        font-size="28" letter-spacing="3">shdntw<tspan fill="#E8491D">//</tspan>sakura</text>
</svg>
EOF

echo '<svg xmlns="http://www.w3.org/2000/svg" width="4" height="2"><rect width="4" height="2" fill="#2C2C2C"/></svg>' | png bar_bg
echo '<svg xmlns="http://www.w3.org/2000/svg" width="4" height="2"><rect width="4" height="2" fill="#E8491D"/></svg>' | png bar_fg
echo '<svg xmlns="http://www.w3.org/2000/svg" width="400" height="46"><rect x=".5" y=".5" width="399" height="45" fill="#141414" stroke="#E8491D"/></svg>' | png box
echo '<svg xmlns="http://www.w3.org/2000/svg" width="8" height="8"><rect width="8" height="8" fill="#ECECE8"/></svg>' | png bullet
echo '<svg xmlns="http://www.w3.org/2000/svg" width="8" height="8"><rect width="8" height="8" fill="#E8491D"/></svg>' | png bullet_signal

# status lines and percent digits in the shdntw sakura face, as images: the initramfs has no fonts
# to speak of, so text drawn at boot time would fall back to whatever plymouth finds
txt() {   # txt NAME COLOUR TEXT [SIZE] [WIDTH]
  local sz=${4:-14} w=${5:-760}
  printf '<svg xmlns="http://www.w3.org/2000/svg" width="%s" height="%s"><text x="0" y="%s" fill="%s" font-family="shdntw sakura, JetBrains Mono, monospace" font-size="%s" letter-spacing="2">%s</text></svg>' \
    "$w" $((sz + 8)) $((sz + 1)) "$2" "$sz" "$3" | png "$1"
}
txt st_boot    '#8E8E8A' 'SYS.INIT // BOOTING'
txt st_pass    '#8E8E8A' 'SYS.INIT // WAITING FOR PASSPHRASE'
txt st_handoff '#8E8E8A' 'SYS.INIT // HANDING OFF TO THE DESKTOP'
txt st_halt    '#8E8E8A' 'SYS.HALT // FOLDING THE PRISM'
txt st_reboot  '#8E8E8A' 'SYS.REBOOT // FOLDING THE PRISM'
txt st_update  '#FFB31A' 'SYS.UPDATE // INSTALLING — DO NOT POWER OFF'
txt decrypt    '#ECECE8' 'DECRYPT // PASSPHRASE' 16
for d in 0 1 2 3 4 5 6 7 8 9; do txt "d$d" '#8E8E8A' "$d" 14 16; done
txt dpct '#8E8E8A' '%' 14 16

# the mark that replaces Arch's logo in plymouth's own themes (spinner, bgrt): the four prism panels and
# the ember core, then the wordmark — shown only if one of those themes ever runs instead of ours
cat <<'SVG' | png logo
<svg xmlns="http://www.w3.org/2000/svg" width="412" height="72" viewBox="0 0 412 72">
  <g stroke-width="2">
    <polygon points="6,14 22,11 26,58 10,60" fill="#FF2E88" fill-opacity=".18" stroke="#FF2E88"/>
    <polygon points="18,12 34,9 38,57 22,59" fill="#2EE86B" fill-opacity=".18" stroke="#2EE86B"/>
    <polygon points="30,10 46,7 50,56 34,58" fill="#22E5F0" fill-opacity=".18" stroke="#22E5F0"/>
    <polygon points="42,8 58,5 62,55 46,57" fill="#FFB31A" fill-opacity=".18" stroke="#FFB31A"/>
  </g>
  <rect x="29" y="29" width="8" height="8" fill="#E8491D"/>
  <text x="80" y="45" fill="#ECECE8" font-family="shdntw sakura, JetBrains Mono, monospace" font-size="24"
        letter-spacing="2">shdntw<tspan fill="#E8491D">//</tspan>sakura</text>
</svg>
SVG
