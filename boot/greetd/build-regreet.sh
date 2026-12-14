#!/usr/bin/env bash
# shdntw//sakura — builds ReGreet (the graphical login with the picture) from its source, for systems
# whose repos don't carry it (Fedora). Installs /usr/local/bin/regreet. Text only, runs on a bare console.
#   boot/greetd/build-regreet.sh           (asks sudo for the install step)
set -euo pipefail
SUDO=sudo; [[ $EUID -eq 0 ]] && SUDO=""
say() { printf '■ regreet // %s\n' "$*"; }
if command -v dnf >/dev/null; then
  say "build tools (gtk4-devel, cargo)"
  $SUDO dnf install -y git gcc cargo rust gtk4-devel glib2-devel pango-devel cairo-devel gdk-pixbuf2-devel graphene-devel
elif command -v pacman >/dev/null; then
  $SUDO pacman -S --needed --noconfirm git rust gtk4
fi
command -v cargo >/dev/null || { echo "▲ no cargo — can't build ReGreet"; exit 1; }
# ReGreet needs GTK 4.16 or newer (Fedora 41+, current Arch)
if ! pkg-config --atleast-version=4.16 gtk4 2>/dev/null; then
  echo "▲ ReGreet needs GTK 4.16+, this system has $(pkg-config --modversion gtk4 2>/dev/null || echo none) — can't build it"; exit 1
fi
SRC=${XDG_CACHE_HOME:-$HOME/.cache}/shdntw-sakura/ReGreet
if [[ -d $SRC/.git ]]; then git -C "$SRC" pull -q --ff-only || true
else mkdir -p "${SRC%/*}"; git clone -q --depth 1 https://github.com/rharish101/ReGreet.git "$SRC"; fi
say "compiling (a few minutes the first time)"
# the state / log paths the shdntw config uses (the same as Arch's package)
# (its built-in defaults are the paths the shdntw config uses: /var/lib/regreet, /var/log/regreet)
( cd "$SRC" && cargo build --release --locked 2>&1 | tail -n 3 ) || ( cd "$SRC" && cargo build --release 2>&1 | tail -n 3 )
[[ -x $SRC/target/release/regreet ]] || { echo "▲ ReGreet didn't build"; exit 1; }
$SUDO install -Dm755 "$SRC/target/release/regreet" /usr/local/bin/regreet
say "installed /usr/local/bin/regreet"
