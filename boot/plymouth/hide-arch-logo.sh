#!/bin/sh
# shdntw//sakura — Arch's plymouth package puts the Arch logo into plymouth's own themes (the "bgrt"
# default and "spinner"): it shows whenever one of those runs instead of the shdntw//sakura splash (an
# initramfs built before the theme was set, a fallback image, a theme error). This swaps every copy for
# the shdntw//sakura mark and keeps shadow-niri the default theme. Run again by a pacman hook after each
# plymouth update (before mkinitcpio rebuilds the initramfs). Undo: reinstall plymouth.
MARK=/usr/share/plymouth/themes/shadow-niri/logo.png
[ -f "$MARK" ] || exit 0
for f in /usr/share/plymouth/arch-logo.png /usr/share/plymouth/themes/*/watermark.png; do
  [ -f "$f" ] || continue
  cmp -s "$MARK" "$f" && continue
  cp -f "$MARK" "$f"
done
# the theme itself: shadow-niri, not bgrt / spinner (plymouth updates don't change it, a reinstall might)
if command -v plymouth-set-default-theme >/dev/null 2>&1; then
  [ "$(plymouth-set-default-theme 2>/dev/null)" = shadow-niri ] || plymouth-set-default-theme shadow-niri
fi
exit 0
