#!/usr/bin/env bash
# SHADOW//NIRI installer — Arch Linux.
#
#   ./install.sh                  everything, as your normal user (asks sudo for the system part)
#   ./install.sh --system [--yes] root part only: packages, tools in /usr/local/bin, services
#   ./install.sh --user           user part only: configs into ~/.config, wallpaper, prompt (no sudo)
#
# Safe inside archinstall's chroot: services are enabled without being started.
# Existing configs are backed up, never overwritten. The boot chain is separate: ./boot/install-boot.sh
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
STAMP="$(date +%Y%m%d-%H%M%S)"
DO_SYSTEM=1; DO_USER=1; YES=0
for a in "$@"; do
  case $a in
    --system) DO_USER=0 ;;
    --user)   DO_SYSTEM=0 ;;
    --yes|--noconfirm) YES=1 ;;
    -h|--help) sed -n '2,9p' "$0"; exit 0 ;;
    *) echo "unknown option: $a" >&2; exit 2 ;;
  esac
done

SUDO=sudo; [[ $EUID -eq 0 ]] && SUDO=""
in_chroot() { systemd-detect-virt --chroot >/dev/null 2>&1; }

PKGS=(
  # compositor + session
  niri xwayland-satellite xdg-desktop-portal-gnome xdg-desktop-portal-gtk polkit-gnome
  # shell: bars, launcher, notifications + quick settings, lock, idle, wallpaper
  waybar fuzzel swaync hyprlock swayidle swaybg libnotify
  # terminal + TUI apps
  kitty zsh starship btop yazi fastfetch
  # network (UC-Secure / eduroam), audio, power, brightness
  networkmanager iw curl pipewire pipewire-pulse wireplumber pavucontrol
  power-profiles-daemon brightnessctl bluez-utils
  # helpers the Shadow tools use
  pacman-contrib jq librsvg git
  # fonts: mono + Japanese labels
  ttf-jetbrains-mono ttf-jetbrains-mono-nerd noto-fonts-cjk
)

# ------------------------------------------------------------------ system part (root)
system_part() {
  echo "■ SHADOW//NIRI // installing packages"
  local flags=(--needed); (( YES )) && flags+=(--noconfirm)
  $SUDO pacman -S "${flags[@]}" "${PKGS[@]}"

  echo "■ Shadow tools into /usr/local/bin (網 net · 修理 fix · 更新 update · 電 power · 卓 widgets)"
  chmod +x "$HERE"/bin/* "$HERE"/boot/*.sh "$HERE"/boot/*/pieces.sh
  # on PATH for everything niri spawns, unlike ~/.local/bin
  for t in "$HERE"/bin/*; do $SUDO ln -sfn "$t" "/usr/local/bin/$(basename "$t")"; done

  echo "■ services"
  local now=(--now); in_chroot && now=()
  if systemctl is-enabled --quiet tlp 2>/dev/null; then
    echo "  tlp is enabled — leaving power-profiles-daemon off (they conflict)"
  else
    $SUDO systemctl enable "${now[@]}" power-profiles-daemon
  fi
  $SUDO systemctl enable "${now[@]}" NetworkManager
  $SUDO systemctl enable "${now[@]}" bluetooth 2>/dev/null || true
}

# ------------------------------------------------------------------ user part (no root)
link() {  # link <src-in-repo> <dest>
  local src="$HERE/$1" dst="$2"
  mkdir -p "$(dirname "$dst")"
  if [[ -e "$dst" && ! -L "$dst" ]]; then
    mv "$dst" "$dst.bak-$STAMP"
    echo "  backup  $dst -> $dst.bak-$STAMP"
  fi
  ln -sfn "$src" "$dst"
  echo "  link    $dst"
}

user_part() {
  [[ $EUID -ne 0 ]] || { echo "the user part must run as your normal user, not root" >&2; exit 1; }
  local CFG="${XDG_CONFIG_HOME:-$HOME/.config}" SHARE="$HOME/.local/share/shadow-niri"

  echo "■ linking configs for $USER"
  link niri/config.kdl      "$CFG/niri/config.kdl"
  link waybar/config.jsonc  "$CFG/waybar/config.jsonc"
  link waybar/style.css     "$CFG/waybar/style.css"
  link fuzzel/fuzzel.ini    "$CFG/fuzzel/fuzzel.ini"
  link swaync/config.json   "$CFG/swaync/config.json"
  link swaync/style.css     "$CFG/swaync/style.css"
  link kitty/kitty.conf     "$CFG/kitty/kitty.conf"
  link hypr/hyprlock.conf   "$CFG/hypr/hyprlock.conf"
  link starship.toml        "$CFG/starship.toml"

  echo "■ rendering wallpaper"
  mkdir -p "$SHARE"
  rsvg-convert -w 2560 -h 1600 -o "$SHARE/wallpaper.png" "$HERE/art/wallpaper.svg"

  grep -q 'starship init zsh' "$HOME/.zshrc" 2>/dev/null || echo 'eval "$(starship init zsh)"' >> "$HOME/.zshrc"
  mkdir -p "$HOME/Pictures/Screenshots"
  id -nG "$USER" | grep -qw wheel || echo "  ▲ $USER isn't in wheel: sudo usermod -aG wheel $USER (needed for sudo/polkit prompts)"

  echo "■ validating niri config"
  niri validate -c "$CFG/niri/config.kdl" || echo "  ▲ niri validate reported a problem — see above"
}

(( DO_SYSTEM )) && system_part
(( DO_USER )) && user_part

cat <<'EOF'
■ DONE
  Start from a TTY:    niri-session      (or pick "Niri" in your display manager)
  Campus Wi-Fi:        shadow-wifi campus ucalgary     /  shadow-wifi campus eduroam
  Boot chain (opt-in): ./boot/install-boot.sh --dry-run   then without --dry-run
  Keys: Mod+Return term · Mod+Space start · Mod+A quick · Mod+W widgets · Mod+N net
        Mod+Shift+H fix · Mod+U update · Mod+H/L columns · Mod+O overview · Mod+F1 all keys
EOF
