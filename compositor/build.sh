#!/usr/bin/env bash
# shdntw//sakura — build and install sakura-wm, the compositor: niri at a pinned release + the patches in
# compositor/patches (native 箱 shelf: minimize / restore windows, the shelf skipped by workspace
# switching, sakura-wm branding). Plain niri stays installed and is the fallback login entry.
#
#   ./compositor/build.sh            build (10–25 min the first time, ~1 min after) and install
#   ./compositor/build.sh --check    is it installed, does it start
#   ./compositor/build.sh --remove   uninstall sakura-wm (niri is untouched)
#
# Installs: /usr/local/bin/sakura-wm, /usr/local/bin/sakura-wm-session,
#           /usr/lib/systemd/user/sakura-wm.service, /usr/share/wayland-sessions/sakura-wm.desktop
set -euo pipefail
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# the release the patches were written against; the installed niri's own release is tried first, so
# sakura-wm and the niri fallback behave the same — when the patches apply to it
BASE_TAG=v26.04
NIRI_REPO=https://github.com/YaLTeR/niri
CACHE=${XDG_CACHE_HOME:-$HOME/.cache}/shdntw-sakura
SUDO=sudo; [[ $EUID -eq 0 ]] && SUDO=""
say() { printf '■ %s\n' "$*"; }

case ${1:-} in
  --check)
    if [[ -x /usr/local/bin/sakura-wm ]]; then
      say "sakura-wm: $(/usr/local/bin/sakura-wm --version 2>&1 | head -n1)"
      [[ -f /usr/share/wayland-sessions/sakura-wm.desktop ]] && say "login entry: shdntw//sakura" || say "▲ login entry missing"
      exit 0
    fi
    say "sakura-wm isn't installed — ./compositor/build.sh"; exit 1 ;;
  --remove)
    $SUDO rm -f /usr/local/bin/sakura-wm /usr/local/bin/sakura-wm-session /usr/lib/systemd/user/sakura-wm.service \
      /usr/share/wayland-sessions/sakura-wm.desktop
    say "sakura-wm removed — plain niri and the hybrid session are still there"; exit 0 ;;
  -h|--help) sed -n '2,12p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
  "") ;;
  *) echo "unknown option: $1" >&2; exit 2 ;;
esac

# ---- build tools + the libraries niri links against (the same list as Arch's niri package)
if command -v pacman >/dev/null; then
  deps=(git clang pkgconf libdisplay-info libinput libxkbcommon mesa pango pipewire seatd systemd-libs)
  command -v cargo >/dev/null || deps+=(rust)      # rustup users already have cargo
  say "build tools and libraries"
  $SUDO pacman -S --needed --noconfirm "${deps[@]}"
elif command -v dnf >/dev/null; then
  # Fedora: the -devel packages (niri's own Fedora build list)
  deps=(gcc git clang systemd-devel mesa-libgbm-devel libxkbcommon-devel wayland-devel libinput-devel dbus-devel libseat-devel pipewire-devel pango-devel cairo-gobject-devel libdisplay-info-devel)
  command -v cargo >/dev/null || deps+=(cargo rust)
  say "build tools and libraries"
  $SUDO dnf install -y "${deps[@]}"
fi
command -v cargo >/dev/null || { echo "▲ no cargo (Rust) — install rust or rustup"; exit 1; }

# ---- niri source at a release, the patches on top. The source and its build stay in ~/.cache, so a
# rebuild (after `git pull`) only recompiles what changed.
patches_apply() {
  local p
  for p in "$HERE"/patches/*.patch; do
    [[ -e $p ]] || continue
    git -C "$SRC" apply --check --whitespace=nowarn "$p" 2>/dev/null || return 1
  done
}
fetch() {   # $1 = tag → $SRC clean at that tag (kept build files in target/)
  SRC=$CACHE/niri-$1
  if [[ -d $SRC/.git ]]; then
    git -C "$SRC" reset -q --hard && git -C "$SRC" clean -fdq -e target
  else
    rm -rf "$SRC"; mkdir -p "$CACHE"
    git -c advice.detachedHead=false clone -q --depth 1 --branch "$1" "$NIRI_REPO" "$SRC" || return 1
  fi
}
tags=()
if [[ -n ${NIRI_TAG:-} ]]; then tags=("$NIRI_TAG")
else
  inst=$( { "$(dirname "$0")/../bin/shadow-pkg" version niri 2>/dev/null || true; } | sed -E 's/-[^-]*$//; s/^[0-9]+://')
  [[ $inst =~ ^[0-9]+\.[0-9]+(\.[0-9]+)?$ && v$inst != "$BASE_TAG" ]] && tags+=("v$inst")
  tags+=("$BASE_TAG")
fi
NIRI_TAG=""
for t in "${tags[@]}"; do
  say "niri $t source"
  if fetch "$t" && patches_apply; then NIRI_TAG=$t; break; fi
  say "▲ the patches don't apply to niri $t — trying the next release"
done
[[ -n $NIRI_TAG ]] || { echo "▲ no niri release to build on — plain niri and the hybrid session keep working"; exit 1; }
for p in "$HERE"/patches/*.patch; do
  [[ -e $p ]] || continue
  say "patch $(basename "$p")"
  git -C "$SRC" apply --whitespace=nowarn "$p"
done

say "compiling sakura-wm (first build 10–25 min; your desktop keeps working meanwhile)"
( cd "$SRC" && NIRI_BUILD_VERSION_STRING="sakura-wm (niri ${NIRI_TAG#v} + shdntw//sakura)" nice cargo build --release --locked )

say "installing"
# stripped: 130 MB with debug info → ~30 MB
cp "$SRC/target/release/niri" "$CACHE/sakura-wm"
command -v strip >/dev/null && strip "$CACHE/sakura-wm"
"$CACHE/sakura-wm" --version >/dev/null || { echo "▲ the build doesn't run — nothing installed"; exit 1; }
$SUDO install -Dm755 "$CACHE/sakura-wm" /usr/local/bin/sakura-wm
$SUDO install -Dm755 "$HERE/sakura-wm-session" /usr/local/bin/sakura-wm-session
$SUDO install -Dm644 "$HERE/sakura-wm.service" /usr/lib/systemd/user/sakura-wm.service
$SUDO install -Dm644 "$HERE/sakura-wm.desktop" /usr/share/wayland-sessions/sakura-wm.desktop
# niri-shutdown.target and the portal config come with the niri package (the fallback): make sure it's there
command -v niri >/dev/null || { if command -v pacman >/dev/null; then $SUDO pacman -S --needed --noconfirm niri; else $SUDO dnf install -y niri; fi; }
systemctl --user daemon-reload 2>/dev/null || true
say "done: $(/usr/local/bin/sakura-wm --version 2>&1 | head -n1)"
say "log out and pick “shdntw//sakura” on the login screen (plain “niri” is still there as the fallback)"
