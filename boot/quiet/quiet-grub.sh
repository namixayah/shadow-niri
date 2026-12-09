#!/bin/sh
# shdntw//sakura — keeps GRUB from printing "Loading Linux …" / "Loading initial ramdisk …" over the
# theme. Comments those echo lines out of /etc/grub.d/10_linux (the grub package puts them back on every
# update: a pacman hook runs this again) and regenerates grub.cfg. Undo: reinstall grub.
f=/etc/grub.d/10_linux
[ -f "$f" ] || exit 0
if grep -qE "^[[:space:]]*echo[[:space:]]+'\\\$\(echo \"\\\$message\" \| grub_quote\)'" "$f"; then
  sed -i -E "s/^([[:space:]]*)echo([[:space:]]+'\\\$\(echo \"\\\$message\" \| grub_quote\)')/\1# shdntw-quiet echo\2/" "$f"
  [ -f /boot/grub/grub.cfg ] && grub-mkconfig -o /boot/grub/grub.cfg >/dev/null 2>&1
fi
exit 0
