#!/usr/bin/env bash
# shdntw//sakura installer — Arch Linux and Fedora. Runs from a plain text console on a fresh install:
# no desktop, display or graphical login is needed (or used) at any point.
#
#   ./install.sh                  EVERYTHING, all in one: packages, tools, font, configs, wallpapers, services,
#                                 the boot menu theme, the boot splash, the login screen with its picture and
#                                 the silent boot / shutdown. One question at the start, then it runs through.
#   --yes                         not even that question (pacman --noconfirm / dnf -y too)
#   --no-boot                     leave GRUB / Plymouth / the login screen / the kernel line alone
#   --boot=grub,plymouth,greetd,quiet   only those boot parts
#   --tui-login                   the console login (tuigreet) instead of the one with the picture (ReGreet)
#   --no-compositor               don't build sakura-wm (the shdntw//sakura compositor, a niri fork; ~15 min)
#   --artcraft                    also the ArtCraft Launcher (big download: PhotoCraft, VectorCraft, …)
#   --system [--yes]              root part only: packages, tools in /usr/local/bin, font, services, boot chain
#   --user                        user part only: configs into ~/.config, wallpapers, prompt (no sudo)
#
# One line, on a fresh Arch or Fedora install, as your normal user (a text console is enough):
#   curl -fsSL https://raw.githubusercontent.com/namixayah/shadow-niri/main/get.sh | bash
#
# Safe inside archinstall's chroot: services are enabled without being started.
# Existing files are backed up, never overwritten (configs: *.bak-DATE, boot files: *.shadow-bak-DATE).
set -euo pipefail
shopt -s extglob

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
STAMP="$(date +%Y%m%d-%H%M%S)"
DO_SYSTEM=1; DO_USER=1; YES=0; ARTCRAFT=0; TUI_LOGIN=(); COMPOSITOR=1
BOOT=(--greetd --grub --plymouth --quiet)        # all in one: the boot chain is part of the install
for a in "$@"; do
  case $a in
    --system) DO_USER=0 ;;
    --user)   DO_SYSTEM=0 ;;
    --yes|--noconfirm|-y) YES=1 ;;
    --boot)   BOOT=(--greetd --grub --plymouth --quiet) ;;
    --boot=*) BOOT=(); IFS=, read -ra _parts <<<"${a#*=}"; for p in "${_parts[@]}"; do BOOT+=("--$p"); done ;;
    --no-boot) BOOT=() ;;
    --tui-login) TUI_LOGIN=(--tui-login) ;;
    --artcraft) ARTCRAFT=1 ;;
    --no-compositor) COMPOSITOR=0 ;;
    --compositor) COMPOSITOR=1 ;;
    -h|--help) sed -n '2,20p' "$0"; exit 0 ;;
    *) echo "unknown option: $a" >&2; exit 2 ;;
  esac
done

SUDO=sudo; [[ $EUID -eq 0 ]] && SUDO=""
chmod +x "$HERE/bin/shadow-pkg" 2>/dev/null || true
DISTRO=$("$HERE/bin/shadow-pkg" distro)
DISTRO_NAME=$( . /etc/os-release 2>/dev/null; echo "${PRETTY_NAME:-$DISTRO}" )
if [[ $DISTRO == unknown ]]; then
  echo "shdntw//sakura installs on Arch Linux or Fedora (found: $DISTRO_NAME)" >&2; exit 1
fi
in_chroot() { systemd-detect-virt --chroot >/dev/null 2>&1; }

PKGS=(
  # compositors + session: Wayfire (the shdntw//sakura desktop) and niri (the fallback)
  wayfire xdg-desktop-portal-wlr wlr-randr slurp
  niri xwayland-satellite xdg-desktop-portal-gnome xdg-desktop-portal-gtk polkit-gnome
  gnome-keyring xdg-utils
  # shell: bars, launcher, notifications + quick settings, lock, idle, wallpaper
  waybar fuzzel swaync hyprlock swayidle swaybg libnotify
  # 始 app drawer + 設定 settings (GTK4 / Python), icons for the drawer, dock and launcher
  python python-gobject python-cairo gtk4 gtk4-layer-shell papirus-icon-theme
  # apps' windows on niri: Qt native on Wayland, dark GTK3 theme, one cursor theme, clipboard tools
  qt5-wayland qt6-wayland adw-gtk-theme adwaita-icon-theme wl-clipboard
  # terminal + TUI apps
  kitty zsh starship btop yazi fastfetch
  # network (UC-Secure / eduroam), audio, power, brightness, Bluetooth
  networkmanager network-manager-applet iw curl pipewire pipewire-pulse wireplumber libpulse pavucontrol
  power-profiles-daemon brightnessctl bluez bluez-utils
  # helpers the Shadow tools use
  pacman-contrib jq librsvg git pciutils
  # ファイル FILES: trash, drives, phones and network shares (gvfs), mounting without root (udisks2)
  gvfs udisks2
  # 撮影 shadow-shot: grim is the fallback when the compositor can't capture itself
  grim
  # fonts: mono + Japanese labels, plus Latin + emoji so Discord / Firefox never show boxes
  ttf-jetbrains-mono ttf-jetbrains-mono-nerd noto-fonts noto-fonts-cjk noto-fonts-emoji
)

