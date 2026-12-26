#!/usr/bin/env bash
# shdntw//sakura — one-line install for Arch Linux. Run as your normal user (it asks sudo when needed):
#
#   curl -fsSL https://raw.githubusercontent.com/namixayah/shadow-niri/main/get.sh | bash
#
# Options go after `bash -s --`:
# All in one: the desktop, the font, the boot menu theme, the splash, the login screen with its picture and
# the silent boot / shutdown. One question at the start (none with --yes).
#   curl -fsSL …/get.sh | bash -s -- --yes           no questions at all (pacman --noconfirm too)
#   --no-boot                leave the boot chain out  --boot=plymouth,greetd  only some boot parts
#   --tui-login              console login, no picture --artcraft  also the ArtCraft Launcher
#   --dir PATH               clone somewhere else (default ~/shadow-niri)
#   --branch NAME            another branch            --repo URL    another fork / mirror
#
# What it does: installs git, clones (or fast-forwards) the repo, then runs ./install.sh, which installs
# the packages, links the configs, renders the wallpapers and the niri config, and enables the services.
# Run as root from the archinstall chroot it hands over to archinstall/setup.sh instead.
#
# Everything is wrapped in main() and only called on the last line, so a download cut short runs nothing.
set -euo pipefail

main() {
  local repo="https://github.com/namixayah/shadow-niri.git" branch="main" dir="${HOME}/shadow-niri"
  local pass=() yes=0
  while (( $# )); do
    case $1 in
      --repo)     repo=$2; shift ;;
      --repo=*)   repo=${1#*=} ;;
      --branch)   branch=$2; shift ;;
      --branch=*) branch=${1#*=} ;;
      --dir)      dir=$2; shift ;;
      --dir=*)    dir=${1#*=} ;;
      --yes|-y)   yes=1; pass+=(--yes) ;;
      --boot|--boot=*|--no-boot|--tui-login|--artcraft) pass+=("$1") ;;
      -h|--help)  sed -n '2,18p' "${BASH_SOURCE[0]:-/dev/stdin}" 2>/dev/null || echo "see the header of get.sh"; return 0 ;;
      *) echo "unknown option: $1" >&2; return 2 ;;
    esac
    shift
  done

  say() { printf '\n\e[1;38;2;232;236;236m■ shdntw//sakura\e[0m \e[38;2;139;147;147m//\e[0m %s\n' "$*"; }
  die() { printf '\e[38;2;255;138;61m▲ %s\e[0m\n' "$*" >&2; exit 1; }

  # Arch or Fedora; a plain text console is enough (nothing here needs a desktop)
  local distro=""
  if [[ -f /etc/arch-release ]] && command -v pacman >/dev/null; then distro=arch
  elif command -v dnf >/dev/null && grep -qiE '^(ID|ID_LIKE)=.*fedora' /etc/os-release 2>/dev/null; then distro=fedora
  else die "this is for Arch Linux or Fedora (neither pacman on Arch nor dnf on Fedora found)"; fi

  # archinstall custom command / root shell in the new system: use the hook made for that
  if [[ $EUID -eq 0 && $distro == arch ]]; then
    say "running as root — handing over to archinstall/setup.sh (sets it up for the first normal user)"
    local tmp; tmp=$(mktemp)
    curl -fsSL "${repo%.git}/raw/${branch}/archinstall/setup.sh" -o "$tmp" 2>/dev/null \
      || curl -fsSL "https://raw.githubusercontent.com/namixayah/shadow-niri/${branch}/archinstall/setup.sh" -o "$tmp" \
      || die "could not download archinstall/setup.sh"
    local boot=()
    for a in "${pass[@]}"; do [[ $a == --boot* || $a == --no-boot || $a == --tui-login ]] && boot+=("$a"); done
    bash "$tmp" --repo="$repo" --branch="$branch" "${boot[@]}"
    return
  fi

  # piped into bash, stdin is this script: give pacman / sudo / the boot questions the terminal instead
  if [[ ! -t 0 ]]; then
    if (exec </dev/tty) 2>/dev/null; then
      exec </dev/tty
    elif (( ! yes )); then
      say "no terminal for questions — continuing as if --yes was given"
      pass+=(--yes)
    fi
  fi

  [[ $EUID -eq 0 ]] && die "run this as your normal user, not root (on Fedora: the user made during install, in group wheel)"
  command -v sudo >/dev/null || die "sudo is missing: as root, install sudo and add yourself to the wheel group"
  say "checking sudo (your password may be asked once)"
  sudo -v || die "sudo refused — is $USER in the wheel group with %wheel enabled in /etc/sudoers?"

  if ! command -v git >/dev/null; then
    say "installing git"
    if [[ $distro == arch ]]; then sudo pacman -S --needed --noconfirm git
    else sudo dnf install -y git; fi
  fi

  if [[ -d $dir/.git ]]; then
    say "updating $dir → $branch"
    git -C "$dir" remote set-url origin "$repo" 2>/dev/null || git -C "$dir" remote add origin "$repo"
    git -C "$dir" config core.fileMode false     # install.sh's chmod +x is not an edit
    git -C "$dir" fetch origin "$branch" || die "could not fetch $branch from $repo (offline? typo in --branch?)"
    # local edits are kept in a stash instead of blocking the update
    if [[ -n $(git -C "$dir" status --porcelain --untracked-files=no) ]]; then
      git -C "$dir" stash push -m "shadow-niri get.sh $(date +%F-%H%M)" >/dev/null \
        && say "your local edits were stashed (git -C $dir stash list)"
    fi
    # switch to the branch and match the remote exactly — works from main, an old branch or a shallow clone
    git -C "$dir" checkout -q -B "$branch" FETCH_HEAD || die "could not switch $dir to $branch"
    git -C "$dir" branch -q --set-upstream-to="origin/$branch" 2>/dev/null || true
  elif [[ -e $dir ]]; then
    die "$dir exists and isn't a git clone — move it away or pass --dir PATH"
  else
    say "cloning $repo ($branch) → $dir"
    git clone --depth 1 --branch "$branch" "$repo" "$dir"
    git -C "$dir" config core.fileMode false
  fi

  say "installing (packages, configs, wallpapers, services)"
  cd "$dir"
  bash ./install.sh "${pass[@]}"

  if [[ -z ${NIRI_SOCKET:-} ]]; then
    say "ready — log out and pick niri at the login screen, or from a TTY run: niri-session"
  else
    say "ready — the running session was reloaded (log out and back in to pick up everything)"
  fi
  echo "  始 apps Mod+Space · 設定 settings Mod+Comma · 壁紙 next wallpaper Mod+Shift+W · all keys Mod+F1"
}

# one line on purpose: bash has parsed `exit` before main() points stdin at the terminal
main "$@"; exit $?
