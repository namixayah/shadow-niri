#!/usr/bin/env bash
# shdntw//sakura — archinstall hook. Runs as root inside the new system's chroot, at the end of
# archinstall (its "custom commands"), after your user account exists.
#
#   bash setup.sh [--user NAME] [--no-boot | --boot=grub,plymouth,greetd,quiet] [--tui-login] [--repo URL] [--branch B]
#
#   All in one, like ./install.sh: the desktop AND the boot chain (GRUB theme, Plymouth splash, the login
#   screen with its picture, silent boot / shutdown), unattended.
#   --user       who gets the desktop (default: the first normal account, UID >= 1000)
#   --no-boot    leave the boot chain out · --boot=plymouth,greetd only those parts
#   --no-compositor  skip building sakura-wm (the compositor; niri + hybrid still installed)
#   --tui-login  the console login (tuigreet) instead of the one with the picture
#   --repo   where to clone from (default: the GitHub repo; a local path or file:// works too)
#
# The repo is cloned into the user's home (~/shadow-niri) because the configs are symlinks into it.
set -euo pipefail
cd /   # runuser keeps the cwd; /root is unreadable for the user

REPO="https://github.com/namixayah/shadow-niri.git"
BRANCH="main"
USERNAME=""
BOOT=(--greetd --grub --plymouth --quiet); TUI_LOGIN=(); COMPOSITOR=1

for a in "$@"; do
  case $a in
    --user=*)   USERNAME=${a#*=} ;;
    --repo=*)   REPO=${a#*=} ;;
    --branch=*) BRANCH=${a#*=} ;;
    --boot)     BOOT=(--greetd --grub --plymouth --quiet) ;;
    --boot=*)   BOOT=(); IFS=, read -ra parts <<<"${a#*=}"; for p in "${parts[@]}"; do BOOT+=("--$p"); done ;;
    --no-boot)  BOOT=() ;;
    --tui-login) TUI_LOGIN=(--tui-login) ;;
    --no-compositor) COMPOSITOR=0 ;;
    -h|--help)  sed -n '2,14p' "$0"; exit 0 ;;
  esac
done
# also accept "--user NAME" / "--repo URL" with a space
while (( $# )); do
  case $1 in
    --user|--repo|--branch) (( $# >= 2 )) || { echo "$1 needs a value" >&2; exit 2; } ;;
  esac
  case $1 in --user) USERNAME=$2; shift ;; --repo) REPO=$2; shift ;; --branch) BRANCH=$2; shift ;; esac
  shift
done

log() { printf '\n■ shdntw//sakura // %s\n' "$*"; }
[[ $EUID -eq 0 ]] || { echo "run as root (archinstall does this for custom commands)" >&2; exit 1; }

if [[ -z $USERNAME ]]; then
  USERNAME=$(awk -F: '$3 >= 1000 && $3 < 60000 && $7 !~ /nologin|false/ {print $1; exit}' /etc/passwd)
fi
[[ -n $USERNAME ]] && id "$USERNAME" >/dev/null 2>&1 || { echo "no normal user found — create one in archinstall or pass --user NAME" >&2; exit 1; }
HOME_DIR=$(getent passwd "$USERNAME" | cut -d: -f6)
DEST="$HOME_DIR/shadow-niri"

log "target user: $USERNAME ($DEST)"
pacman -S --needed --noconfirm git sudo

log "fetching $REPO ($BRANCH)"
if [[ -d $DEST/.git ]]; then
  runuser -u "$USERNAME" -- git -C "$DEST" fetch --depth 1 origin "$BRANCH"
  runuser -u "$USERNAME" -- git -C "$DEST" merge --ff-only FETCH_HEAD
else
  runuser -u "$USERNAME" -- git clone --depth 1 --branch "$BRANCH" "$REPO" "$DEST"
fi

log "system part (packages, tools, services)"
bash "$DEST/install.sh" --system --yes --no-boot     # the boot chain comes below, once

log "user part (configs for $USERNAME)"
runuser -l "$USERNAME" -c "bash '$DEST/install.sh' --user --yes"

# zsh with the ▌SHADOW prompt as the login shell
chsh -s /usr/bin/zsh "$USERNAME" >/dev/null && echo "  login shell: zsh"

if (( ${#BOOT[@]} )); then
  log "boot chain: ${BOOT[*]}"
  bash "$DEST/boot/install-boot.sh" --yes "${BOOT[@]}" "${TUI_LOGIN[@]}"
fi

if (( COMPOSITOR )); then
  log "sakura-wm compositor (niri fork, compiled here: ~15 min)"
  bash "$DEST/compositor/build.sh" || echo "  ▲ sakura-wm didn't build — the niri and hybrid login entries still work; later: ./compositor/build.sh"
fi

log "done — reboot into the new system${BOOT[*]:+ (boot menu, splash and login themed)}"
[[ " ${BOOT[*]} " == *" --greetd "* ]] || echo "  log in on the console, then run: niri-session"
