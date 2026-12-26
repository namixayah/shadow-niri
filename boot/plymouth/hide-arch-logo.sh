#!/bin/sh
# shdntw//sakura — Arch's plymouth package puts the Arch logo into plymouth's own themes (the "bgrt"
# default and "spinner"): it shows whenever one of those runs instead of the shdntw//sakura splash (an
# initramfs built before the theme was set, a fallback image, a theme error). This swaps every copy for
# the shdntw//sakura mark and keeps shadow-niri the default theme. Run again by a pacman hook after each
# plymouth update (before mkinitcpio rebuilds the initramfs). Undo: reinstall plymouth.
MARK=/usr/share/plymouth/themes/shadow-niri/logo.png
[ -f "$MARK" ] || exit 0
# every picture a stock theme can fall back to: the watermark, bgrt's "no firmware logo" image, and any
# Arch logo the package ships under another name
for f in /usr/share/plymouth/arch-logo.png /usr/share/plymouth/*logo*.png \
         /usr/share/plymouth/themes/*/watermark.png /usr/share/plymouth/themes/*/bgrt-fallback.png \
         /usr/share/plymouth/themes/*/*arch*.png; do
  [ -f "$f" ] || continue
  case $f in */themes/shadow-niri/*) continue ;; esac
  cmp -s "$MARK" "$f" && continue
  cp -f "$MARK" "$f"
done
# the theme itself: shadow-niri, not bgrt / spinner (plymouth updates don't change it, a reinstall might).
# Written into plymouthd.conf directly too: the package's plymouthd.defaults says bgrt, and that is what
# runs when the setting is missing
if command -v plymouth-set-default-theme >/dev/null 2>&1; then
  [ "$(plymouth-set-default-theme 2>/dev/null)" = shadow-niri ] || plymouth-set-default-theme shadow-niri
fi
conf=/etc/plymouth/plymouthd.conf
mkdir -p /etc/plymouth
[ -f "$conf" ] || printf '[Daemon]\n' >"$conf"
grep -q '^\[Daemon\]' "$conf" || printf '[Daemon]\n' >>"$conf"
if grep -q '^Theme=' "$conf"; then sed -i 's/^Theme=.*/Theme=shadow-niri/' "$conf"
else sed -i '/^\[Daemon\]/a Theme=shadow-niri' "$conf"; fi
exit 0
