# shdntw//sakura

A monochrome, terminal-first Arch Linux and Fedora environment on the **Wayfire** Wayland compositor (floating windows, snapping, cube, expo, scale), with **niri** as the fallback, styled as a blueprint HUD, with the pieces of **Shadow TUI Restricted** that run on niri: bilingual labels (端末 TERMINAL), kanji workspaces (壱 … 玖), no taskbar and no dock: one top HUD with every readout shown once, the Vitruvian circle-in-square, UC-Secure / eduroam Wi-Fi setup with self-repair, the fix center, and a themed boot chain.

## One-line install

On Arch or Fedora — a fresh install with a normal user in `wheel` and a network connection is enough, and a
plain **text console** will do: no desktop, display or graphical login is needed at any point. As that user:

```sh
curl -fsSL https://raw.githubusercontent.com/namixayah/shadow-niri/main/get.sh | bash
```

**All in one:** that is the whole thing. It shows what it will do, asks **once** (Y = everything, s = everything
but the boot part, n = stop) and your sudo password once, then installs the desktop, the shdntw sakura font,
the services, the boot menu theme, the boot splash, the login screen with its picture and the silent boot /
shutdown. Reboot and it's all there.

### Already installed? Update to the app drawer + settings version

If **Mod+Comma opens the niri config in nano**, or `shadow-settings` / `shadow-apps` say *command not found*, you're on the older version. One command switches `~/shadow-niri` to the new one and installs everything (it asks for your sudo password once; local edits are stashed, not lost):

```sh
curl -fsSL https://raw.githubusercontent.com/namixayah/shadow-niri/main/get.sh | bash
```

It's the same one-liner as a fresh install: run on an existing clone, it switches it to the latest `main`. It worked when the key list at the end shows **Mod+Comma 設定 settings**. Mod+Space (app drawer) and Mod+Comma (settings) work right away; log out and back in once so the top bar shows ✦ and 設.

That installs git, clones the repo to `~/shadow-niri` and runs `./install.sh` (all in one, above). Then reboot and pick *niri* on the login screen. Options go after `bash -s --`:

```sh
curl -fsSL https://raw.githubusercontent.com/namixayah/shadow-niri/main/get.sh | bash -s -- --yes        # not even the one question
curl -fsSL https://raw.githubusercontent.com/namixayah/shadow-niri/main/get.sh | bash -s -- --no-boot    # desktop only, boot files untouched
curl -fsSL https://raw.githubusercontent.com/namixayah/shadow-niri/main/get.sh | bash -s -- --artcraft   # + the ArtCraft Launcher
```

`--tui-login` uses the console login instead of the one with the picture, `--boot=plymouth,greetd` picks boot parts, `--dir PATH` / `--branch B` / `--repo URL` change where it comes from. Running it again updates the clone (fast-forward only) and re-applies everything; your settings are kept. Run as root (e.g. in the archinstall chroot) it hands over to `archinstall/setup.sh`.

## 桜 Wayfire — the shdntw//sakura desktop

The login entry **shdntw//sakura — Wayfire** starts Wayfire with `wayfire/wayfire.ini` (linked to
`~/.config/wayfire.ini`). Windows float at the size each app asks for, which avoids the resize quirks the
ArtCraft apps, Electron apps and games have under tiling, and Wayfire adds what niri can't do:

| Keys | |
|---|---|
| Mod+←/→/↑/↓, drag to an edge | snap to a half; Mod+↑ / Mod+F maximize |
| Mod+T | tile the workspace (simple-tile), again to float |
| Mod+O | expo: every workspace in a grid |
| Mod+Tab | scale: every window side by side, type to filter |
| Ctrl+Alt+drag, Mod+Ctrl+H/L | the desktop cube |
| Mod+1…9, Mod+Shift+1…9 | workspace, send the window there |

Everything else (the bar, ✦ drawer, 箱 shelf with Mod+Z, Mod+X flip, Mod+P palette, Mod+Ctrl+T TUI mode,
screenshots, settings) works as on niri: the shdntw tools speak `niri msg`, and in this session a `niri` on
PATH (`bin/shadow-wfmsg`) answers them from Wayfire's IPC. Minimized windows are the 箱 shelf.

**Fallback:** if Wayfire isn't installed or stops within 30 s of starting (no GPU access, a driver problem),
the session starts niri instead and notes it in `~/.local/state/shadow-niri/wayfire.log`. niri, sakura-wm and
sakura stay in the login list. `shadow-doctor` has a WAYFIRE section.

**Fedora:** the same installer and boot chain; package names are translated by `bin/shadow-pkg`. The kernel
line goes through grubby, the splash through dracut, and the login is ReGreet with the picture (built from
source if Fedora's repos don't have it). starship, yazi and the ArtCraft packages aren't packaged there and are skipped.
**Fedora Server** boots to a text console by default (`multi-user.target`) and has no graphics stack: the
installer switches the default to `graphical.target`, installs the base-graphical group and the Mesa drivers,
SELinux labels for greetd, and builds ReGreet from source (`boot/greetd/build-regreet.sh`, needs GTK 4.16,
Fedora 41+) when the repos don't carry it. Already installed and still at a text login? Run
`./boot/install-boot.sh --greetd --yes` (or `shadow-doctor --fix`) and reboot.

## Palette — prism

Charcoal, one ember accent, and the four glass panels of the prism mockup. Default wallpaper:
`shadow-prism` (SHADOW / NIRI / outline stack, four tilted glass panels with neon edges).

