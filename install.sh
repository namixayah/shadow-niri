#!/usr/bin/env bash
# shdntw//sakura installer — Arch Linux.
#
#   ./install.sh                  everything, as your normal user (asks sudo for the system part)
#   ./install.sh --system [--yes] root part only: packages, tools in /usr/local/bin, services
#   ./install.sh --user           user part only: configs into ~/.config, wallpapers, prompt (no sudo)
#   ./install.sh --boot           also the themed boot chain (GRUB, Plymouth, greetd) — see boot/install-boot.sh
#
# One line, on a fresh Arch install, as your normal user:
#   curl -fsSL https://raw.githubusercontent.com/namixayah/shadow-niri/main/get.sh | bash
#
# Safe inside archinstall's chroot: services are enabled without being started.
# Existing configs are backed up, never overwritten. The boot chain is separate: ./boot/install-boot.sh
set -euo pipefail
shopt -s extglob

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
STAMP="$(date +%Y%m%d-%H%M%S)"
DO_SYSTEM=1; DO_USER=1; YES=0; BOOT=()
for a in "$@"; do
  case $a in
    --system) DO_USER=0 ;;
    --user)   DO_SYSTEM=0 ;;
    --yes|--noconfirm) YES=1 ;;
    --boot)   BOOT=(--grub --plymouth --greetd --quiet) ;;
    --boot=*) IFS=, read -ra _parts <<<"${a#*=}"; for p in "${_parts[@]}"; do BOOT+=("--$p"); done ;;
    -h|--help) sed -n '2,14p' "$0"; exit 0 ;;
    *) echo "unknown option: $a" >&2; exit 2 ;;
  esac
done

SUDO=sudo; [[ $EUID -eq 0 ]] && SUDO=""
in_chroot() { systemd-detect-virt --chroot >/dev/null 2>&1; }

PKGS=(
  # compositor + session
  niri xwayland-satellite xdg-desktop-portal-gnome xdg-desktop-portal-gtk polkit-gnome
  gnome-keyring xdg-utils
  # shell: bars, launcher, notifications + quick settings, lock, idle, wallpaper
  waybar fuzzel swaync hyprlock swayidle swaybg libnotify
  # 始 app drawer + 設定 settings (GTK4 / Python), icons for the drawer, dock and launcher
  python python-gobject gtk4 gtk4-layer-shell papirus-icon-theme
  # apps' windows on niri: Qt native on Wayland, dark GTK3 theme, one cursor theme, clipboard tools
  qt5-wayland qt6-wayland adw-gtk-theme adwaita-icon-theme wl-clipboard
  # terminal + TUI apps
  kitty zsh starship btop yazi fastfetch
  # network (UC-Secure / eduroam), audio, power, brightness, Bluetooth
  networkmanager network-manager-applet iw curl pipewire pipewire-pulse wireplumber libpulse pavucontrol
  power-profiles-daemon brightnessctl bluez bluez-utils
  # helpers the Shadow tools use
  pacman-contrib jq librsvg git pciutils
  # fonts: mono + Japanese labels, plus Latin + emoji so Discord / Firefox never show boxes
  ttf-jetbrains-mono ttf-jetbrains-mono-nerd noto-fonts noto-fonts-cjk noto-fonts-emoji
)

