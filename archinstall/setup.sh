#!/usr/bin/env bash
# shdntw//sakura — archinstall hook. Runs as root inside the new system's chroot, at the end of
# archinstall (its "custom commands"), after your user account exists.
#
#   bash setup.sh [--user NAME] [--boot | --boot=grub,plymouth,greetd,quiet] [--repo URL] [--branch B]
#
#   --user   who gets the desktop (default: the first normal account, UID >= 1000)
#   --boot   also install the boot chain unattended: GRUB theme, Plymouth splash, greetd login, silent boot
#            (or name the parts: --boot=plymouth,greetd)
#   --repo   where to clone from (default: the GitHub repo; a local path or file:// works too)
#
# The repo is cloned into the user's home (~/shadow-niri) because the configs are symlinks into it.
set -euo pipefail
cd /   # runuser keeps the cwd; /root is unreadable for the user

REPO="https://github.com/namixayah/shadow-niri.git"
BRANCH="main"
USERNAME=""
BOOT=()

for a in "$@"; do
  case $a in
    --user=*)   USERNAME=${a#*=} ;;
    --repo=*)   REPO=${a#*=} ;;
    --branch=*) BRANCH=${a#*=} ;;
    --boot)     BOOT=(--grub --plymouth --greetd --quiet) ;;
    --boot=*)   IFS=, read -ra parts <<<"${a#*=}"; for p in "${parts[@]}"; do BOOT+=("--$p"); done ;;
    -h|--help)  sed -n '2,12p' "$0"; exit 0 ;;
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
bash "$DEST/install.sh" --system --yes

log "user part (configs for $USERNAME)"
runuser -l "$USERNAME" -c "bash '$DEST/install.sh' --user"

# zsh with the ▌SHADOW prompt as the login shell
chsh -s /usr/bin/zsh "$USERNAME" >/dev/null && echo "  login shell: zsh"

if (( ${#BOOT[@]} )); then
  log "boot chain: ${BOOT[*]}"
  bash "$DEST/boot/install-boot.sh" --yes "${BOOT[@]}"
fi

log "done — reboot into the new system${BOOT[*]:+ (greetd/Plymouth/GRUB themed)}"
[[ " ${BOOT[*]} " == *" --greetd "* ]] || echo "  log in on the console, then run: niri-session"
