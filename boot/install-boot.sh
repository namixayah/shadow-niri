#!/usr/bin/env bash
# shdntw//sakura — boot chain installer (GRUB theme, Plymouth splash, greetd login).
# Opt-in and separate from ./install.sh because it changes boot files.
# Asks before each step, backs up every file it edits (*.shadow-bak-DATE), changes nothing on --dry-run.
#   ./boot/install-boot.sh [--dry-run] [--yes] [--grub] [--plymouth] [--greetd] [--tui-login]   (no part named = all three)
#   --quiet       only the silent boot / shutdown part (also runs as part of the default set)
#   --tui-login   the console login (tuigreet) instead of the graphical one with the picture (ReGreet)
#   --yes answers every question with yes (for archinstall / unattended setups); runs as root or via sudo
set -euo pipefail
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
STAMP=$(date +%Y%m%d-%H%M%S)

DRY=0; YES=0; TUI_LOGIN=0; WANT=()
for a in "$@"; do case $a in --yes) YES=1 ;; --dry-run) DRY=1 ;; --tui-login) TUI_LOGIN=1 ;;
  --grub|--plymouth|--greetd|--quiet) WANT+=("${a#--}") ;; esac; done
(( ${#WANT[@]} )) || WANT=(greetd grub plymouth quiet)

run() { echo "  \$ $*"; (( DRY )) || "$@"; }
ask() { if (( YES )); then echo "■ $1 [yes]"; return 0; fi; read -rp "■ $1 [y/N] " r; [[ $r == y || $r == Y ]]; }
SUDO=sudo; [[ $EUID -eq 0 ]] && SUDO=""
# Arch or Fedora (shadow-pkg maps the package names). Fedora: grub2-*, dracut, grubby, no pacman hooks.
PKG="$HERE/../bin/shadow-pkg"; DISTRO=$(bash "$PKG" distro)
pkgi() { run $SUDO bash "$PKG" install --yes "$@"; }
if [[ $DISTRO == fedora ]]; then MKCONFIG=grub2-mkconfig; MKFONT=grub2-mkfont; GRUBCFG=/boot/grub2/grub.cfg
else MKCONFIG=grub-mkconfig; MKFONT=grub-mkfont; GRUBCFG=/boot/grub/grub.cfg; fi
# a package-manager hook that reruns a fix after an update (pacman hook on Arch, dnf5 action on Fedora)
pkg_hook() {   # pkg_hook NAME.hook PACKAGE-GLOB SCRIPT
  if [[ $DISTRO == arch ]]; then run $SUDO install -Dm644 "$1" "/etc/pacman.d/hooks/$(basename "$1")"
  elif [[ -d /etc/dnf/libdnf5-plugins/actions.d ]]; then
    (( DRY )) || printf 'post_transaction:%s:in::%s\n' "$2" "$3" \
      | $SUDO tee "/etc/dnf/libdnf5-plugins/actions.d/shdntw-$(basename "$1" .hook).actions" >/dev/null
  fi
}
backup() { if [[ -f $1 ]]; then run $SUDO cp -p "$1" "$1.shadow-bak-$STAMP"; fi; }
TMP=$(mktemp -d); trap 'rm -rf "$TMP"' EXIT

# Paper, night (sumi and washi, one seal-red mark) for everything before the desktop: GRUB, the splash and the
# login are written in the theme's tokens and painted here (lib/shdntw/theme.py through shadow-theme)
paint() { python3 "$HERE/../bin/shadow-theme" paint night; }

# the screen GRUB, the splash and the login are drawn for (boot/screen.sh: the built-in panel's native mode),
# and F, its height against the 1920×1080 the pictures were laid out for (never below 1)
read -r SCREEN_W SCREEN_H _ _ SCREEN_SCALE < <(sh "$HERE/screen.sh")
F=$(awk -v h="$SCREEN_H" 'BEGIN { f = h / 1080; if (f < 1) f = 1; printf "%.3f", f }')
# a 16:9 picture that covers the screen without stretching: BG_W × BG_H (cropped to the screen)
BG_W=$SCREEN_W; BG_H=$SCREEN_H
if (( SCREEN_W * 9 < SCREEN_H * 16 )); then BG_W=$(( SCREEN_H * 16 / 9 )); else BG_H=$(( SCREEN_W * 9 / 16 )); fi
echo "■ screen ${SCREEN_W}×${SCREEN_H} (pictures ×$F, desktop scale $SCREEN_SCALE)"

pkgi librsvg ttf-jetbrains-mono

# the shdntw sakura face: the GRUB background and menu, the splash pictures and the login screen are
# drawn with it, so it has to be installed system-wide before anything is rendered
FACE="$HERE/../fonts/shdntw-sakura/ShdntwSakura-Regular.ttf"
if [[ -f $FACE ]] && ! fc-list 2>/dev/null | grep -qi "shdntw sakura"; then
  run $SUDO install -Dm644 "$FACE" /usr/local/share/fonts/shdntw-sakura/ShdntwSakura-Regular.ttf
  run $SUDO install -Dm644 "$HERE/../fonts/shdntw-sakura/OFL.txt" /usr/local/share/fonts/shdntw-sakura/OFL.txt
  (( DRY )) || $SUDO fc-cache -f /usr/local/share/fonts >/dev/null 2>&1 || true
fi

# ---------------------------------------------------------------- GRUB
grub() {
  if ! command -v $MKCONFIG >/dev/null || [[ ! -f /etc/default/grub ]]; then
    echo "  GRUB isn't installed — skipping (systemd-boot can't be themed; Plymouth below still applies)."; return
  fi
  ask "Install the GRUB theme and set GRUB_THEME in /etc/default/grub?" || return 0
  # Fedora: grub2-mkfont comes in grub2-tools-extra (not on Server)
  [[ $DISTRO == fedora ]] && ! command -v $MKFONT >/dev/null && pkgi grub2-tools-extra
  local dest=/usr/share/grub/themes/shadow-niri font
  # Fedora: GRUB reads its theme from /boot (often its own partition), not /usr
  [[ $DISTRO == fedora ]] && dest=/boot/grub2/themes/shadow-niri
  mkdir -p "$TMP/grub"
  # drawn for this screen's own resolution (a 2560×1600 panel got a stretched 1920×1080 picture and tiny
  # text): the background at its size, the fonts and rows scaled by height / 1080
  local W=$SCREEN_W H=$SCREEN_H
  sz() { awk -v n="$1" -v f="$F" 'BEGIN { v = int(n * f + 0.5); if (v < n) v = n; print v }'; }
  sed -e "s/ShadowMono Regular 16/ShadowMono Regular $(sz 16)/; s/Shdntw Regular 16/Shdntw Regular $(sz 16)/g" \
      -e "s/Shdntw Regular 12/Shdntw Regular $(sz 12)/; s/item_height = 44/item_height = $(sz 44)/" \
      -e "s/item_padding = 18/item_padding = $(sz 18)/; s/item_spacing = 6/item_spacing = $(sz 6)/" \
      -e "s/^  height = 2$/  height = $(sz 2)/" "$HERE/grub/theme.txt" | paint > "$TMP/grub/theme.txt"
  local BW=$BG_W BH=$BG_H          # GRUB crops it to the screen (desktop-image-scale-method: crop)
  # the wallpaper names this system: "FEDORA LINUX 45", "ARCH LINUX // ROLLING"
  local target; target=$( . /etc/os-release 2>/dev/null; echo "${NAME:-Linux} ${VERSION_ID:-// ROLLING}" | tr '[:lower:]' '[:upper:]')
  sed "s|@DISTRO@|${target//&/and}|" "$HERE/grub/background.svg" | paint > "$TMP/grub/background.svg"
  rsvg-convert -w "$BW" -h "$BH" -o "$TMP/grub/background.png" "$TMP/grub/background.svg"
  rm -f "$TMP/grub/background.svg"
  paint < "$HERE/grub/pieces.sh" > "$TMP/grub-pieces.sh"; bash "$TMP/grub-pieces.sh" "$TMP/grub"
  # the console's background (what shows the moment an entry boots, and behind C / E): the wallpaper, dimmed
  printf '%s\n' '<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="1920" height="1080">' \
    '<image width="1920" height="1080" xlink:href="background.png"/>' \
    '<rect width="1920" height="1080" fill="#0C0C0B" fill-opacity=".62"/></svg>' > "$TMP/grub/terminal-bg.svg"
  rsvg-convert -w "$BW" -h "$BH" -o "$TMP/grub/terminal-bg.png" "$TMP/grub/terminal-bg.svg" \
    || cp "$TMP/grub/background.png" "$TMP/grub/terminal-bg.png"
  rm -f "$TMP/grub/terminal-bg.svg"
  font=$(fc-match -f '%{file}' 'JetBrains Mono:style=Regular')
  # the menu in Paper's face (IBM Plex Sans), the console stays monospaced
  local menuface; menuface=$(fc-match -f '%{file}' 'IBM Plex Sans:style=Regular')
  [[ $menuface == *[Pp]lex* ]] || menuface="$HERE/../fonts/shdntw-sakura/ShdntwSakura-Regular.ttf"
  for s in $(sz 12) $(sz 16) $(sz 18); do $MKFONT -n ShadowMono -s "$s" -o "$TMP/grub/shadowmono-$s.pf2" "$font"; done
  # the shdntw sakura face for the menu (Latin + arrows/shapes only: GRUB loads the whole font into memory)
  local face=$menuface
  for s in $(sz 12) $(sz 16); do
    $MKFONT -n Shdntw -s "$s" -r 0x20-0x7E,0xA0-0x17F,0x2010-0x2027,0x2190-0x21FF,0x25A0-0x25FF \
      -o "$TMP/grub/shdntw-$s.pf2" "$face" 2>/dev/null \
      || $MKFONT -n Shdntw -s "$s" -o "$TMP/grub/shdntw-$s.pf2" "$font"    # same name, JetBrains Mono
  done
  run $SUDO mkdir -p "$dest"
  run $SUDO rm -f "$dest"/terminal_{c,n,s,e,w,ne,nw,se,sw}.png      # the old console box (the black square)
  run $SUDO rm -f "$dest"/*.pf2                                      # fonts of an earlier size
  run $SUDO cp -r "$TMP/grub/." "$dest/"
  # GRUB skips GRUB_BACKGROUND when there's a theme: this sets the console's background after the theme
  paint < "$HERE/grub/06_shdntw_background" > "$TMP/06_shdntw_background"
  run $SUDO install -Dm755 "$TMP/06_shdntw_background" /etc/grub.d/06_shdntw_background
  backup /etc/default/grub
  run $SUDO sed -i -E '/^#?GRUB_THEME=/d; /^#?GRUB_GFXMODE=/d; /^#?GRUB_GFXPAYLOAD_LINUX=/d' /etc/default/grub
  # the panel's native mode first (sharp), auto if the firmware doesn't offer it; keep: the kernel and the
  # splash take over that mode as it is, so the screen doesn't blank and re-light between them
  (( DRY )) || printf 'GRUB_THEME="%s/theme.txt"\nGRUB_GFXMODE=%sx%s,auto\nGRUB_GFXPAYLOAD_LINUX=keep\n' "$dest" "$W" "$H" | $SUDO tee -a /etc/default/grub >/dev/null
  # a text-mode menu never shows the theme (Fedora sets GRUB_TERMINAL_OUTPUT="console"): graphics instead
  if grep -qE '^GRUB_TERMINAL(_OUTPUT)?="?console"?' /etc/default/grub; then
    run $SUDO sed -i -E 's/^(GRUB_TERMINAL(_OUTPUT)?)="?console"?/\1="gfxterm"/' /etc/default/grub
  fi
  # Fedora hides the menu unless the last boot failed (menu_auto_hide in grubenv): show it
  if [[ $DISTRO == fedora ]] && command -v grub2-editenv >/dev/null; then
    run $SUDO grub2-editenv - unset menu_auto_hide
  fi
  # a hidden menu (or a 0 s timeout) never shows the theme: show it for 3 s
  if grep -qE '^GRUB_TIMEOUT_STYLE=(hidden|countdown)' /etc/default/grub; then
    run $SUDO sed -i -E 's/^GRUB_TIMEOUT_STYLE=.*/GRUB_TIMEOUT_STYLE=menu/' /etc/default/grub
  fi
  if grep -qE '^GRUB_TIMEOUT=0*$' /etc/default/grub; then
    run $SUDO sed -i -E 's/^GRUB_TIMEOUT=.*/GRUB_TIMEOUT=3/' /etc/default/grub
  fi
  # the menu entries say "shdntw//sakura", not "Arch Linux" / "Advanced options for Arch Linux" (Arch's
  # 10_linux builds them from GRUB_DISTRIBUTOR; Fedora's entries come from its BLS files instead)
  if [[ $DISTRO == arch ]]; then
    run $SUDO sed -i -E '/^#?GRUB_DISTRIBUTOR=/d' /etc/default/grub
    (( DRY )) || echo 'GRUB_DISTRIBUTOR="shdntw//sakura"' | $SUDO tee -a /etc/default/grub >/dev/null
  fi
  run $SUDO $MKCONFIG -o $GRUBCFG
}

# ---------------------------------------------------------------- kernel command line
# Adds each parameter that isn't there yet, wherever this machine keeps the kernel line:
# GRUB, systemd-boot entries, or /etc/kernel/cmdline (unified kernel images).
KPARAMS=(quiet splash loglevel=3 rd.udev.log_level=3 udev.log_level=3 vt.global_cursor_default=0
         rd.systemd.show_status=auto systemd.show_status=auto)
kernel_params() {
  local p f add done_any=0
  # Fedora boots BLS entries and keeps the kernel line in them (GRUB_CMDLINE_LINUX_DEFAULT isn't used):
  # grubby writes it into every installed kernel, and new kernels inherit it
  if [[ $DISTRO == fedora ]] && command -v grubby >/dev/null; then
    run $SUDO grubby --update-kernel=ALL --args="$*"; return 0
  fi
  if [[ -f /etc/default/grub ]]; then
    add=""; for p in "$@"; do grep -qE "^GRUB_CMDLINE_LINUX_DEFAULT=\"(.* )?${p%%=*}(=|[\" ])" /etc/default/grub || add+=" $p"; done
    if [[ -n $add ]]; then
      backup /etc/default/grub
      run $SUDO sed -i -E "s|^(GRUB_CMDLINE_LINUX_DEFAULT=\"[^\"]*)\"|\1$add\"|" /etc/default/grub
      run $SUDO $MKCONFIG -o $GRUBCFG
    fi
    done_any=1
  fi
  for f in /boot/loader/entries/*.conf /efi/loader/entries/*.conf /boot/efi/loader/entries/*.conf; do
    [[ -f $f ]] || continue
    add=""; for p in "$@"; do grep -qE "^options.*(^| )${p%%=*}(=| |$)" "$f" || add+=" $p"; done
    [[ -n $add ]] || { done_any=1; continue; }
    backup "$f"; run $SUDO sed -i -E "s|^(options.*)$|\1$add|" "$f"; done_any=1
  done
  if [[ -f /etc/kernel/cmdline ]]; then
    add=""; for p in "$@"; do grep -qE "(^| )${p%%=*}(=| |$)" /etc/kernel/cmdline || add+=" $p"; done
    if [[ -n $add ]]; then backup /etc/kernel/cmdline; (( DRY )) || $SUDO sed -i -E "1s|$|$add|" /etc/kernel/cmdline; fi
    done_any=1
  fi
  (( done_any )) || echo "  ▲ couldn't find the kernel line (GRUB / systemd-boot / UKI): add '$*' to it yourself"
}

# ---------------------------------------------------------------- Plymouth
boot_gpu_is_nvidia() {   # the card the firmware boots on (boot_vga) is NVIDIA's
  local d; for d in /sys/bus/pci/devices/*; do
    [[ $(cat "$d/boot_vga" 2>/dev/null) == 1 && $(cat "$d/vendor" 2>/dev/null) == 0x10de ]] && return 0
  done
  return 1
}
plymouth() {
  ask "Install the Plymouth splash (adds the plymouth hook to mkinitcpio and 'quiet splash' to the kernel line)?" || return 0
  pkgi plymouth
  local dest=/usr/share/plymouth/themes/shadow-niri
  mkdir -p "$TMP/ply"
  cp "$HERE/plymouth/shadow-niri.plymouth" "$TMP/ply/"
  # pictures at the screen's size, and the script told that size (S): sharp on a HiDPI panel
  sed "s/@SCALE@/$F/" "$HERE/plymouth/shadow-niri.script" > "$TMP/ply/shadow-niri.script"
  paint < "$HERE/plymouth/pieces.sh" > "$TMP/ply-pieces.sh"; bash "$TMP/ply-pieces.sh" "$TMP/ply" "$F"
  run $SUDO mkdir -p "$dest"
  run $SUDO cp -r "$TMP/ply/." "$dest/"
  # plymouth would double the pictures again on a HiDPI screen (blurry): they are already drawn for it
  if (( ! DRY )); then
    local pc=/etc/plymouth/plymouthd.conf
    backup "$pc"; $SUDO mkdir -p /etc/plymouth; [[ -f $pc ]] || printf '[Daemon]\n' | $SUDO tee "$pc" >/dev/null
    grep -q '^\[Daemon\]' "$pc" || printf '[Daemon]\n' | $SUDO tee -a "$pc" >/dev/null
    # DeviceScale=1: not doubled again. ShowDelay=0: the splash takes over from GRUB's picture at once,
    # with no black gap. DeviceTimeout=8: wait for the real graphics driver (an NVIDIA card's comes up a few
    # seconds in) instead of starting on the firmware screen and blanking when the driver takes it over
    local kv
    for kv in DeviceScale=1 ShowDelay=0 DeviceTimeout=8; do
      if grep -q "^${kv%%=*}=" "$pc"; then $SUDO sed -i "s/^${kv%%=*}=.*/$kv/" "$pc"
      else $SUDO sed -i "/^\[Daemon\]/a $kv" "$pc"; fi
    done
  fi

  # Fedora: dracut already has plymouth and early KMS in the initramfs; only Arch's mkinitcpio needs edits
  if [[ -f /etc/mkinitcpio.conf ]]; then
  backup /etc/mkinitcpio.conf
  # The splash only shows once the GPU driver is up. Without early KMS the screen stays black (or
  # shows text) until it is too late, so plymouth gives up: load the driver inside the initramfs.
  if ! grep -qE '^HOOKS=.*\bkms\b' /etc/mkinitcpio.conf; then
    run $SUDO sed -i -E '/^HOOKS=/ s/\bmodconf\b/modconf kms/' /etc/mkinitcpio.conf
  fi
  if lspci 2>/dev/null | grep -qiE 'VGA.*NVIDIA|3D.*NVIDIA' && bash "$PKG" has nvidia-utils; then
    # the proprietary driver isn't covered by the kms hook: put its modules in the initramfs
    if ! grep -qE '^MODULES=.*nvidia_drm' /etc/mkinitcpio.conf; then
      run $SUDO sed -i -E '/^MODULES=/ s/\)$/ nvidia nvidia_modeset nvidia_uvm nvidia_drm)/; /^MODULES=/ s/\( /(/' /etc/mkinitcpio.conf
    fi
    KPARAMS+=(nvidia_drm.modeset=1 nvidia_drm.fbdev=1)
  fi
  if ! grep -qE '^HOOKS=.*\bplymouth\b' /etc/mkinitcpio.conf; then
    # plymouth goes after udev/systemd and before encrypt/sd-encrypt so the LUKS prompt is drawn by the splash
    if grep -qE '^HOOKS=.*\bsystemd\b' /etc/mkinitcpio.conf; then
      run $SUDO sed -i -E '/^HOOKS=/ s/\bsystemd\b/systemd plymouth/' /etc/mkinitcpio.conf
    else
      run $SUDO sed -i -E '/^HOOKS=/ s/\budev\b/udev plymouth/' /etc/mkinitcpio.conf
    fi
  fi
  elif lspci 2>/dev/null | grep -qiE 'VGA.*NVIDIA|3D.*NVIDIA' && lsmod 2>/dev/null | grep -q '^nvidia'; then
    KPARAMS+=(nvidia_drm.modeset=1 nvidia_drm.fbdev=1)
  fi
  # kernel line: splash on, boot text off (otherwise kernel / udev messages draw over the splash);
  # logo.nologo: no Tux penguins in the corner before the splash starts
  KPARAMS+=(logo.nologo)
  # the splash on the firmware's screen (simpledrm) from the first second, instead of a black gap until the
  # GPU driver loads. Not when an NVIDIA card drives the screen: its driver takes the screen over later.
  if ! boot_gpu_is_nvidia; then KPARAMS+=(plymouth.use-simpledrm); fi
  kernel_params "${KPARAMS[@]}"
  # no Arch logo anywhere in the boot: plymouth's own themes get the shdntw//sakura mark instead, and a
  # pacman hook keeps it that way after plymouth updates
  run $SUDO install -Dm755 "$HERE/plymouth/hide-arch-logo.sh" /usr/local/lib/shdntw-sakura/hide-arch-logo.sh
  pkg_hook "$HERE/plymouth/85-shdntw-plymouth-logo.hook" 'plymouth*' /usr/local/lib/shdntw-sakura/hide-arch-logo.sh
  run $SUDO /usr/local/lib/shdntw-sakura/hide-arch-logo.sh
  # splash → login without a black flash or console text between them
  run $SUDO install -Dm755 "$HERE/plymouth/splash-quit" /usr/local/lib/shdntw-sakura/splash-quit
  run $SUDO install -Dm644 "$HERE/plymouth/plymouth-quit.conf" /etc/systemd/system/plymouth-quit.service.d/shadow-retain.conf
  (( DRY )) || $SUDO systemctl daemon-reload 2>/dev/null || true
  run $SUDO plymouth-set-default-theme -R shadow-niri    # -R rebuilds the initramfs (mkinitcpio / dracut)
}

# ---------------------------------------------------------------- greetd
greetd() {
  ask "Use greetd as the login screen (disables your current display manager)?" || return 0
  backup /etc/greetd/config.toml
  pkgi greetd
  # Fedora: greetd's SELinux policy (without it greetd can't start sessions with SELinux enforcing)
  [[ $DISTRO == fedora ]] && pkgi greetd-selinux
  # the greeter's account: "greeter" on Arch, "greetd" in Fedora's package
  local gu=greeter; id greeter >/dev/null 2>&1 || { id greetd >/dev/null 2>&1 && gu=greetd; }
  # no greeter account at all (some packagings leave it to the admin): greetd can't start any login
  if ! id "$gu" >/dev/null 2>&1; then
    run $SUDO useradd -r -M -d /var/lib/greetd -s /sbin/nologin "$gu" || true
  fi
  # the login draws on the GPU itself (cage): give its account the graphics and input groups, in case
  # logind doesn't hand it the seat (a PAM setup without pam_systemd for the greeter)
  local g; for g in video render input; do
    getent group "$g" >/dev/null && run $SUDO usermod -aG "$g" "$gu"
  done
  if (( ! TUI_LOGIN )); then
    # graphical login with the picture: ReGreet (GTK4) inside cage (a one-window Wayland kiosk)
    # accountsservice: ReGreet lists the users through it and panics without it ("Couldn't read available
    # users and sessions"). Arch's package pulls it in; Fedora Server doesn't have it, and a source build doesn't
    pkgi greetd-regreet cage papirus-icon-theme accountsservice || true
    # Fedora's repos may not carry ReGreet: build it from source instead of giving up the picture
    if ! command -v regreet >/dev/null && (( ! DRY )); then
      echo "  ReGreet isn't packaged here — building it from source"
      if [[ $EUID -eq 0 && -n ${SUDO_USER:-} ]]; then sudo -u "$SUDO_USER" bash "$HERE/greetd/build-regreet.sh" || true
      else bash "$HERE/greetd/build-regreet.sh" || true; fi
    fi
    if (( DRY )) || { command -v regreet >/dev/null && command -v cage >/dev/null; }; then
      mkdir -p "$TMP/login"
      paint < "$HERE/../art/login/login.svg" > "$TMP/login/login.svg"
      if rsvg-convert -w "$BG_W" -h "$BG_H" -o "$TMP/login/login.png" "$TMP/login/login.svg"; then
        run $SUDO install -Dm644 "$TMP/login/login.png" /usr/share/shdntw-sakura/login.png
      else
        echo "  ▲ couldn't render the login picture — ReGreet shows a plain background"
      fi
      backup /etc/greetd/regreet.toml; backup /etc/greetd/regreet.css
      run $SUDO install -Dm644 "$HERE/greetd/regreet.toml" /etc/greetd/regreet.toml
      paint < "$HERE/greetd/regreet.css" > "$TMP/login/regreet.css"
      run $SUDO install -Dm644 "$TMP/login/regreet.css" /etc/greetd/regreet.css
      run $SUDO install -Dm644 "$HERE/greetd/config-regreet.toml" /etc/greetd/config.toml
      [[ $gu == greeter ]] || run $SUDO sed -i "s/^user = \"greeter\"/user = \"$gu\"/" /etc/greetd/config.toml
      # ReGreet keeps the last user / session in /var/lib/regreet (the package's tmpfiles.d entry)
      (( DRY )) || $SUDO systemd-tmpfiles --create >/dev/null 2>&1 || true
      # …and writes its log (plus the greeter script's cage.log) to /var/log/regreet: make sure the
      # greeter user owns both, or ReGreet can't start
      run $SUDO install -d -o "$gu" -g "$gu" -m 755 /var/lib/regreet /var/log/regreet
      echo "  login: ReGreet with the shdntw//sakura picture (retries with software rendering, never a text login)"
    else
      echo "  ▲ ReGreet / cage couldn't be installed — the login screen is left as it was"
      return 1
    fi
  fi
  if (( TUI_LOGIN )); then
    pkgi greetd-tuigreet
    run $SUDO install -Dm644 "$HERE/greetd/config.toml" /etc/greetd/config.toml
    [[ $gu == greeter ]] || run $SUDO sed -i "s/^user = \"greeter\"/user = \"$gu\"/" /etc/greetd/config.toml
    echo "  login: tuigreet on the console (no picture: a text console can't show one)"
  fi
  run $SUDO install -Dm755 "$HERE/greetd/shdntw-greeter" /usr/local/bin/shdntw-greeter
  # the greeter sizes the login for the screen with the same rule as the desktop
  run $SUDO install -Dm755 "$HERE/screen.sh" /usr/local/lib/shdntw-sakura/screen.sh
  # (it used to live in /usr/local/lib, where SELinux may refuse to run it as a program)
  [[ -e /usr/local/lib/shdntw-sakura/shdntw-greeter ]] && run $SUDO rm -f /usr/local/lib/shdntw-sakura/shdntw-greeter
  # 桜 the Wayfire session, the only entry in the login list (niri stays installed, hidden, as its fallback)
  run $SUDO install -Dm755 "$HERE/../wayfire/shdntw-wayfire-session" /usr/local/bin/shdntw-wayfire-session
  run $SUDO install -Dm644 "$HERE/../wayfire/shdntw-wayfire.desktop" /usr/share/wayland-sessions/shdntw-wayfire.desktop
  run $SUDO sh "$HERE/only-wayfire.sh"
  # after the splash, and tty1 taken from getty / Fedora's kmscon (see greetd/greetd-splash.conf)
  run $SUDO install -d /etc/systemd/system/greetd.service.d
  run $SUDO install -Dm644 "$HERE/greetd/greetd-splash.conf" /etc/systemd/system/greetd.service.d/shadow-splash.conf
  (( DRY )) || $SUDO systemctl daemon-reload 2>/dev/null || true
  # switch off the current display manager. `systemctl show display-manager.service` names the unit
  # itself when there is none (a fresh Arch install), so read the alias link instead.
  local dm=""
  if [[ -L /etc/systemd/system/display-manager.service ]]; then
    dm=$(basename "$(readlink -f /etc/systemd/system/display-manager.service)")
  fi
  if [[ -n $dm && $dm != greetd.service ]]; then
    run $SUDO systemctl disable "$dm" || echo "  ▲ couldn't disable $dm — greetd takes the display-manager slot anyway"
  fi
  # --force: take over the display-manager.service alias even if another one still holds it
  run $SUDO systemctl enable --force greetd.service
  # Fedora Server (and minimal installs) boot to multi-user.target: no display manager ever starts there,
  # so the machine stops at a text login. The login screen needs graphical.target as the default.
  if [[ $(systemctl get-default 2>/dev/null) != graphical.target ]]; then
    run $SUDO systemctl set-default graphical.target
  fi
  # SELinux (Fedora): files copied into place keep the wrong label and greetd may not run them
  if command -v restorecon >/dev/null && [[ $(getenforce 2>/dev/null) != Disabled ]]; then
    run $SUDO restorecon -RF /etc/greetd /usr/local/lib/shdntw-sakura /usr/local/bin /usr/share/wayland-sessions /usr/local/share/wayland-sessions /usr/local/share/shdntw-sessions 2>/dev/null || true
    [[ -d /var/lib/regreet ]] && run $SUDO restorecon -RF /var/lib/regreet /var/log/regreet
  fi
  if (( ! DRY )); then
    if systemctl is-enabled --quiet greetd.service 2>/dev/null; then
      echo "  ✓ greetd is enabled and the system boots to graphical.target — the login screen shows from the next boot"
    else
      echo "  ▲ greetd isn't enabled — run: sudo systemctl enable --force greetd.service"; return 1
    fi
  fi
}

# ---------------------------------------------------------------- silent boot and shutdown
# Everything Arch prints between the boot menu and the login, and between "power off" and black:
quiet() {
  ask "Silent boot and shutdown (no kernel / fsck / 'Loading Linux' text, 15 s stop timeout instead of 90 s)?" || return 0
  local Q="$HERE/quiet"
  # kernel + systemd + udev: errors only (also for systemd-boot / UKI), the splash stays clean
  local kp=(quiet loglevel=3 rd.udev.log_level=3 udev.log_level=3 vt.global_cursor_default=0 logo.nologo
            rd.systemd.show_status=auto systemd.show_status=auto)
  kernel_params "${kp[@]}"
  # kernel messages printed later (USB, firmware, the shutdown itself): errors only
  run $SUDO install -Dm644 "$Q/20-shdntw-quiet-printk.conf" /etc/sysctl.d/20-shdntw-quiet-printk.conf
  # "fsck from util-linux … clean" → journal
  for u in systemd-fsck-root.service systemd-fsck@.service; do
    run $SUDO install -Dm644 "$Q/fsck.conf" "/etc/systemd/system/$u.d/shdntw-quiet.conf"
  done
  # shutdown: status only on trouble, and no 90 s "A stop job is running for …" waits
  run $SUDO install -Dm644 "$Q/system.conf" /etc/systemd/system.conf.d/shdntw-quiet.conf
  run $SUDO install -Dm644 "$Q/user.conf" /etc/systemd/user.conf.d/shdntw-quiet.conf
  # GRUB: no "Loading Linux … / Loading initial ramdisk …" over the theme, kept after grub updates
  if [[ -f /etc/grub.d/10_linux && $DISTRO == arch ]]; then   # Fedora's BLS menu prints no such lines
    backup /etc/grub.d/10_linux
    run $SUDO install -Dm755 "$Q/quiet-grub.sh" /usr/local/lib/shdntw-sakura/quiet-grub.sh
    pkg_hook "$Q/95-shdntw-quiet-grub.hook" 'grub*' /usr/local/lib/shdntw-sakura/quiet-grub.sh
    run $SUDO /usr/local/lib/shdntw-sakura/quiet-grub.sh
  fi
  # no "Arch Linux" anywhere on screen: the text console's banner (seen on Ctrl+Alt+F3 or a text login) and
  # systemd-boot's menu titles
  if [[ $DISTRO == arch ]]; then
    if [[ -f /etc/issue ]] && grep -q 'Arch Linux' /etc/issue; then
      backup /etc/issue
      run $SUDO sed -i 's/Arch Linux/shdntw\/\/sakura/g' /etc/issue
    fi
    local e
    for e in /boot/loader/entries/*.conf /efi/loader/entries/*.conf /boot/efi/loader/entries/*.conf; do
      [[ -f $e ]] && grep -q '^title[[:space:]].*Arch Linux' "$e" || continue
      backup "$e"
      run $SUDO sed -i -E '/^title/ s/Arch Linux/shdntw\/\/sakura/' "$e"
    done
  fi
  # the shutdown / reboot splash: plymouth ships these units; make sure they are wanted
  if command -v plymouth >/dev/null; then
    for t in halt poweroff reboot kexec; do
      if [[ -f /usr/lib/systemd/system/plymouth-$t.service && ! -e /usr/lib/systemd/system/$t.target.wants/plymouth-$t.service
            && ! -e /etc/systemd/system/$t.target.wants/plymouth-$t.service ]]; then
        run $SUDO install -d "/etc/systemd/system/$t.target.wants"
        run $SUDO ln -sfn "/usr/lib/systemd/system/plymouth-$t.service" "/etc/systemd/system/$t.target.wants/plymouth-$t.service"
      fi
    done
  fi
  echo "  quiet from the boot menu to the login and back. One verbose boot: press E in GRUB, delete 'quiet splash', F10."
}

# each part on its own: a failing GRUB or splash step doesn't stop the login screen from being set up
FAILED=()
for w in "${WANT[@]}"; do
  set +e; ( set -e; "$w" ); rc=$?; set -e
  (( rc == 0 )) || { FAILED+=("$w"); echo "  ▲ $w stopped with an error (exit $rc) — the other parts go on"; }
done
if (( ${#FAILED[@]} )); then
  echo "■ done, except: ${FAILED[*]} — rerun just that: ./boot/install-boot.sh --yes${FAILED[*]/#/ --}"
  exit 1
fi
echo "■ DONE — reboot to see it. Undo: restore the *.shadow-bak-$STAMP files and rerun grub-mkconfig / mkinitcpio -P (Fedora: grub2-mkconfig / dracut -f)."