# ------------------------------------------------------------------ system part (root)
system_part() {
  echo "■ shdntw//sakura // installing packages"
  local flags=(--needed); (( YES )) && flags+=(--noconfirm)
  if ! $SUDO pacman -S "${flags[@]}" "${PKGS[@]}"; then
    # one renamed / dropped package must not cost all the others: install what the repos still have
    echo "  ▲ pacman refused the full list — retrying with only the packages the repos know"
    local ok=() p
    for p in "${PKGS[@]}"; do
      if pacman -Si "$p" >/dev/null 2>&1 || pacman -Qi "$p" >/dev/null 2>&1; then ok+=("$p")
      else echo "  ▲ not in the repos, skipped: $p"; fi
    done
    $SUDO pacman -S "${flags[@]}" "${ok[@]}"
  fi

  echo "■ Shadow tools into /usr/local/bin (始 apps · 設定 settings · 壁紙 wallpaper · 網 net · 修理 fix · 更新 update · 電 power · 卓 widgets)"
  chmod +x "$HERE"/bin/* "$HERE"/boot/*.sh "$HERE"/boot/*/pieces.sh
  # on PATH for everything niri spawns, unlike ~/.local/bin
  for t in "$HERE"/bin/*; do $SUDO ln -sfn "$t" "/usr/local/bin/$(basename "$t")"; done

  # the shdntw//sakura display face (Latin + Japanese) for everyone, the login and boot renders too
  echo "■ font: shdntw sakura → /usr/local/share/fonts"
  $SUDO install -Dm644 "$HERE/fonts/shdntw-sakura/ShdntwSakura-Regular.ttf" /usr/local/share/fonts/shdntw-sakura/ShdntwSakura-Regular.ttf
  $SUDO install -Dm644 "$HERE/fonts/shdntw-sakura/OFL.txt" /usr/local/share/fonts/shdntw-sakura/OFL.txt
  $SUDO fc-cache -f /usr/local/share/fonts >/dev/null 2>&1 || true

  echo "■ services"
  local now=(--now); in_chroot && now=()
  if systemctl is-enabled --quiet tlp 2>/dev/null; then
    echo "  tlp is enabled — leaving power-profiles-daemon off (they conflict)"
  else
    $SUDO systemctl enable "${now[@]}" power-profiles-daemon
  fi
  # Exactly one network manager. archinstall often leaves iwd / dhcpcd / systemd-networkd enabled; with
  # NetworkManager next to them they fight over the Wi-Fi card and the connection keeps dropping.
  local other
  for other in iwd dhcpcd systemd-networkd wpa_supplicant@wlan0 netctl; do
    # iwd is NetworkManager's own Wi-Fi backend when configured so: keep it then
    [[ $other == iwd ]] && grep -rqs '^wifi.backend *= *iwd' /etc/NetworkManager/ && continue
    if systemctl is-enabled --quiet "$other" 2>/dev/null || systemctl is-active --quiet "$other" 2>/dev/null; then
      echo "  disabling $other (conflicts with NetworkManager → Wi-Fi drops)"
      $SUDO systemctl disable "${now[@]}" "$other" 2>/dev/null || true
    fi
  done
  # Wi-Fi power saving (on by default for many Intel / Realtek drivers) drops the link when idle
  $SUDO install -Dm644 /dev/stdin /etc/NetworkManager/conf.d/shadow-wifi.conf <<'NMCONF'
# shdntw//sakura: keep Wi-Fi awake — driver power saving makes the connection cut out
[connection]
wifi.powersave = 2
NMCONF
  $SUDO systemctl enable "${now[@]}" NetworkManager
  $SUDO systemctl enable "${now[@]}" bluetooth 2>/dev/null || true
  # keyring for every user session: Discord, VS Code, Chromium keep their logins
  $SUDO systemctl --global enable gnome-keyring-daemon.socket 2>/dev/null || true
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
  link waybar/config.jsonc  "$CFG/waybar/config.jsonc"
  link waybar/style.css     "$CFG/waybar/style.css"
  link fuzzel/fuzzel.ini    "$CFG/fuzzel/fuzzel.ini"
  link swaync/config.json   "$CFG/swaync/config.json"
  link swaync/style.css     "$CFG/swaync/style.css"
  link kitty/kitty.conf     "$CFG/kitty/kitty.conf"
  link hypr/hyprlock.conf   "$CFG/hypr/hyprlock.conf"
  link starship.toml        "$CFG/starship.toml"
  for d in "$HERE"/applications/*.desktop; do
    link "applications/$(basename "$d")" "$HOME/.local/share/applications/$(basename "$d")"
  done

  # anything the desktop needs and the system part didn't get (or --user alone): install it now
  "$HERE/bin/shadow-need" --core </dev/null || echo "  ▲ some packages are still missing — shadow-need --core"

  echo "■ Shadow icons → ~/.local/share/icons (one style for drawer, dock, launcher, settings)"
  local IC="$HOME/.local/share/icons/hicolor/scalable/apps"
  mkdir -p "$IC"
  for i in "$HERE"/icons/hicolor/scalable/apps/*.svg; do ln -sfn "$i" "$IC/$(basename "$i")"; done
  [[ -f $HOME/.local/share/icons/hicolor/index.theme ]] || cp /usr/share/icons/hicolor/index.theme "$HOME/.local/share/icons/hicolor/" 2>/dev/null || true
  gtk-update-icon-cache -qtf "$HOME/.local/share/icons/hicolor" 2>/dev/null || true

  # the display face, before anything is rendered with it (also without the --system part)
  if ! fc-list 2>/dev/null | grep -qi "shdntw sakura"; then
    mkdir -p "$HOME/.local/share/fonts"
    ln -sfn "$HERE/fonts/shdntw-sakura/ShdntwSakura-Regular.ttf" "$HOME/.local/share/fonts/ShdntwSakura-Regular.ttf"
    fc-cache -f "$HOME/.local/share/fonts" >/dev/null 2>&1 || true
  fi

  echo "■ rendering wallpapers → $SHARE/wallpapers (add your own in ~/Pictures/Wallpapers)"
  mkdir -p "$SHARE/wallpapers" "$HOME/Pictures/Wallpapers" "$CFG/shadow-niri"
  for svg in "$HERE"/art/wallpapers/*.svg; do
    rsvg-convert -w 2560 -h 1600 -o "$SHARE/wallpapers/$(basename "$svg" .svg).png" "$svg" \
      || echo "  ▲ couldn't render $(basename "$svg") (librsvg missing?)"
  done
  rm -f "$SHARE/wallpaper.png"     # pre-settings location
  # first install: start on the contour wallpaper; afterwards keep whatever was picked in 設定 SETTINGS
  # first install, or still on a bundled wallpaper from before the prism theme: start on the prism one.
  # A wallpaper you picked yourself (your own image, or prism already) is kept.
  local curw; curw=$("$HERE/bin/shadow-wallpaper" current 2>/dev/null)
  if [[ -z $curw || ! -f $curw || $curw == "$SHARE"/wallpapers/shadow-@(contour|grid|horizon).png && ! -f $CFG/shadow-niri/.prism ]]; then
    touch "$CFG/shadow-niri/.prism"
    WAYLAND_DISPLAY="${NIRI_SOCKET:+${WAYLAND_DISPLAY:-}}" "$HERE/bin/shadow-wallpaper" set "$SHARE/wallpapers/shadow-prism.png" fill
  else
    WAYLAND_DISPLAY="${NIRI_SOCKET:+${WAYLAND_DISPLAY:-}}" "$HERE/bin/shadow-wallpaper" restore
  fi

  echo "■ niri config (rendered from niri/config.kdl + your 設定 SETTINGS)"
  "$HERE/bin/shadow-settings" --apply || echo "  ▲ niri config not written — see above"

  echo "■ app fixes (file pickers, Electron / Discord Wayland flags, default browser)"
  "$HERE/bin/shadow-fix" apply picker electron bundled browser </dev/null | sed 's/^/  /' || true

  echo "■ dark GTK3 + GTK4 + Qt, Papirus icons, Adwaita cursor"
  local cur; cur=$("$HERE/bin/shadow-settings" --get appearance.cursor_size 2>/dev/null); cur=${cur:-24}
  if command -v gsettings >/dev/null; then
    gsettings set org.gnome.desktop.interface color-scheme prefer-dark 2>/dev/null || true
    gsettings set org.gnome.desktop.interface gtk-theme adw-gtk3-dark 2>/dev/null || true
    gsettings set org.gnome.desktop.interface icon-theme Papirus-Dark 2>/dev/null || true
    gsettings set org.gnome.desktop.interface cursor-theme Adwaita 2>/dev/null || true
    gsettings set org.gnome.desktop.interface cursor-size "$cur" 2>/dev/null || true
  fi
  # settings.ini: read when there is no session bus yet (archinstall chroot) and by apps that skip the
  # portal. Only keys that are missing are added — your own choices stay.
  for v in 3.0 4.0; do
    f="$CFG/gtk-$v/settings.ini"
    mkdir -p "$(dirname "$f")"
    [[ -s $f ]] || echo '[Settings]' > "$f"
    grep -q '^\[Settings\]' "$f" || sed -i '1i [Settings]' "$f"
    for kv in gtk-application-prefer-dark-theme=1 gtk-icon-theme-name=Papirus-Dark gtk-cursor-theme-name=Adwaita \
              "gtk-cursor-theme-size=$cur" $([[ $v == 3.0 ]] && echo gtk-theme-name=adw-gtk3-dark); do
      grep -q "^${kv%%=*}=" "$f" || sed -i "/^\[Settings\]/a $kv" "$f"
    done
    # one icon theme everywhere (drawer, dock, launcher, apps): mixed themes are what made icons inconsistent
    sed -i 's/^gtk-icon-theme-name=.*/gtk-icon-theme-name=Papirus-Dark/' "$f"
  done
  # X11 apps that read the cursor from the default theme instead of XCURSOR_THEME
  mkdir -p "$HOME/.icons/default"
  [[ -e $HOME/.icons/default/index.theme ]] || printf '[Icon Theme]\nInherits=Adwaita\n' > "$HOME/.icons/default/index.theme"

  grep -q 'starship init zsh' "$HOME/.zshrc" 2>/dev/null || echo 'eval "$(starship init zsh)"' >> "$HOME/.zshrc"
  mkdir -p "$HOME/Pictures/Screenshots"
  id -nG "$USER" | grep -qw wheel || echo "  ▲ $USER isn't in wheel: sudo usermod -aG wheel $USER (needed for sudo/polkit prompts)"

  # live session: pick up the new bars / notifications / idle times without logging out
  if [[ -n ${NIRI_SOCKET:-} ]]; then
    echo "■ reloading the running session"
    "$HERE/bin/shadow-reload" --no-render --quiet | sed 's/^/  /' || true
  fi
}