# ------------------------------------------------------------------ system part (root)
system_part() {
  echo "■ shdntw//sakura // installing packages ($DISTRO)"
  # Arch names everywhere; shadow-pkg turns them into Fedora's and skips what a distro doesn't ship
  "$HERE/bin/shadow-pkg" install $( ((YES)) && echo --yes ) "${PKGS[@]}" \
    || echo "  ▲ some packages didn't install — the rest goes on; later: shadow-need --core"
  if [[ $DISTRO == fedora ]]; then
    # Fedora Server / minimal: no graphics stack at all (Mesa drivers, Xwayland, input): the desktop
    # couldn't draw anything. The base-graphical group (base-x before Fedora 40) plus the drivers.
    echo "■ graphics stack (Fedora Server has none)"
    $SUDO dnf group install -y base-graphical 2>/dev/null || $SUDO dnf group install -y base-x 2>/dev/null \
      || echo "  ▲ the base-graphical group didn't install — installing the drivers on their own"
    "$HERE/bin/shadow-pkg" install --yes mesa-dri-drivers mesa-vulkan-drivers mesa-libEGL mesa-libgbm \
      libglvnd-egl xorg-x11-server-Xwayland libinput xkeyboard-config dbus-daemon \
      google-noto-sans-jp-fonts || true
  fi

  echo "■ Shadow tools into /usr/local/bin (始 apps · 設定 settings · 壁紙 wallpaper · 網 net · 修理 fix · 更新 update · 電 power · 卓 widgets)"
  chmod +x "$HERE"/bin/* "$HERE"/boot/*.sh "$HERE"/boot/*/pieces.sh
  # on PATH for everything niri spawns, unlike ~/.local/bin
  for t in "$HERE"/bin/*; do
    [[ -f $t && $t != *.py ]] || continue        # shadow_authui.py etc. are libraries, not commands
    $SUDO ln -sfn "$t" "/usr/local/bin/$(basename "$t")"
  done

  # 施錠 the lock screen's password rules, and passwordless ArtCraft installs for sudo (wheel) users: only the
  # root helper that installs the Craft apps' own checksum-verified packages (system/artcraft/)
  echo "■ lock screen (PAM) · ArtCraft installs without a password for sudo users"
  $SUDO install -Dm644 "$HERE/system/pam.d-shadow-lock" /etc/pam.d/shadow-lock
  # 選 the file chooser every app gets (portal backend: ファイル FILES, or yazi in TUI mode; no Nautilus)
  $SUDO install -Dm644 "$HERE/system/portal/shdntw.portal" /usr/share/xdg-desktop-portal/portals/shdntw.portal
  $SUDO install -Dm644 "$HERE/system/portal/org.freedesktop.impl.portal.desktop.shdntw.service" \
    /usr/share/dbus-1/services/org.freedesktop.impl.portal.desktop.shdntw.service
  $SUDO install -Dm755 -o root -g root "$HERE/system/artcraft/artcraft-root" /usr/lib/shadow-niri/artcraft-root
  $SUDO install -Dm644 "$HERE/system/artcraft/org.shdntw.sakura.artcraft.policy" /usr/share/polkit-1/actions/org.shdntw.sakura.artcraft.policy
  $SUDO install -Dm644 "$HERE/system/artcraft/49-shdntw-artcraft.rules" /etc/polkit-1/rules.d/49-shdntw-artcraft.rules

  # the shdntw//sakura display face (Latin + Japanese) for everyone, the login and boot renders too
  echo "■ font: shdntw sakura → /usr/local/share/fonts"
  $SUDO install -Dm644 "$HERE/fonts/shdntw-sakura/ShdntwSakura-Regular.ttf" /usr/local/share/fonts/shdntw-sakura/ShdntwSakura-Regular.ttf
  $SUDO install -Dm644 "$HERE/fonts/shdntw-sakura/OFL.txt" /usr/local/share/fonts/shdntw-sakura/OFL.txt
  $SUDO fc-cache -f /usr/local/share/fonts >/dev/null 2>&1 || true
  # login entries: 端窓 shdntw//sakura hybrid (niri + the hybrid layer) and 端 terminal; plain niri stays
  echo "■ login sessions: shdntw//sakura hybrid · terminal (plain niri is the fallback)"
  $SUDO install -Dm644 "$HERE/boot/greetd/shdntw-hybrid.desktop" /usr/share/wayland-sessions/shdntw-hybrid.desktop
  $SUDO install -Dm644 "$HERE/boot/greetd/shdntw-tui.desktop" /usr/share/wayland-sessions/shdntw-tui.desktop
  # 桜 the Wayfire session: Wayfire + the shdntw config; `niri msg` answered from Wayfire (shadow-wfmsg),
  # so every shdntw tool works there unchanged. Falls back to niri if Wayfire can't start.
  echo "■ login session: shdntw//sakura — Wayfire (falls back to niri)"
  $SUDO install -Dm755 "$HERE/wayfire/shdntw-wayfire-session" /usr/local/bin/shdntw-wayfire-session
  $SUDO install -Dm644 "$HERE/wayfire/shdntw-wayfire.desktop" /usr/share/wayland-sessions/shdntw-wayfire.desktop
  $SUDO install -d /usr/local/lib/shdntw/wayfire-bin
  $SUDO ln -sfn "$HERE/bin/shadow-wfmsg" /usr/local/lib/shdntw/wayfire-bin/niri
  $SUDO install -Dm644 "$HERE/wayfire/wayfire.ini" /usr/local/lib/shdntw/wayfire.ini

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
  link wayfire/wayfire.ini  "$CFG/wayfire.ini"
  link wayfire/wayfire-portals.conf "$CFG/xdg-desktop-portal/wayfire-portals.conf"
  for d in "$HERE"/applications/*.desktop; do
    link "applications/$(basename "$d")" "$HOME/.local/share/applications/$(basename "$d")"
  done

  echo "■ ファイル FILES → default file manager (folders, \"show in folder\" from browsers, Discord, downloads)"
  # D-Bus starts shadow-files when an app asks org.freedesktop.FileManager1 to show a file
  mkdir -p "$HOME/.local/share/dbus-1/services"
  cat > "$HOME/.local/share/dbus-1/services/org.freedesktop.FileManager1.service" <<EOF
[D-BUS Service]
Name=org.freedesktop.FileManager1
Exec=$HERE/bin/shadow-files --gapplication-service
EOF
  echo "■ 選 file chooser → ファイル FILES for every app's open / save dialog (yazi in TUI mode)"
  "$HERE/bin/shadow-fix" apply picker </dev/null >/dev/null 2>&1 \
    || echo "  ▲ couldn't set the file chooser portal — 修理 FIX CENTER → File pickers"
  update-desktop-database -q "$HOME/.local/share/applications" 2>/dev/null || true
  xdg-mime default org.shdntw.sakura.Files.desktop inode/directory application/x-gnome-saved-search 2>/dev/null \
    || echo "  ▲ couldn't set the default file manager (xdg-utils missing?) — 修理 FIX CENTER → Folders"
  # a desktop-specific list (niri-mimeapps.list) wins over mimeapps.list: don't let an old one keep Nautilus
  for f in "$CFG/niri-mimeapps.list" "$CFG/sakura-mimeapps.list"; do
    [[ -f $f ]] && grep -q '^inode/directory=' "$f" \
      && sed -i 's|^inode/directory=.*|inode/directory=org.shdntw.sakura.Files.desktop;|' "$f"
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
  echo "■ boot chain: ${BOOT[*]#--}"
  # confirmed once at the start: no question per part. A failing part doesn't undo the desktop.
  bash "$HERE/boot/install-boot.sh" --yes "${BOOT[@]}" "${TUI_LOGIN[@]}" || echo "  ▲ the boot chain stopped early — see above; rerun: ./boot/install-boot.sh"
}

# one question at the start, on the terminal even under `curl | bash` (stdin is the script there)
confirm_plan() {
  (( YES )) && return 0
  { exec 3</dev/tty; } 2>/dev/null || return 0         # no terminal at all: go ahead, like --yes
  local boot_txt="boot menu theme · boot splash · login screen ($([[ -n ${TUI_LOGIN[*]} ]] && echo console || echo with picture)) · silent boot + shutdown"
  (( ${#BOOT[@]} == 4 )) || boot_txt="boot parts: ${BOOT[*]//--/}"
  (( ${#BOOT[@]} )) || boot_txt="boot chain: skipped (--no-boot)"
  cat <<PLAN

■ shdntw//sakura — all in one
  on        $DISTRO_NAME
  desktop   Wayfire (floating, snapping, cube, expo, scale) · niri as the fallback · bar · drawer · settings
            terminal UI · fix center · lock screen · wallpapers
  font      shdntw sakura (Latin + Japanese) for the theme, boot and login
  system    packages · NetworkManager (Wi-Fi fixes) · Bluetooth · power profiles · keyring
  $( ((DO_SYSTEM)) && echo "boot      $boot_txt" || echo "boot      (not with --user)")
  wm        $( ((COMPOSITOR && DO_SYSTEM && DO_USER)) && echo "sakura-wm (niri fork) + sakura (from scratch, built-in lock + password prompts), built from source (~25 min, niri stays as the fallback)" || echo "plain niri + the hybrid layer (sakura-wm: ./compositor/build.sh)")
  artcraft  $( ((ARTCRAFT)) && echo "ArtCraft Launcher" || echo "no (add --artcraft, or later: 設定 SETTINGS → 芸 ARTCRAFT)")
  Every file it replaces is backed up. Your sudo password is asked once.

PLAN
  local r
  read -rp "■ Install everything? [Y]es / [s]kip the boot part / [n]o " r <&3 || r=y
  exec 3<&-
  case $r in
    [Nn]*) echo "nothing changed."; exit 0 ;;
    [Ss]*) BOOT=() ;;
  esac
}

if (( DO_SYSTEM )) && (( DO_USER )) && [[ $EUID -eq 0 ]]; then
  echo "run ./install.sh as your normal user (it asks sudo for the system part)," >&2
  echo "or split it: sudo ./install.sh --system, then ./install.sh --user" >&2
  exit 1
fi
confirm_plan
# sudo once up front and kept alive, so a long install doesn't stop halfway for the password again
if (( DO_SYSTEM )) && [[ -n $SUDO ]]; then
  $SUDO -v || { echo "sudo is needed for the system part" >&2; exit 1; }
  while true; do sleep 50; $SUDO -n true 2>/dev/null || exit; kill -0 $$ 2>/dev/null || exit; done &
  KEEPALIVE=$!; trap 'kill $KEEPALIVE 2>/dev/null' EXIT
fi
(( DO_SYSTEM )) && system_part
(( DO_USER )) && user_part
(( DO_SYSTEM && ${#BOOT[@]} )) && boot_part
# 桜 sakura-wm: the compositor, built last so a long compile can't hold up the rest. If it fails, the
# niri and hybrid login entries work as before.
if (( DO_SYSTEM && DO_USER && COMPOSITOR )); then
  echo "■ sakura-wm compositor"
  bash "$HERE/compositor/build.sh" || echo "  ▲ sakura-wm didn't build — log in to “shdntw//sakura hybrid” or “niri”; retry: ./compositor/build.sh"
  # 桜 sakura: the compositor written from scratch (smithay), with its own lock screen and password prompts
  echo "■ sakura compositor (native)"
  bash "$HERE/sakura/build.sh" || echo "  ▲ sakura didn't build — the other login entries work as before; retry: ./sakura/build.sh"
fi
# 芸 ArtCraft: the Crafting Apps (getartcraft.com/apps). Big downloads: only with --artcraft.
if (( DO_USER && ARTCRAFT )) && [[ $DISTRO != arch ]]; then
  echo "  ▲ ArtCraft's packages are built for Arch — on $DISTRO_NAME use the AppImages from getartcraft.com"
elif (( DO_USER && ARTCRAFT )) && ! pacman -Q ai.storyteller.craft-launcher >/dev/null 2>&1; then
  echo "■ ArtCraft Launcher"
  "$HERE/bin/shadow-artcraft" install craft-launcher || echo "  ▲ ArtCraft didn't install — 設定 SETTINGS → 芸 ARTCRAFT"
fi

cat <<'EOF'
■ DONE — reboot to see all of it (boot menu, splash, login picture)
  Log in:              pick "shdntw//sakura — Wayfire" on the login screen (remembered after that);
                       "niri" is the fallback, "shdntw//sakura — terminal" the TUI only
  Campus Wi-Fi:        shadow-wifi campus ucalgary     /  shadow-wifi campus eduroam
  Boot chain again:    ./boot/install-boot.sh   (one part: --grub --plymouth --greetd --quiet)
  Something won't open: shadow-doctor   (shadow-doctor --fix repairs it)
  Art apps:            設定 SETTINGS → 芸 ARTCRAFT   or   shadow-artcraft install photocraft vectorcraft …
  Keys: Mod+Return term · Mod+Space 始 apps · Mod+D quick launch · Mod+Comma 設定 settings
        Mod+Shift+W next wallpaper · Mod+A quick · Mod+W widgets · Mod+N net
        Mod+Shift+H fix · Mod+U update · Mod+H/L columns · Mod+O overview · Mod+F1 all keys
EOF
