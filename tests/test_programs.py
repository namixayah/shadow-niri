"""Every Python program compiles, and the ones that need no GTK can be imported without running."""
import ast
import glob
import os

import pytest

from conftest import REPO, load_script


def python_programs():
    out = []
    for p in sorted(glob.glob(os.path.join(REPO, "bin", "*")) + [os.path.join(REPO, "system/artcraft/artcraft-root")]):
        if not os.path.isfile(p):
            continue
        with open(p, "rb") as f:
            first = f.readline()
        if first.startswith(b"#!") and b"python" in first:
            out.append(p)
    return out


@pytest.mark.parametrize("path", python_programs(), ids=os.path.basename)
def test_compiles(path):
    with open(path, encoding="utf-8") as f:
        compile(f.read(), path, "exec")


@pytest.mark.parametrize("path", python_programs(), ids=os.path.basename)
def test_main_only_runs_under_the_main_guard(path):
    """No top-level main() / cli() call: importing a program must not run it."""
    with open(path, encoding="utf-8") as f:
        tree = ast.parse(f.read())
    for node in tree.body:
        call = node.value if isinstance(node, ast.Expr) else None
        if isinstance(call, ast.Call) and isinstance(call.func, ast.Name):
            assert call.func.id not in ("main", "cli"), f"{os.path.basename(path)}: {call.func.id}() at import"


@pytest.mark.parametrize("prog", ["bin/shadow-wfmsg", "bin/shadow-hybrid", "bin/shadow-artcraft",
                                  "bin/shadow-discord", "bin/shadow-tui"])
def test_imports_without_side_effects(prog, xdg):
    load_script(prog)
    assert not os.listdir(xdg / "config"), "importing must not write settings"