boot_part() {
  echo "■ boot chain: ${BOOT[*]}"
  local y=(); (( YES || BOOT_YES )) && y=(--yes)
  bash "$HERE/boot/install-boot.sh" "${y[@]}" "${BOOT[@]}"
}

if (( DO_SYSTEM )) && (( DO_USER )) && [[ $EUID -eq 0 ]]; then
  echo "run ./install.sh as your normal user (it asks sudo for the system part)," >&2
  echo "or split it: sudo ./install.sh --system, then ./install.sh --user" >&2
  exit 1
fi
(( DO_SYSTEM )) && system_part
(( DO_USER )) && user_part
# No splash yet? Offer it (the boot chain changes boot files, so it is asked, never done silently).
# Asked on the terminal even under `curl | bash`, where stdin is the script itself.
BOOT_YES=0
if (( ! ${#BOOT[@]} && DO_SYSTEM && ! YES )) && [[ ! -d /usr/share/plymouth/themes/shadow-niri ]] && ! in_chroot \
   && { exec 3</dev/tty; } 2>/dev/null; then
  read -rp "■ Also install the boot splash + GRUB theme (shows shdntw//sakura while booting)? [Y/n] " r <&3 || r=n
  exec 3<&-
  if [[ ! $r =~ ^[Nn] ]]; then BOOT=(--grub --plymouth --quiet); BOOT_YES=1; fi
fi
(( ${#BOOT[@]} )) && boot_part
# 芸 ArtCraft: the Crafting Apps (getartcraft.com/apps). Big downloads, so asked, never assumed.
if (( DO_USER && ! YES )) && command -v pacman >/dev/null && ! pacman -Q ai.storyteller.craft-launcher >/dev/null 2>&1 \
   && { exec 3</dev/tty; } 2>/dev/null; then
  read -rp "■ Install the ArtCraft Launcher (installs + updates PhotoCraft, VectorCraft, FilmCraft…)? [y/N] " r <&3 || r=n
  exec 3<&-
  [[ $r =~ ^[Yy] ]] && "$HERE/bin/shadow-artcraft" install craft-launcher </dev/tty || true
fi

cat <<'EOF'
■ DONE
  Start from a TTY:    niri-session      (or pick "Niri" in your display manager)
  Campus Wi-Fi:        shadow-wifi campus ucalgary     /  shadow-wifi campus eduroam
  Boot chain (opt-in): ./boot/install-boot.sh --dry-run   then without --dry-run
  Something won't open: shadow-doctor   (shadow-doctor --fix repairs it)
  Art apps:            設定 SETTINGS → 芸 ARTCRAFT   or   shadow-artcraft install photocraft vectorcraft …
  Keys: Mod+Return term · Mod+Space 始 apps · Mod+D quick launch · Mod+Comma 設定 settings
        Mod+Shift+W next wallpaper · Mod+A quick · Mod+W widgets · Mod+N net
        Mod+Shift+H fix · Mod+U update · Mod+H/L columns · Mod+O overview · Mod+F1 all keys
EOF
