#!/bin/sh
# shdntw//sakura — puts the password-free ArtCraft installer in place (run as root): the root helper, its polkit
# action and the rule that lets wheel / sudo users run it without a password. install.sh and
# `shadow-artcraft setup` both use this. The rule goes to /usr/share/polkit-1/rules.d (readable, so
# shadow-artcraft can see it is there); the copy older versions put in /etc is removed.
set -e
HERE=$(dirname "$(readlink -f "$0")")
install -Dm755 -o root -g root "$HERE/artcraft-root" /usr/lib/shadow-niri/artcraft-root
install -Dm644 "$HERE/org.shdntw.sakura.artcraft.policy" /usr/share/polkit-1/actions/org.shdntw.sakura.artcraft.policy
install -Dm644 "$HERE/49-shdntw-artcraft.rules" /usr/share/polkit-1/rules.d/49-shdntw-artcraft.rules
rm -f /etc/polkit-1/rules.d/49-shdntw-artcraft.rules
# polkitd reads new rules on its own; a restart makes sure (it is socket / D-Bus activated: no session lost)
systemctl try-restart polkit.service >/dev/null 2>&1 || true
echo "  password-free ArtCraft installs ready (for the wheel / sudo group)"
