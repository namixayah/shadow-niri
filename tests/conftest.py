"""Shared fixtures: every test gets its own XDG folders, so nothing touches the real ~/.config."""
import importlib.machinery
import importlib.util
import os
import sys

import pytest

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(REPO, "lib"))


@pytest.fixture(autouse=True)
def xdg(tmp_path, monkeypatch):
    for var, sub in (("XDG_CONFIG_HOME", "config"), ("XDG_STATE_HOME", "state"), ("XDG_CACHE_HOME", "cache"),
                     ("XDG_DATA_HOME", "data"), ("XDG_RUNTIME_DIR", "run")):
        d = tmp_path / sub
        d.mkdir()
        monkeypatch.setenv(var, str(d))
    for var in ("NIRI_SOCKET", "SHDNTW_WAYFIRE", "WAYFIRE_SOCKET", "LD_PRELOAD"):
        monkeypatch.delenv(var, raising=False)
    return tmp_path


def load_script(relpath, name=None):
    """Import one of the extensionless programs (bin/shadow-…) as a module, without running main()."""
    path = os.path.join(REPO, relpath)
    name = name or os.path.basename(relpath).replace("-", "_")
    loader = importlib.machinery.SourceFileLoader(name, path)
    mod = importlib.util.module_from_spec(importlib.util.spec_from_loader(name, loader))
    loader.exec_module(mod)
    return mod
