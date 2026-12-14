#!/bin/sh
# shdntw//sakura — only Wayfire in the login list. Removes what older versions installed (sakura,
# sakura-wm, the niri hybrid and terminal-only sessions) and hides plain niri, which stays installed as
# the silent fallback: shdntw-wayfire-session starts it if Wayfire can't start. Every other entry is
# hidden too, so the login list is just shdntw//sakura. The hidden copy in
# /usr/local/share overrides the package's /usr/share entry (the XDG rule ReGreet follows), so niri
# updates don't bring it back. Run as root (install.sh / install-boot.sh do).
for f in sakura sakura-wm shdntw-hybrid shdntw-tui; do
  rm -f "/usr/share/wayland-sessions/$f.desktop" "/usr/local/share/wayland-sessions/$f.desktop"
done
rm -f /usr/local/bin/sakura /usr/local/bin/sakura-session /usr/local/bin/sakura-wm /usr/local/bin/sakura-wm-session \
      /usr/lib/systemd/user/sakura.service /usr/lib/systemd/user/sakura-wm.service \
      /etc/pam.d/sakura /usr/share/xdg-desktop-portal/sakura-portals.conf
# every other entry (niri, plain Wayfire without the shdntw setup, anything a package adds) is hidden
# by a same-named copy in /usr/local/share marked Hidden: the packages' files stay untouched
for kind in wayland-sessions xsessions; do
  install -d "/usr/local/share/$kind"
  for f in /usr/share/$kind/*.desktop; do
    [ -e "$f" ] || continue
    n=$(basename "$f")
    [ "$n" = shdntw-wayfire.desktop ] && continue
    printf '[Desktop Entry]\nName=%s\nComment=hidden by shdntw//sakura (only shdntw//sakura is listed)\nExec=true\nType=Application\nHidden=true\nNoDisplay=true\n' \
      "${n%.desktop}" > "/usr/local/share/$kind/$n"
  done
done
# the console login (tuigreet) reads only this folder: just Wayfire
install -d /usr/local/share/shdntw-sessions
rm -f /usr/local/share/shdntw-sessions/*.desktop
[ -f /usr/share/wayland-sessions/shdntw-wayfire.desktop ] && \
  ln -sfn /usr/share/wayland-sessions/shdntw-wayfire.desktop /usr/local/share/shdntw-sessions/shdntw-wayfire.desktop
exit 0
