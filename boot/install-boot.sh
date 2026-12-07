#!/usr/bin/env bash
# SHADOW//NIRI — boot chain installer (GRUB theme, Plymouth splash, greetd login).
# Opt-in and separate from ./install.sh because it changes boot files.
# Asks before each step, backs up every file it edits (*.shadow-bak-DATE), changes nothing on --dry-run.
#   ./boot/install-boot.sh [--dry-run] [--yes] [--grub] [--plymouth] [--greetd]   (no part named = all three)
#   --yes answers every question with yes (for archinstall / unattended setups); runs as root or via sudo
set -euo pipefail
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
STAMP=$(date +%Y%m%d-%H%M%S)

DRY=0; YES=0; WANT=()
for a in "$@"; do case $a in --yes) YES=1 ;; --dry-run) DRY=1 ;; --grub|--plymouth|--greetd) WANT+=("${a#--}") ;; esac; done
(( ${#WANT[@]} )) || WANT=(grub plymouth greetd)

run() { echo "  \$ $*"; (( DRY )) || "$@"; }
ask() { if (( YES )); then echo "■ $1 [yes]"; return 0; fi; read -rp "■ $1 [y/N] " r; [[ $r == y || $r == Y ]]; }
SUDO=sudo; [[ $EUID -eq 0 ]] && SUDO=""
PACFLAGS=(--needed); (( YES )) && PACFLAGS+=(--noconfirm)
backup() { if [[ -f $1 ]]; then run $SUDO cp -p "$1" "$1.shadow-bak-$STAMP"; fi; }
TMP=$(mktemp -d); trap 'rm -rf "$TMP"' EXIT

run $SUDO pacman -S "${PACFLAGS[@]}" librsvg ttf-jetbrains-mono

# ---------------------------------------------------------------- GRUB
grub() {
  if ! command -v grub-mkconfig >/dev/null || [[ ! -f /etc/default/grub ]]; then
    echo "  GRUB isn't installed — skipping (systemd-boot can't be themed; Plymouth below still applies)."; return
  fi
  ask "Install the GRUB theme and set GRUB_THEME in /etc/default/grub?" || return 0
  local dest=/usr/share/grub/themes/shadow-niri font
  mkdir -p "$TMP/grub"
  cp "$HERE/grub/theme.txt" "$TMP/grub/"
  rsvg-convert -w 1920 -h 1080 -o "$TMP/grub/background.png" "$HERE/grub/background.svg"
  bash "$HERE/grub/pieces.sh" "$TMP/grub"
  font=$(fc-match -f '%{file}' 'JetBrains Mono:style=Regular')
  for s in 12 16 18; do grub-mkfont -n ShadowMono -s "$s" -o "$TMP/grub/shadowmono-$s.pf2" "$font"; done
  run $SUDO mkdir -p "$dest"
  run $SUDO cp -r "$TMP/grub/." "$dest/"
  backup /etc/default/grub
  run $SUDO sed -i -E '/^#?GRUB_THEME=/d; /^#?GRUB_GFXMODE=/d; /^#?GRUB_GFXPAYLOAD_LINUX=/d' /etc/default/grub
  (( DRY )) || printf 'GRUB_THEME="%s/theme.txt"\nGRUB_GFXMODE=auto\nGRUB_GFXPAYLOAD_LINUX=keep\n' "$dest" | $SUDO tee -a /etc/default/grub >/dev/null
  if grep -q '^GRUB_TIMEOUT_STYLE=hidden' /etc/default/grub; then
    echo "  note: GRUB_TIMEOUT_STYLE=hidden hides the menu; set it to menu to see the theme"
  fi
  run $SUDO grub-mkconfig -o /boot/grub/grub.cfg
}

# ---------------------------------------------------------------- Plymouth
plymouth() {
  ask "Install the Plymouth splash (adds the plymouth hook to mkinitcpio and 'quiet splash' to the kernel line)?" || return 0
  run $SUDO pacman -S "${PACFLAGS[@]}" plymouth
  local dest=/usr/share/plymouth/themes/shadow-niri
  mkdir -p "$TMP/ply"
  cp "$HERE/plymouth/shadow-niri.plymouth" "$HERE/plymouth/shadow-niri.script" "$TMP/ply/"
  bash "$HERE/plymouth/pieces.sh" "$TMP/ply"
  run $SUDO mkdir -p "$dest"
  run $SUDO cp -r "$TMP/ply/." "$dest/"

  backup /etc/mkinitcpio.conf
  if ! grep -qE '^HOOKS=.*\bplymouth\b' /etc/mkinitcpio.conf; then
    # plymouth goes after udev/systemd and before encrypt/sd-encrypt so the LUKS prompt is drawn by the splash
    if grep -qE '^HOOKS=.*\bsystemd\b' /etc/mkinitcpio.conf; then
      run $SUDO sed -i -E '/^HOOKS=/ s/\bsystemd\b/systemd plymouth/' /etc/mkinitcpio.conf
    else
      run $SUDO sed -i -E '/^HOOKS=/ s/\budev\b/udev plymouth/' /etc/mkinitcpio.conf
    fi
  fi
  if [[ -f /etc/default/grub ]] && ! grep -qE '^GRUB_CMDLINE_LINUX_DEFAULT=.*splash' /etc/default/grub; then
    backup /etc/default/grub
    run $SUDO sed -i -E 's/^(GRUB_CMDLINE_LINUX_DEFAULT="[^"]*)"/\1 quiet splash"/' /etc/default/grub
    run $SUDO grub-mkconfig -o /boot/grub/grub.cfg
  elif [[ -d /boot/loader/entries ]]; then
    echo "  systemd-boot: add 'quiet splash' to the options line in /boot/loader/entries/*.conf yourself"
  fi
  run $SUDO plymouth-set-default-theme -R shadow-niri    # -R rebuilds the initramfs
}

# ---------------------------------------------------------------- greetd
greetd() {
  ask "Use greetd + tuigreet as the login screen (disables your current display manager)?" || return 0
  run $SUDO pacman -S "${PACFLAGS[@]}" greetd greetd-tuigreet
  backup /etc/greetd/config.toml
  run $SUDO install -Dm644 "$HERE/greetd/config.toml" /etc/greetd/config.toml
  local dm; dm=$(systemctl show -p Id --value display-manager.service 2>/dev/null || true)
  if [[ -n $dm && $dm != greetd.service ]]; then run $SUDO systemctl disable "$dm"; fi
  run $SUDO systemctl enable greetd.service
  echo "  takes effect at the next boot"
}

for w in "${WANT[@]}"; do "$w"; done
echo "■ DONE — reboot to see it. Undo: restore the *.shadow-bak-$STAMP files and rerun grub-mkconfig / mkinitcpio -P."
