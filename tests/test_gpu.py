"""shadow-gpu against pretend machines: a fake /sys with the graphics cards (no lspci, no root)."""
import os
import subprocess

import pytest

from conftest import REPO

GPU = os.path.join(REPO, "bin", "shadow-gpu")


def card(root, name, vendor, device, driver, boot_vga):
    dev = root / "devs" / name
    dev.mkdir(parents=True)
    (dev / "vendor").write_text(f"0x{vendor}\n")
    (dev / "device").write_text(f"0x{device}\n")
    (dev / "boot_vga").write_text(f"{boot_vga}\n")
    drv = root / "drivers" / driver
    drv.mkdir(parents=True, exist_ok=True)
    (dev / "driver").symlink_to(drv)
    (root / "class" / "drm" / name).mkdir(parents=True)
    (root / "class" / "drm" / name / "device").symlink_to(dev)


def run(root, tmp_path, *args):
    env = dict(os.environ, SHADOW_SYSFS=str(root), SHADOW_GPU_MODCONF=str(tmp_path / "nvidia.conf"),
               XDG_STATE_HOME=str(tmp_path / "state"))
    return subprocess.run(["bash", GPU, *args], env=env, capture_output=True, text=True, timeout=30)


@pytest.fixture
def hybrid(tmp_path):
    """A laptop: Intel graphics drives the boot screen, an RTX A2000 8 GB laptop GPU on NVIDIA's driver."""
    root = tmp_path / "sys"
    card(root, "card0", "10de", "25b8", "nvidia", 0)
    card(root, "card1", "8086", "7d55", "i915", 1)
    (root / "module" / "nvidia_drm" / "parameters").mkdir(parents=True)
    (root / "module" / "nvidia_drm" / "parameters" / "modeset").write_text("Y\n")
    (root / "module" / "nvidia").mkdir()
    (root / "class" / "power_supply" / "BAT0").mkdir(parents=True)
    return root


def test_hybrid_laptop_draws_on_the_built_in_gpu(hybrid, tmp_path):
    env = run(hybrid, tmp_path, "--env").stdout
    assert "WLR_DRM_DEVICES=/dev/dri/card1:/dev/dri/card0" in env
    assert "GBM_BACKEND" not in env           # NVIDIA-only settings would break the Intel-drawn desktop


def test_missing_module_options_are_found_and_written(hybrid, tmp_path):
    assert "modconf" in run(hybrid, tmp_path, "--list").stdout
    assert run(hybrid, tmp_path, "--check").returncode == 0
    run(hybrid, tmp_path, "--root-part", "modconf")
    conf = (tmp_path / "nvidia.conf").read_text()
    assert "options nvidia_drm modeset=1 fbdev=1" in conf
    assert "NVreg_PreserveVideoMemoryAllocations=1" in conf
    assert run(hybrid, tmp_path, "--check").returncode == 1      # nothing left to fix


def test_nvidia_only_desktop_gets_nvidia_gbm(tmp_path):
    root = tmp_path / "sys"
    card(root, "card0", "10de", "2531", "nvidia", 1)
    (root / "module" / "nvidia_drm").mkdir(parents=True)
    env = run(root, tmp_path, "--env").stdout
    assert "GBM_BACKEND=nvidia-drm" in env and "WLR_NO_HARDWARE_CURSORS=1" in env


def test_vm_draws_in_software_and_needs_no_fix(tmp_path):
    root = tmp_path / "sys"
    card(root, "card0", "1af4", "1050", "virtio_gpu", 1)
    assert "WLR_RENDERER_ALLOW_SOFTWARE=1" in run(root, tmp_path, "--env").stdout
    assert run(root, tmp_path, "--check").returncode == 1


def test_pre_turing_card_is_a_note_not_a_fix(tmp_path):
    root = tmp_path / "sys"
    card(root, "card0", "10de", "1c03", "nouveau", 1)
    out = run(root, tmp_path, "--list").stdout
    assert out.startswith("legacy|") and run(root, tmp_path, "--check").returncode == 1


def test_prime_offload_sets_nvidia_for_one_program(hybrid, tmp_path):
    out = run(hybrid, tmp_path, "run", "env").stdout
    assert "__NV_PRIME_RENDER_OFFLOAD=1" in out and "__GLX_VENDOR_LIBRARY_NAME=nvidia" in out
