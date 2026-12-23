import json
import os
import threading

from shdntw import paths, settings


def write(data):
    os.makedirs(paths.config_dir(), exist_ok=True)
    with open(settings.path(), "w") as f:
        json.dump(data, f)


def test_defaults_when_missing():
    s = settings.load()
    assert s["appearance"]["accent"] == settings.DEFAULTS["appearance"]["accent"]
    assert settings.get("drawer.pinned") == []
    assert settings.get("no.such.key", "x") == "x"


def test_set_key_creates_the_file_and_keeps_other_keys():
    write({"keep": 1})
    settings.set_key("ui", "tui")
    with open(settings.path()) as f:
        assert json.load(f) == {"keep": 1, "ui": "tui"}


def test_save_merges_what_another_program_wrote():
    write({"drawer": {"pinned": ["a.desktop"]}, "ui": "gui"})
    base = settings.read_raw()
    mine = json.loads(json.dumps(base))
    mine["ui"] = "tui"
    write({"drawer": {"pinned": ["a.desktop", "b.desktop"]}, "ui": "gui"})   # the drawer pinned b meanwhile
    settings.save(mine, base)
    on_disk = settings.read_raw()
    assert on_disk["ui"] == "tui"
    assert on_disk["drawer"]["pinned"] == ["a.desktop", "b.desktop"]


def test_concurrent_updates_all_land():
    write({"n": []})

    def add(i):
        settings.update(lambda d: d.setdefault("n", []).append(i))

    threads = [threading.Thread(target=add, args=(i,)) for i in range(20)]
    for t in threads:
        t.start()
    for t in threads:
        t.join()
    assert sorted(settings.read_raw()["n"]) == list(range(20))


def test_broken_file_is_kept_aside_not_overwritten():
    os.makedirs(paths.config_dir(), exist_ok=True)
    with open(settings.path(), "w") as f:
        f.write("{not json")
    assert settings.read_raw() == {}
    settings.set_key("ui", "gui")
    kept = [n for n in os.listdir(paths.config_dir()) if n.startswith("settings.json.broken")]
    assert kept, "the broken file must be kept"
    with open(os.path.join(paths.config_dir(), kept[0])) as f:
        assert f.read() == "{not json"


def test_old_desktop_ids_of_pinned_apps_are_migrated():
    write({"drawer": {"pinned": ["shadow.niri.Settings.desktop", "firefox.desktop"]}})
    assert settings.get("drawer.pinned") == ["org.shdntw.sakura.Settings.desktop", "firefox.desktop"]


def test_write_json_leaves_no_temp_files(tmp_path):
    target = tmp_path / "x" / "data.json"
    settings.write_json(str(target), {"a": 1})
    assert json.loads(target.read_text()) == {"a": 1}
    assert os.listdir(target.parent) == ["data.json"]
