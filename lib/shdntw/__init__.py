"""shdntw — the code the shdntw//sakura programs in bin/ share.

Each program finds this package through its own real path (bin/ is symlinked into /usr/local/bin):

    sys.path.insert(0, os.path.join(os.path.dirname(os.path.dirname(os.path.realpath(__file__))), "lib"))

Modules: paths (XDG folders), settings (the one owner of settings.json), gtkboot (GTK start-up: the
gtk4-layer-shell preload, the crash guard, icons, CSS), niri (the `niri msg` client), desktop (.desktop
scanning), authui (the lock screen and password box drawing), runlog (per-program log files).
"""
