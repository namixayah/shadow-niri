#!/usr/bin/env bash
# shdntw//sakura — build and install sakura, the compositor written from scratch on smithay (this
# folder). sakura-wm (the niri fork, ./compositor/build.sh) and plain niri stay installed: the login entry
# falls back to them if sakura can't start.
#
#   ./sakura/build.sh            build (5–15 min the first time, ~1 min after) and install
#   ./sakura/build.sh --check    is it installed, does it run, does it understand your config
#   ./sakura/build.sh --remove   uninstall sakura (sakura-wm and niri are untouched)
#
# Installs: /usr/local/bin/sakura, /usr/local/bin/sakura-session, /usr/lib/systemd/user/sakura.service,
#           /usr/share/wayland-sessions/sakura.desktop, /etc/pam.d/sakura,
#           /usr/share/xdg-desktop-portal/sakura-portals.conf
set -euo pipefail
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
CACHE=${XDG_CACHE_HOME:-$HOME/.cache}/shdntw-sakura/sakura-target
SUDO=sudo; [[ $EUID -eq 0 ]] && SUDO=""
say() { printf '■ %s\n' "$*"; }
FILES=(/usr/local/bin/sakura /usr/local/bin/sakura-session /usr/lib/systemd/user/sakura.service
  /usr/share/wayland-sessions/sakura.desktop /etc/pam.d/sakura /usr/share/xdg-desktop-portal/sakura-portals.conf)

case ${1:-} in
  --check)
    if [[ -x /usr/local/bin/sakura ]]; then
      say "$(/usr/local/bin/sakura --version)"
      /usr/local/bin/sakura --check-config | sed 's/^/  /'
      for f in "${FILES[@]}"; do [[ -e $f ]] || say "▲ missing: $f"; done
      exit 0
    fi
    say "sakura isn't installed — ./sakura/build.sh"; exit 1 ;;
  --remove)
    $SUDO rm -f "${FILES[@]}"
    say "sakura removed — sakura-wm and niri are still there"; exit 0 ;;
  -h|--help) sed -n '2,13p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
  "") ;;
  *) echo "unknown option: $1" >&2; exit 2 ;;
esac

if command -v pacman >/dev/null; then
  deps=(git pkgconf libinput libxkbcommon mesa seatd systemd-libs pam)
  command -v cargo >/dev/null || deps+=(rust)
  say "build tools and libraries"
  $SUDO pacman -S --needed --noconfirm "${deps[@]}"
elif command -v dnf >/dev/null; then
  # Fedora: the -devel packages (niri's own Fedora build list)
  deps=(gcc git clang systemd-devel mesa-libgbm-devel mesa-libEGL-devel libxkbcommon-devel wayland-devel libinput-devel libseat-devel pam-devel pkgconf-pkg-config)
  command -v cargo >/dev/null || deps+=(cargo rust)
  say "build tools and libraries"
  $SUDO dnf install -y "${deps[@]}"
fi
command -v cargo >/dev/null || { echo "▲ no cargo (Rust) — install rust or rustup"; exit 1; }

say "compiling sakura (first build 5–15 min; your desktop keeps working meanwhile)"
mkdir -p "$CACHE"
( cd "$HERE" && CARGO_TARGET_DIR="$CACHE" nice cargo build --release )
BIN=$CACHE/release/sakura
command -v strip >/dev/null && strip "$BIN"
"$BIN" --version >/dev/null || { echo "▲ the build doesn't run — nothing installed"; exit 1; }

say "installing"
$SUDO install -Dm755 "$BIN" /usr/local/bin/sakura
$SUDO install -Dm755 "$HERE/session/sakura-session" /usr/local/bin/sakura-session
$SUDO install -Dm644 "$HERE/session/sakura.service" /usr/lib/systemd/user/sakura.service
$SUDO install -Dm644 "$HERE/session/sakura.desktop" /usr/share/wayland-sessions/sakura.desktop
$SUDO install -Dm644 "$HERE/session/pam.d-sakura" /etc/pam.d/sakura
$SUDO install -Dm644 "$HERE/session/sakura-portals.conf" /usr/share/xdg-desktop-portal/sakura-portals.conf
# the fallback, and niri-shutdown.target the session uses, come with the niri package
command -v niri >/dev/null || { if command -v pacman >/dev/null; then $SUDO pacman -S --needed --noconfirm niri; else $SUDO dnf install -y niri; fi; }
systemctl --user daemon-reload 2>/dev/null || true
say "done: $(/usr/local/bin/sakura --version)"
say "log out and pick “shdntw//sakura — native” on the login screen (sakura-wm and niri are still there)"
