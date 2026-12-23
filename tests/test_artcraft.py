import os

import pytest

from conftest import load_script

art = load_script("bin/shadow-artcraft")
root = load_script("system/artcraft/artcraft-root", "artcraft_root")


def test_find_raises_instead_of_exiting():
    with pytest.raises(art.ArtcraftError):
        art.find([{"name": "A", "exec": "a"}], "b")


@pytest.mark.parametrize("mem, ok", [("8g", "8G"), ("12G", "12G"), ("1.5T", "1.5T"), ("lots", None)])
def test_valid_mem(mem, ok):
    if ok:
        assert art.valid_mem(mem) == ok
    else:
        with pytest.raises(art.ArtcraftError):
            art.valid_mem(mem)


def test_mem_high_is_ninety_percent():
    assert art.mem_high("10G") == "9216M"


def test_download_is_checked_to_be_the_named_app(monkeypatch):
    monkeypatch.setattr(art, "latest_release", lambda repo: ("v1.0.0", "1.0.0"))
    monkeypatch.setattr(art, "fetch", lambda url, dest: open(dest, "wb").write(b"pkg"))
    monkeypatch.setattr(art, "package_name", lambda pkg: "ai.storyteller.photocraft")
    pkg, ver = art.download_pkg("photocraft")
    assert ver == "1.0.0" and os.path.exists(pkg)
    monkeypatch.setattr(art, "package_name", lambda pkg: "evil")
    with pytest.raises(RuntimeError, match="not installing"):
        art.download_pkg("wordcraft")
    assert not any(n.startswith("wordcraft") for n in os.listdir(art.CACHE))


def test_main_maps_errors_to_exit_codes(capsys):
    assert art.main(["frob"]) == 2
    assert art.main(["set", "nobody", "mem", "4G"]) == 1
    assert "no ArtCraft app" in capsys.readouterr().err


def test_root_helper_refuses_without_root(monkeypatch):
    monkeypatch.setattr(root.os, "geteuid", lambda: 1000)
    with pytest.raises(SystemExit):
        root.main(["install", "photocraft"])


def test_root_helper_refuses_anything_but_craft_apps(monkeypatch):
    monkeypatch.setattr(root.os, "geteuid", lambda: 0)
    with pytest.raises(SystemExit):
        root.main(["install", "photocraft", "../../etc/passwd"])
    assert root.main(["frob"]) == 2


def test_root_helper_checks_the_release_tag_and_package(monkeypatch, tmp_path):
    class Resp:
        def __init__(self, url):
            self.url = url

        def geturl(self):
            return self.url

        def __enter__(self):
            return self

        def __exit__(self, *a):
            return False

    monkeypatch.setattr(root, "get", lambda url, dest=None, method="GET":
                        Resp(root.GH + "photocraft/releases/tag/v1;rm") if dest is None else None)
    with pytest.raises(SystemExit):
        root.fetch_pkg("photocraft", str(tmp_path))
