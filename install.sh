#!/usr/bin/env bash
# SHADOW//NIRI installer — Arch Linux.
# Installs packages, links configs into ~/.config and the Shadow tools into ~/.local/bin.
# Existing files are backed up, never overwritten. The boot chain (GRUB, Plymouth, greetd)
# is separate and opt-in: ./boot/install-boot.sh
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
CFG="${XDG_CONFIG_HOME:-$HOME/.config}"
BIN="$HOME/.local/bin"
SHARE="$HOME/.local/share/shadow-niri"
STAMP="$(date +%Y%m%d-%H%M%S)"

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
  pacman-contrib jq librsvg
  # fonts: mono + Japanese labels
  ttf-jetbrains-mono ttf-jetbrains-mono-nerd noto-fonts-cjk
)

echo "■ SHADOW//NIRI // installing packages"
sudo pacman -S --needed "${PKGS[@]}"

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

echo "■ linking configs"
link niri/config.kdl      "$CFG/niri/config.kdl"
link waybar/config.jsonc  "$CFG/waybar/config.jsonc"
link waybar/style.css     "$CFG/waybar/style.css"
link fuzzel/fuzzel.ini    "$CFG/fuzzel/fuzzel.ini"
link swaync/config.json   "$CFG/swaync/config.json"
link swaync/style.css     "$CFG/swaync/style.css"
link kitty/kitty.conf     "$CFG/kitty/kitty.conf"
link hypr/hyprlock.conf   "$CFG/hypr/hyprlock.conf"
link starship.toml        "$CFG/starship.toml"

echo "■ linking Shadow tools (網 net · 修理 fix · 更新 update · 電 power · 卓 widgets)"
chmod +x "$HERE"/bin/* "$HERE"/boot/*.sh "$HERE"/boot/*/pieces.sh
for t in "$HERE"/bin/*; do link "bin/$(basename "$t")" "$BIN/$(basename "$t")"; done
case ":$PATH:" in *":$BIN:"*) ;; *) echo "  ▲ add ~/.local/bin to PATH (niri spawns these by name)";; esac

echo "■ rendering wallpaper"
mkdir -p "$SHARE"
rsvg-convert -w 2560 -h 1600 -o "$SHARE/wallpaper.png" "$HERE/art/wallpaper.svg"

grep -q 'starship init zsh' "$HOME/.zshrc" 2>/dev/null || echo 'eval "$(starship init zsh)"' >> "$HOME/.zshrc"
mkdir -p "$HOME/Pictures/Screenshots"

echo "■ services"
if systemctl is-enabled --quiet tlp 2>/dev/null; then
  echo "  tlp is enabled — leaving power-profiles-daemon off (they conflict); 電 POWER will show unknown"
else
  sudo systemctl enable --now power-profiles-daemon
fi
sudo systemctl enable --now NetworkManager
id -nG "$USER" | grep -qw wheel || echo "  ▲ $USER isn't in wheel: sudo usermod -aG wheel $USER (needed for sudo/polkit prompts)"

echo "■ validating niri config"
niri validate -c "$CFG/niri/config.kdl" || echo "  ▲ niri validate reported a problem — see above"

cat <<'EOF'
■ DONE
  Start from a TTY:   niri-session      (or pick "Niri" in your display manager)
  Campus Wi-Fi:       shadow-wifi campus ucalgary     /  shadow-wifi campus eduroam
  Boot chain (opt-in): ./boot/install-boot.sh --dry-run   then without --dry-run
  Keys: Mod+Return term · Mod+Space start · Mod+A quick · Mod+W widgets · Mod+N net
        Mod+Shift+H fix · Mod+U update · Mod+H/L columns · Mod+O overview · Mod+F1 all keys
EOF