| Role   | Hex       | Used for |
|--------|-----------|----------|
| VOID   | `#141414` | backgrounds |
| LINE   | `#2C2C2C` | dividers, inactive borders |
| DIM    | `#8E8E8A` | labels, secondary text |
| FG     | `#ECECE8` | primary text |
| EMBER  | `#E8491D` | accent: focus ring, active workspace, ✦ / 設 blocks, buttons |
| PINK · GREEN · CYAN · AMBER | `#FF2E88` `#2EE86B` `#22E5F0` `#FFB31A` | prism edges on workspaces, cards, tabs; pink also = urgent, amber = 更新 updates |

Fonts: JetBrains Mono everywhere, Noto Sans CJK for the Japanese labels. Updating from an older version
switches the old cyan accent and a bundled wallpaper to the prism ones; colours or images you picked stay.

## 芸 ArtCraft — the Crafting Apps

設定 SETTINGS → **芸 ARTCRAFT** installs the apps from [getartcraft.com/apps](https://getartcraft.com/apps)
(PhotoCraft, VectorCraft, FilmCraft, LightCraft, PdfCraft, EffectCraft, AniCraft, DesignCraft, FigCraft,
TextureCraft, MaterialCraft, SoundCraft, WordCraft, DeckCraft, CADCraft, GridCraft, Craft Anything), the
ArtCraft Launcher and ArtCraft Studio, one by one or with INSTALL ALL. Each comes from its newest GitHub
release as an Arch package and goes straight to `pacman -U` (no `SHA256SUMS.txt` check: those files were often
missing or stale and blocked updates). If you're in
the `wheel` or `sudo` group and sitting at the machine, there's no password: a small root helper
(`/usr/lib/shadow-niri/artcraft-root`) is allowed to run without one, and it only installs or removes the
`ai.storyteller.*` Crafting App packages it downloaded itself (it checks the package's name). Anyone else gets the admin password box.
They open from 始 START → 芸 ART, each in its own memory-capped scope (NATIVE Wayland or X11 per app).

```sh
shadow-artcraft catalog                         # what's there, ✓ = installed
shadow-artcraft install photocraft vectorcraft  # or: install all
shadow-artcraft update                          # newer releases of what you have
shadow-artcraft set PhotoCraft mem 12G          # memory cap · set NAME mode x11
```

On niri and sakura the Craft apps stay on native Wayland (`CRAFT_WAYLAND=1` and the apps' own `*_WAYLAND`
switches in the session), also when the ArtCraft Launcher starts them: left alone, six of them (WordCraft, FilmCraft…) open through
XWayland whenever it's there, which is blurry on scaled screens with an odd cursor and focus. The cost is
dragging files from a file manager into them (winit has no file drop on Wayland yet); `set NAME mode x11`
brings that back for one app. Each app's output goes to `~/.local/state/shadow-niri/artcraft/NAME.log`.
The full explanation is in [docs/artcraft-quirks.txt](docs/artcraft-quirks.txt); the permanent fix for every
ArtCraft app, on any Wayland desktop, is in [docs/artcraft-apps.txt](docs/artcraft-apps.txt).

## 認証 施錠 ファイル — password box, lock screen, file manager

- **認証 password box** (`shadow-polkit`): the box that asks for your password when an app needs admin rights
  (installs, Settings, the fix center, mounting disks). It's drawn like sakura's built-in one, over a dimmed
  screen, and checks the password through polkit's own helper. Tab picks another admin when there are several,
  Esc cancels. If it can't start, polkit-gnome takes over so prompts never stop working. Only one agent runs
  per session: a leftover polkit-gnome gives way to it, and if polkit refuses the login session's id it registers
  for its own process instead. `shadow-polkit --status` says which agent serves the session.
- **施錠 lock screen** (`shadow-lock`): Mod+Alt+L, Mod+Escape and the idle timer lock with the same screen as
  sakura's (clock in the shdntw face, faint 桜, prism ticks) on every monitor, using the Wayland session-lock
  protocol, so nothing shows through if it crashes. The password is checked with PAM (`/etc/pam.d/shadow-lock`).
  hyprlock stays as the fallback.
- **ファイル FILES** (`shadow-files`): the default file manager. Grid or list view with thumbnails, drives
  and phones (mount and eject), trash with restore, bookmarks, copy/cut/paste and drag-and-drop with other apps,
  rename, properties, "Open with" and "Always open with". **Open in terminal**: the 端 button, Ctrl+T, or
  right-click (on the background, a file or a folder). It opens the folder in `$TERMINAL`, kitty, foot,
  alacritty, wezterm, ghostty or konsole. "Show in folder" from Firefox, Discord and downloads opens it too.
  In TUI mode (Mod+Ctrl+T) folders open in yazi inside kitty instead; `shadow-files --gui` always opens the window.
- **選 open / save dialogs** (`shadow-filechooser`): every app's file picker (Firefox and Discord uploads,
  "save as", Electron and Flatpak apps, anything that uses the desktop portal) is ファイル FILES with a pick bar:
  name box, file-type filter, CANCEL and OPEN / SAVE, Enter to accept, Esc to cancel, and a question before
  overwriting. In TUI mode the same dialogs open yazi in a floating kitty (Enter picks; for save and folders,
  go into the folder, press q, then type the name). Nautilus isn't needed or installed; GNOME's chooser
  silently never opened without it. Log: `~/.local/state/shadow-niri/filechooser.log`.
- **撮影 screenshots** (`shadow-shot`): Mod+Shift+S opens the panel (範 area, 画 screen, 窓 window, with a 3,
  5 or 10 s timer). Print drags an area on a frozen screen, Ctrl+Print takes the screen, Alt+Print the window.
  Shots go to `~/Pictures/Screenshots` and the clipboard, with a notification. Works on niri, sakura-wm and sakura.

```sh
shadow-files ~/Downloads     # open a folder
shadow-files --check         # trash / drives / which app opens folders
shadow-filechooser --test save   # try the save dialog;  --check: which picker apps get
shadow-shot area             # or: screen · window · --delay 5 · --path FILE
shadow-lock --preview        # see the lock screen in a window, without locking
shadow-polkit --preview      # see the password box
```

## 端 Terminal UI — shadow-tui

Everything the desktop's hub does, as a keyboard-only text UI: 始 apps (type to search), 芸 ArtCraft
(install / update / launch), 壁紙 wallpaper, 網 network, 修理 fix center (each problem one ↵ away), 更新
update, 設定 system (UI mode, reload, lock, reboot, power off). It is plain Python curses, so it needs no
extra packages and works in kitty, over SSH and on a bare Linux console (there it falls back to ASCII).

- **Open it**: `Mod+Shift+T`, 始 START → 端 TERMINAL UI, or `shadow-tui` in any terminal.
- **Make it the default**: `Mod+Ctrl+T`, 設定 SETTINGS → SYSTEM → **TERMINAL UI**, or `shadow-tui ui tui`.
  Then `Mod+Space`, `Mod+Comma`, `Mod+Shift+H` and the ✦ / 設 buttons in the top bar open the TUI in a
  floating kitty window instead of the GTK windows. `Mod+Ctrl+T` again switches back.
- **Without niri at all**: on the login screen press **F3** and pick *shdntw//sakura — terminal*. You land in
  the TUI on the console; SYSTEM → **START DESKTOP** starts niri from there, QUIT logs out. Handy when the
  desktop won't start or the GPU driver is broken. (Installed with the login screen by `./install.sh`.)

```sh
shadow-tui --page fix        # apps · artcraft · wallpaper · network · fix · update · system
shadow-tui ui                # which UI the hotkeys open: gui or tui (ui gui|tui|toggle to change)
shadow-open settings         # what the hotkeys run: the GTK window or the TUI, per that setting
```

Keys: ←/→ or Tab change page, ↑/↓ or j/k move, ↵ runs, r refreshes, Esc goes back, q quits, ? help.

## 桜 sakura-wm — the shdntw//sakura compositor

**shdntw//sakura** on the login screen is **sakura-wm**, a Wayland compositor built from niri's source
(`compositor/`): niri at a pinned release plus patches, compiled on your machine by `install.sh`
(~15 min the first time; skip with `--no-compositor`, build later with `./compositor/build.sh`).
Because it *is* niri underneath, your config, keys, window rules, portals, screen sharing, password
prompts, notifications and the keyring work exactly as in niri, and every niri fix applies.

What the patches add natively: **minimize** — `sakura-wm msg action minimize-window [--id N]` puts a
window on the 箱 shelf (a workspace at the end of the monitor that Mod+Up/Down skip) and
`restore-window [--id N]` brings the newest (or that one) back, focused, into the workspace you're on.
Mod+Z / Mod+Shift+Z use these under sakura-wm. Flip, the palette, TUI mode and the text bar come from
the hybrid layer below, which starts by itself in a sakura-wm session.

**Fallback:** if sakura-wm isn't built or stops within 10 s of starting, the session starts plain niri
instead; *niri* and *shdntw//sakura hybrid* also stay in the login list. The config stays valid for
plain niri (the new actions are only called through `shadow-hybrid`). `./compositor/build.sh --check`
shows what's installed, `--remove` takes it out again.

## 桜 sakura — the compositor written from scratch

**shdntw//sakura — native** on the login screen is **sakura** (`sakura/`), a Wayland compositor written
from scratch on [smithay](https://github.com/Smithay/smithay), the toolkit niri itself is built on. It
doesn't contain niri's code; it reads the same `~/.config/niri/config.kdl` and speaks niri's socket
protocol, so your keys, waybar, `niri msg` and every `shadow-*` tool keep working.

- **Scrolling columns** like niri: focus/move columns and windows, consume/expel, preset widths,
  maximize, center, floating windows (dialogs float by themselves), full screen.
- **Title bars drawn by sakura** on every window: 端 TUI in cyan for terminals, 窓 GUI in amber for the
  rest, the prism strip and ember edge on the focused one. Drag a floating window by its bar or with Mod held.
- **箱 shelf**: Mod+Z puts a window on the shelf, Mod+Shift+Z brings it back; the hybrid layer's cubes use it.
- **Lock screen built in**: Mod+Alt+L (or `lock` in a bind) — the clock in the shdntw face, the
  password checked through PAM (`/etc/pam.d/sakura`, same rules as the console login). swaylock and
  hyprlock work too.
- **Password prompts built in**: when an app asks for admin rights, sakura itself draws the
  認証 AUTHENTICATION box; polkit's own helper checks the password. If that can't register, the standalone
  shadow-polkit box takes over (and polkit-gnome after it), with a notice.
- **Hover to focus**: with 設定 SETTINGS → INPUT → FOCUS FOLLOWS MOUSE on (the default), the window under the
  pointer becomes the active one, as in niri. A column only partly on screen isn't taken (that would slide the
  strip), and nothing changes while you drag, with a menu open, over the bar or shelf, or on the lock screen.
- **Display settings live**: 設定 SETTINGS → DISPLAY works as under niri: scale (1.0, 1.25, 1.5, 2.0 …),
  rotation and resolution apply at once, and apps that support fractional scaling (GTK 4, Qt 6, Firefox,
  kitty, foot) redraw sharp at it; sakura's own title bars, lock screen and cursor too. `niri msg output
  <name> scale 1.5` works for a change that lasts until the next config load.
- **Config reload**: when Settings rewrites the config (or on `niri msg action load-config-file`), keys,
  gaps and widths, keyboard layout, touchpad, window rules and the screen settings apply within a second.
- **Every connected screen**: a laptop panel and monitors side by side (left to right by connector name, or
  `position x= y=` in the config), each with its own workspaces. Plugging a screen in or out works while
  running; windows of a removed screen move to the one you're on. Mod+Alt+←/→ focuses the next screen,
  niri's `move-column-to-monitor-*` / `move-window-to-monitor-*` move windows across, clicking a screen
  focuses it. The lock screen covers all of them.
- **Primary screen**: 設定 SETTINGS → DISPLAY → PRIMARY on one screen (niri's `focus-at-startup`, so it works
  in plain niri too). The desktop starts on it, switches to it when it's plugged back in, and an unplugged
  screen's windows move to it.
- **Scale that fits each screen**: without a `scale` in the config, sakura picks one from the screen's size
  and resolution (about 135 dpi on laptop panels, 110 on monitors, in steps of 0.25). The Dell 14 Plus panel
  gets 1.5 (2560×1600) or 1.25 (1920×1200); a 27″ 4K monitor 1.5, a 24″ 1080p one 1.0. Settings → DISPLAY overrides it.
- **Screenshots**: `niri msg action screenshot-screen` / `screenshot-window` (with `--path`) and the
  Print keys work, so `shadow-shot` does too.
- **Pointer**: clicks and hover land exactly where the cursor is drawn, at any scale (apps with a drawn
  shadow, like GTK ones, used to get it a shadow's width up and to the left). Games and apps that lock or
  confine the pointer get it, and the pointer can't wander off past the edge of the screens.
- **A broken config doesn't reset the screen**: if `config.kdl` has an error, sakura keeps the settings
  in use (scale included) and says so, as niri does.
- Waybar, notifications and launchers (layer-shell), clipboard, drag and drop, X11 apps through
  xwayland-satellite, VT switching (Ctrl+Alt+F*).

Not in sakura yet: variable refresh, screen sharing (no screencast portal yet), the overview, tabbed
columns, animations. For those, use *shdntw//sakura* (sakura-wm) or *niri*.

Build: `install.sh` builds it after sakura-wm; on its own `./sakura/build.sh` (`--check`, `--remove`).
**Fallback:** if sakura isn't built or stops within 10 s, the session starts sakura-wm, or plain niri.
Try it without logging out: `sakura --winit` opens it in a window.

## 端窓 Hybrid — TUI and GUI side by side

Pick **shdntw//sakura hybrid** on the login screen. It is niri with a layer on top (`shadow-hybrid`), not a
new compositor, so every niri key, window rule, portal, password prompt, notification and the keyring work
exactly as in plain niri. **Plain *niri* stays in the login list as the fallback**, and `shadow-hybrid stop`
turns the layer off in a running session. If the layer ever fails, niri keeps running underneath.

| Key | What it does |
|---|---|
| **Mod+X** | ⇄ flip the focused window to its other face: Firefox ⇄ w3m, ファイル FILES ⇄ yazi, Resources ⇄ btop, Amberol ⇄ cmus, Thunderbird ⇄ aerc, VS Code ⇄ nvim, Settings ⇄ shadow-tui. The folder, file or page carries over where it can be read |
| **Mod+Alt+X / Mod+Ctrl+X** | flip the whole column / workspace |
| **Mod+Z** | 箱 put the window on the shelf (cubes at the bottom of the screen) |
| **Mod+Shift+Z** | bring the newest cube back (or click it; right-click closes it) |
| **Mod+Alt+Z** | pull the shelf up (shows the windows on it, in GUI and TUI mode, even when empty) · again: put it away |
| **Mod+P** | ◆ palette: every app in a 窓 GUI and a 端 TUI column, Tab switches face |
| **Mod+Ctrl+T** | mode: 窓 GUI → 端窓 HYBRID → 端 TUI (whole screen text: text bar, GUI windows float on top). Leaving TUI mode puts every window back in its old column, row and width, and keeps focus; a window moved while floating floats there again next time |

Nothing is lost on a flip: a face that could hold unsaved work (editor, mail, music, a browser's tabs) is
**parked on the shelf**, not closed, and comes back on the next flip. Only viewers (btop, w3m, yazi, the
Shadow tools) are closed. Mod+F stays niri's maximize, Mod+Shift+F full screen (the bar and the shelf
hide under a full-screen window by themselves).

**Apps with known trouble on niri / Hyprland are never moved, floated, parked or flipped**: games and
Steam (`steam_app_*`, gamescope, Lutris, Heroic), Wine / Proton (`*.exe`), Discord / Vesktop / WebCord, OBS, Zoom, JetBrains pop-ups,
portal file pickers and screen-share dialogs, polkit / keyring password prompts, picture-in-picture.
Add your own: `"hybrid_never": ["regex"]` in `~/.config/shadow-niri/settings.json`. Your own face
pairs: `~/.config/shadow-niri/faces.json` (same shape as `FACES` in `bin/shadow-hybrid`).
The layer also restarts the notification daemon and the password-prompt agent if they aren't running;
in plain niri, 修理 FIX CENTER → *No notifications / password prompts* does the same.
Check it: `shadow-hybrid check` · log: `~/.local/state/shadow-niri/shadow-hybrid.log`.

## 字 The font — shdntw sakura

`fonts/shdntw-sakura/ShdntwSakura-Regular.ttf` is the shdntw//sakura lettering as a real font, for English
**and Japanese**: heavy chamfered stencil capitals, a slashed zero and accented Latin (lowercase is typed as
the same capitals). It also has kana, the 6,355 JIS kanji and more (6,700), Japanese punctuation, fullwidth forms, Greek and
Cyrillic. The Japanese glyphs get the same chunky, cut-corner treatment as the Latin. About 8,300 glyphs.

![specimen](fonts/shdntw-sakura/specimen.png)

The installer puts it in `/usr/local/share/fonts` (and `~/.local/share/fonts`). It is the face of the boot menu,
the splash, the login picture, the lock-screen clock, the wallpapers, the clock in the top bar,
notification titles and the titles of the drawer, settings and fix center.
Use it anywhere as **`shdntw sakura`** (CSS `font-family: "shdntw sakura"`, Inkscape, LibreOffice, kitty...).
It is OFL-1.1 (`fonts/shdntw-sakura/OFL.txt`): the Japanese glyphs are derived from DotGothic16.
Rebuild after changing a letter: `pip install fonttools shapely && python3 fonts/build.py`.

## What's included

| Path | Component |
|------|-----------|
| `niri/config.kdl` | compositor (a template: 設定 SETTINGS renders it to `~/.config/niri/config.kdl` with your values): 1px signal focus ring, square corners, fast springs, Shadow key map, bilingual hotkey overlay (訓練 FIELD TRAINING-lite), Shadow's session fixes (Qt `wayland;xcb`, Java non-reparenting, Electron/Firefox/SDL Wayland), polkit agent, post-update triage |
| `waybar/` | top HUD: kanji workspaces, bilingual app label, clock + Japanese date, battery W, PKG °C, power profile, `UC-Secure −61dBm PEAP/TLS1.2 OK`, 音 volume, gold 更新 badge (only when updates are waiting). ✦ drawer at the far left, tray and 設 settings at the far right. No dock: windows use the full width, and Mod+Space / Mod+Tab / Mod+O reach any app. Nothing is shown in two places |
| `swaync/` | notifications + 速 QUICK SETTINGS (`Mod+A`): Wi-Fi, Bluetooth, airplane, mute, brightness, volume, network / update / power / lock |
| `bin/shadow-apps` | 始 START app drawer (`Mod+Space`, ✦ in the top bar): full-screen overlay with icons, search over names / keywords / commands, category tabs (影 SHADOW, 符号 DEV, 網 INTERNET, 映 MEDIA, …), pinned apps (right-click or `Ctrl+P`), arrow keys + ↵, Esc or a second `Mod+Space` closes it. Layer-shell overlay via gtk4-layer-shell, a floating window without it |
| `bin/shadow-settings` | 設定 SETTINGS (`Mod+Comma`, 設 in the top bar): 壁紙 wallpaper library (preview, fill/fit/center/tile, add images, random/next), 外観 accent colour, gaps, focus ring, inactive opacity, dark apps · 表示 per-monitor mode / scale / rotation / VRR · 入力 keyboard layout, variant, options, repeat, touchpad · 鍵 hotkeys: record, add, move, switch off · 音 output / input device and volume · 網 Wi-Fi list with connect + password, UC-Secure / eduroam, repair · 藍 Bluetooth power, scan, pair, connect · 電 power profile, brightness, lock / screen-off / suspend times, charge limit · 系 system info, update, fix center |
| `bin/shadow-wallpaper` | 壁紙 backend: `set FILE [fill\|fit\|center\|tile]`, `next`, `prev`, `random`, `list`; swaps swaybg without a black flash; the lock screen follows it |
| `bin/shadow-idle` | swayidle with the times from 設定 SETTINGS (lock never blocks suspend) |
| `fuzzel/fuzzel.ini` | 起動 LAUNCH quick launcher (`Mod+D`) with Papirus icons |
| `kitty/kitty.conf` | terminal with the `◢ SHADOW TUI` HUD strip on top |
| `hypr/hyprlock.conf` | 施錠 lock screen on the wallpaper: clock and wordmark in the shdntw sakura face, a faint 桜, prism ticks, Caps Lock warning |
| `starship.toml` | `▌SHADOW ~/ ❯` prompt |
| `bin/shadow-wifi` | `campus ucalgary` (UC-Secure + AirUC-Secure fallback) / `campus eduroam`, PEAP/MSCHAPv2 against the system CAs + `ucalgary.ca`; `repair` ladder (CA → SECLEVEL=1 → PEAP version → MAC permanent → ARP/renew → SECLEVEL=0), stops after a rejected password; live EAP/TLS `log` |
| `bin/shadow-net` | 網 NETWORK panel (`Mod+N`): ↵ connect · c UC-Secure · e eduroam · R repair · F fix device · L log |
| `bin/shadow-fix` | 修理 FIX CENTER (`Mod+Shift+H`, also in quick settings and the app drawer): a window with one **FIX** button per problem, plus FIX ALL / NO-PASSWORD ONLY. Password repairs use the polkit dialog, no terminal. Tabs: 問題 issues · 更新 app caches after an update (CLEAR CACHES) · 鍵 login checks (RESET FAILED LOGINS) · 影 Shadow tools (REPAIR). Apps: file pickers that never open, Discord / Slack / Spotify / Electron Wayland + screen-share flags, keyring for saved logins, emoji fonts, default browser, Discord update loop, VS Code keyring, Chromium flags, VA-API. System: polkit, xwayland-satellite, portals, PipeWire, dark GTK, PAM keyring. `shadow-fix --tui` is the terminal version; `list --json` / `apply ID` for scripts |
| `bin/shadow-update` | 更新 UPDATE (`Mod+U`): checks only when asked, holds sleep while pacman writes, triage afterwards, snapper undo if installed |
| `bin/shadow-power` | 電 POWER: profile cycle (power-profiles-daemon), charge limit with read-back |
| `bin/shadow-widgets` | 卓 WIDGETS (`Mod+W`): clock, EN/JP date, calendar, battery, Wi-Fi, update, workspaces |
| `art/wallpapers/*.svg` | prism (default), 桜 kanji, stencil rows, type specimen, contour + Vitruvian, blueprint grid, signal horizon — rendered to PNG at install; your own go in `~/Pictures/Wallpapers`. `art/make-art.py` draws the kanji / stencil / specimen ones and the login picture |
| `boot/` | prism GRUB theme (wordmark, glass panels, ember selection), Plymouth splash (prism panels + ember ring, LUKS prompt), greetd + tuigreet login with the 端 terminal session — `boot/install-boot.sh` |

## Install from a clone

```sh
git clone https://github.com/namixayah/shadow-niri ~/shadow-niri && cd ~/shadow-niri
./install.sh                          # all in one (--no-boot: desktop only, --yes: no question)
niri-session                          # from a TTY
shadow-wifi campus ucalgary           # campus Wi-Fi (asks for user + password)
```

### The app drawer or settings don't open

First make sure you have the new version: if Mod+Comma opens nano, run the update command from [Already installed?](#already-installed-update-to-the-app-drawer--settings-version). Then open a terminal (`Mod+Return`) and run:

```sh
~/shadow-niri/bin/shadow-doctor          # what's wrong (opens each app for 4 s as a test)
~/shadow-niri/bin/shadow-doctor --fix    # repair it: packages, /usr/local/bin links, niri + waybar config
```

The usual cause is a `git pull` without re-running `./install.sh`: the new tools aren't linked into `/usr/local/bin` and the GTK4 packages aren't installed, so the bar and hotkeys call commands that don't exist. When an app does crash, it now shows a notification and logs to `~/.local/state/shadow-niri/`.

### No app opens at all (from the drawer, a terminal, anywhere)

Cause found and fixed: the drawer preloads `libgtk4-layer-shell` (GTK4) into itself, and older versions
passed that `LD_PRELOAD` on to every app they started — and to every terminal opened from the drawer, and
everything started from that terminal. A GTK3 app with GTK4 preloaded hangs on
`cannot register existing type 'GdkDisplayManager'` and never shows a window. Update, then log out and in
(or close terminals opened from the old drawer):

```bash
curl -fsSL https://raw.githubusercontent.com/namixayah/shadow-niri/main/get.sh | bash
shadow-fix apply preload session
```

`session` also covers starting niri with plain `niri` instead of `niri-session`: systemd and D-Bus then
never learn `WAYLAND_DISPLAY`, so D-Bus-started apps (Nautilus, Text Editor, portals, file pickers) die
headless. The niri config now imports the session environment at every login either way.

### Missing packages, wallpapers, mixed icons

- **Missing packages** are installed the moment a tool needs them (`shadow-need`): the wallpaper tool
  installs `swaybg`/`jq`, the reload installs the bar and notifications, and every login checks the
  whole desktop (`shadow-need --core`, asks your password only when something is missing).
- **Wallpapers:** if the bundled ones were never rendered they are rendered on the spot; a new
  wallpaper replaces the old only once it is really showing (an image swaybg can't read no longer
  leaves a black screen, and the old choice is kept); 設定 SETTINGS follows changes made with
  Mod+Shift+W or new files in the wallpaper folders while it is open.
- **Icons:** one theme everywhere (Papirus-Dark) and one style for the Shadow tools' own icons in the
  drawer, launcher and settings. Fix center → *Icons look mixed* re-applies it.

### Wallpaper not showing / Wi-Fi cutting out

- **Wallpaper:** an old niri rule put swaybg into the overview *backdrop*, and every workspace paints
  its solid background over the backdrop, so the wallpaper ran but was never visible. The rule is gone;
  update and press Mod+Ctrl+Shift+R.
- **Wi-Fi:** nothing in shdntw//sakura touches Wi-Fi on its own (the bar only reads the status). Drops come
  from a second network manager (iwd / dhcpcd / systemd-networkd, often left on by archinstall) fighting
  NetworkManager, or from the driver's Wi-Fi power saving. The installer now turns both off; on an
  installed system: 修理 FIX CENTER → *Wi-Fi keeps cutting out* (or `shadow-fix apply wifi`).

### Changed something and the desktop didn't refresh

niri re-reads `config.kdl` by itself, but a reload never re-runs `spawn-at-startup` and leaves running
programs alone, so the bar, notifications, wallpaper and idle times kept their old state. Press
**Mod+Ctrl+Shift+R**, use 設定 SETTINGS → APPEARANCE → **RELOAD EVERYTHING**, or run `shadow-reload`. It
re-renders and loads the config right away, waits for the old waybar to exit before starting the new one,
and starts everything through niri so it gets the clean session environment, like at login.

### Firefox, Discord and other apps

**Discord won't open?** The launcher goes through `shadow-discord`: it ends a Discord that is running
without a window (hidden in the tray or stuck — the usual reason nothing happens), removes the stale lock,
turns off the update loop, sets aside the `chrome-sandbox` helper of the copy Discord updates itself into (`~/.config/discord/app-1.x`, the *SUID sandbox helper … not configured correctly* crash), and if Discord crashes at start it retries without the GPU, then in X11 mode,
then with no flags, and remembers what worked. `shadow-discord --reset` forgets it and clears the caches;
the log is `~/.local/state/shadow-niri/discord.log`. 修理 FIX CENTER → *Discord won't open* does the same.

`install.sh` already sets up what these apps need on niri: GTK file chooser for the portal (otherwise "upload file" / "save as" dialogs never open), Wayland + PipeWire screen-share flags for Electron apps and for Discord / Slack / Spotify launchers (a copy in `~/.local/share/applications`, delete it to undo), the keyring so logins stick, emoji + Latin fonts, and a default browser so links open. Qt apps (OBS, VLC, KeePassXC) run natively on Wayland with the dark GTK look (`qt5-wayland` / `qt6-wayland`, `QT_QPA_PLATFORMTHEME=gtk3`), GTK3 apps use `adw-gtk3-dark`, and one Adwaita cursor (size in 設定 SETTINGS → APPEARANCE) reaches every app, X11 ones like Steam and Wine included. `SDL_VIDEODRIVER` is deliberately not forced, because forcing it stops Steam and older games from starting. niri rules float picture-in-picture, file dialogs (by their exact titles), password prompts, small tools and Steam pop-ups; a window you're screen-sharing is never dimmed and gets an orange frame; the top-left hot corner is off so the bar's brand doesn't open the overview (switch it back on in APPEARANCE). If something still misbehaves, open 修理 FIX CENTER (`Mod+Shift+H`) and press FIX; after a big update, 更新 AFTER AN UPDATE → CLEAR CACHES fixes blank Electron / Firefox windows.

### Settings, and where they live

Everything 設定 SETTINGS changes is saved in `~/.config/shadow-niri/settings.json`. The niri config is no longer a symlink: it is rendered from `niri/config.kdl` (lines marked `// @key` get your values, monitors go in at `// @outputs`), checked with `niri validate`, and only then written, so a bad value never breaks the session. `shadow-settings --apply` re-renders it by hand. Rules of your own go in `~/.config/shadow-niri/niri-extra.kdl` (top-level nodes, appended at the end) and survive updates. An existing hand-edited `config.kdl` is kept as `config.kdl.bak-DATE` the first time.

### During a fresh install (archinstall)

archinstall runs "custom commands" inside the new system at the end of the install, after your user exists. The included config uses that to set up everything, boot chain included:

```sh
# from the Arch ISO, once you're online
curl -fsSLO https://raw.githubusercontent.com/namixayah/shadow-niri/main/archinstall/user_configuration.json
archinstall --config user_configuration.json
```

Pick disk, user, and **GRUB** as the bootloader in the menu as usual (systemd-boot works too, but can't be themed). The config sets NetworkManager and PipeWire and adds this custom command:

```sh
curl -fsSL https://raw.githubusercontent.com/namixayah/shadow-niri/main/archinstall/setup.sh -o /root/shadow-niri-setup.sh && bash /root/shadow-niri-setup.sh
```

`archinstall/setup.sh` clones the repo into the user's home, runs `install.sh --system --yes` as root and `install.sh --user` as the user, sets zsh, and installs the GRUB theme, Plymouth splash, the login screen with its picture and the silent boot, all without asking. Options: `--user NAME`, `--no-boot`, `--boot=plymouth,greetd`, `--tui-login`, `--repo URL`, `--branch B`.

On an existing install, the same split works by hand: `sudo ./install.sh --system` then `./install.sh --user`.

### Boot chain (opt-in)

```sh
./boot/install-boot.sh --dry-run      # print every command, change nothing
./boot/install-boot.sh                # asks before GRUB, Plymouth, the login and silent boot, one at a time
./boot/install-boot.sh --plymouth     # only one part (--grub --plymouth --greetd --quiet)
./boot/install-boot.sh --greetd --tui-login   # the console login instead of the picture one
```

- **GRUB:** theme into `/usr/share/grub/themes/shadow-niri`: the prism background, the menu and countdown in the **shdntw sakura** face, an ember bar on the selected entry (fonts made with `grub-mkfont`; JetBrains Mono for the C / E console). `GRUB_THEME` set, `grub-mkconfig` run. Skipped if you use systemd-boot (it can't be themed).
- **Plymouth:** adds the `plymouth` hook to mkinitcpio (before `encrypt`, so the LUKS prompt is the themed bullet box) and the `kms` hook (the splash can't draw before the GPU driver is up; NVIDIA gets its modules in the initramfs plus `nvidia_drm.modeset=1`). Adds `quiet splash loglevel=3 rd.udev.log_level=3 vt.global_cursor_default=0` to the kernel line wherever it lives — GRUB, systemd-boot entries or `/etc/kernel/cmdline` — then rebuilds the initramfs. The splash's status lines, percentage and the DECRYPT heading are pictures in the shdntw sakura face (the initramfs has no fonts to speak of); shutdown, reboot and offline updates get their own line.
- **Login (greetd):** **ReGreet** — a graphical login with the shdntw//sakura picture (`art/login/login.svg`), a dark glass box with an ember edge, the clock in the display face; pick *niri* or *shdntw//sakura — terminal* in the session list. It runs in `cage`. Want the console login instead (tuigreet, F2 / F3 / F12 keys, no picture — a text console can't show one): `./boot/install-boot.sh --greetd --tui-login`. Either way it waits for the splash to finish instead of cutting it off. It never drops to a text login: if ReGreet can't start (GPU / renderer trouble) it starts again with software rendering, and what went wrong is in `/var/log/regreet/cage.log` (`shadow-doctor` shows it). **No login screen after installing?** Run `shadow-doctor --fix`, press FIX on *No shdntw//sakura login screen* in 修理 FIX CENTER, or `./boot/install-boot.sh --greetd --yes`, then reboot. Each boot part now runs on its own, so a GRUB or splash error no longer stops the login from being set up.
- **Silent boot and shutdown** (`--quiet`): only errors on screen from the boot menu to the login and back. Kernel line `quiet loglevel=3 rd.udev.log_level=3 udev.log_level=3 systemd.show_status=auto rd.systemd.show_status=auto vt.global_cursor_default=0`; `kernel.printk = 3 3 3 3` for later kernel messages; fsck output to the journal; GRUB's *Loading Linux… / Loading initial ramdisk…* lines taken out (a pacman hook keeps them out after grub updates); 15 s instead of 90 s for a service that won't stop (*A stop job is running for… 1min 30s*); the Plymouth shutdown / reboot splash switched on. A single verbose boot when you need to see everything: press **E** in GRUB, delete `quiet splash`, **F10**.
- A hidden GRUB menu (or a 0 s timeout) is switched to a 3 s menu so the theme is actually seen.

`./install.sh` does all of this as part of the install (`--no-boot` leaves it out). No splash at
boot? 修理 FIX CENTER → *No boot splash* repairs it (or `shadow-fix apply splash`).

Every edited file is backed up as `*.shadow-bak-DATE`.

## Keys

| Key | Action |
|-----|--------|
| `Mod+Return` / `Mod+Space` / `Mod+D` | 端末 terminal / 始 app drawer / 起動 quick launcher |
| `Mod+Comma` · `Mod+Shift+W` | 設定 settings · 壁紙 next wallpaper |
| `Mod+A` · `Mod+W` | 速 quick settings · 卓 widgets |
| `Mod+N` · `Mod+Shift+H` · `Mod+U` | 網 network · 修理 fix center · 更新 update |
| `Ctrl+Shift+Esc` | 処理 tasks (btop) |
| `Mod+H` `Mod+L` / `Mod+J` `Mod+K` | focus column / window |
| `Mod+Ctrl+H/L` | move column |
| `Mod+Tab` | next window |
| `Mod+O` | overview |
| `Mod+T` | tabbed column |
| `Mod+R` / `Mod+F` | cycle width / maximize column |
| `Mod+B` | ▤ the next window opens **below** this one, in its column (`Mod+B` again cancels) |
| `Mod+[` · `Mod+]` · `Mod+.` | ▤ tile this window under the one on the left · on the right · take it out of the column |
| `Mod+1-9` · `Mod+Ctrl+←/→` | workspace 壱–玖 · previous / next |
| `Mod+Shift+B` | hide / show the bars |
| `Mod+Alt+L` | 施錠 lock |
| `Mod+Alt+←/→` | focus the screen to the left / right |
| `Print` · `Ctrl+Print` · `Alt+Print` · `Mod+Shift+S` | 撮影 drag an area · the screen · the window · screenshot panel |
| `Mod+Ctrl+Shift+R` | 再読込 reload the desktop (config, bar, notifications, wallpaper, idle) |
| `Mod+Shift+T` · `Mod+Ctrl+T` | 端 terminal UI · switch the hotkeys between GTK windows and the terminal UI |
| `Mod+F1` | every key, with its bilingual title |

### Your own hotkeys

Every key above can be moved, switched off or replaced, and you can add new ones, in 設定 SETTINGS → 鍵 KEYS (`shadow-settings --page keys`): press **+ ADD HOTKEY**, press the keys (● RECORD) or type them (`Mod+Shift+B`, `Ctrl+Alt+T`, `XF86AudioPlay`, `Mod+WheelScrollDown`), then pick a shell command or one of niri's actions (workspaces, columns, overview, screenshots, monitors, …). Optional: a title for the `Mod+F1` overlay, "works on the lock screen", "don't repeat while held". Your hotkey wins when a built-in one uses the same key, and niri checks the result before it is used.

The same from a terminal:

```sh
shadow-settings --binds                                 # every hotkey and its state
shadow-settings --bind Mod+B firefox                    # run a command
shadow-settings --bind Mod+Alt+3 --action focus-workspace 3
shadow-settings --rebind Mod+D Mod+Shift+D              # move a built-in key
shadow-settings --unbind Mod+Q                          # remove yours / switch a built-in off
shadow-settings --reset-binds
```

## Not carried over from Shadow TUI

Shadow TUI 10.0 runs on its own compositor; these need its daemons and have no niri equivalent here: the habit-learning power daemon (`LEARNING d/7`, NPU card), kinetic unfold animations, the Lua self-healing layer, GitHub state sync, and the optional security package. The mockups show them as design targets.

## Mockups

Design boards for every screen (desktop, system kit, apps, GRUB, Plymouth) live on the design canvas. Their sources are in `docs/mockups/*.dc.html`; they render inside the canvas editor, not as standalone pages.

## Layout of this repository

```
niri/ waybar/ swaync/ fuzzel/ kitty/ hypr/ starship.toml   configs, linked into ~/.config
fonts/      shdntw sakura (TTF, OFL) + build.py that draws it
bin/        shadow-apps · shadow-settings · shadow-tui · shadow-open · shadow-wallpaper · shadow-idle · shadow-doctor
            shadow-fix (+ shadow-fix-gui) · shadow-wifi · shadow-net · shadow-update · shadow-power · shadow-widgets
            shadow-polkit (認証 password box) · shadow-lock (施錠 lock screen) · shadow-files (ファイル FILES)
applications/  .desktop entries for 設定 SETTINGS, 始 START and ファイル FILES
system/     /etc/pam.d/shadow-lock · artcraft/ (root helper, polkit action + rule for password-free installs)
art/        wallpapers/*.svg, login/login.svg (rendered to PNG at install) · make-art.py
boot/       grub/ plymouth/ greetd/ + install-boot.sh (opt-in)
docs/       mockups/
get.sh      one-line installer (curl … | bash)
install.sh  everything, all in one (--no-boot / --tui-login / --artcraft / --yes / --system / --user)
archinstall/ setup.sh + user_configuration.json (install during archinstall)
```
