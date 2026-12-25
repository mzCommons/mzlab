"""The portable zip check (tools/portable_zip_check.py) and its place in desktop.yml: what it can prove without Windows."""
import hashlib
import re
import struct
import subprocess
import sys
import zipfile
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))
import portable_zip_check as pz  # noqa: E402

WF = (ROOT / ".github" / "workflows" / "desktop.yml").read_text(encoding="utf-8")


def test_missing_entries():
    assert pz.missing(["mzLab/mzlab.exe", "mzLab/portable"]) == []
    assert pz.missing(["mzLab/mzlab.exe"]) == ["mzLab/portable"]


def test_zip_without_marker_fails(tmp_path):
    z = tmp_path / "p.zip"
    with zipfile.ZipFile(z, "w") as f:
        f.writestr("mzLab/mzlab.exe", b"x")
    r = subprocess.run([sys.executable, str(ROOT / "tools" / "portable_zip_check.py"), str(z)], capture_output=True, text=True)
    assert r.returncode == 1 and "portable" in r.stderr


def test_missing_zip_exit_2(tmp_path):
    r = subprocess.run([sys.executable, str(ROOT / "tools" / "portable_zip_check.py"), str(tmp_path / "no.zip")], capture_output=True, text=True)
    assert r.returncode == 2


def test_workflow_runs_check_after_zip_on_windows_only():
    i_zip = WF.index("- name: Portable zip (Windows)")
    m = re.search(r"- name: Portable zip starts from a clean folder \(Windows\)\n\s+if: runner.os == 'Windows'\n\s+shell: bash\n\s+run: python tools/portable_zip_check.py target/desktop/mzlab-portable.zip\n", WF)
    assert m and m.start() > i_zip
    # the smoke script the check calls exists
    assert pz.SMOKE.is_file()


def test_locked_files_in_the_temp_folder_do_not_fail_the_check():
    # 20 Dec: WebView2 helpers still held data/webview files when the folder was removed; the check had passed and still went red
    assert 'ignore_cleanup_errors=True' in (ROOT / "tools" / "portable_zip_check.py").read_text(encoding="utf-8")


def package(path, files):
    with zipfile.ZipFile(path, "w") as f:
        for name, data in files.items():
            f.writestr(name, data)
    return hashlib.sha256(path.read_bytes()).hexdigest()


def test_own_webview_is_unpacked_only_when_its_hash_is_right(tmp_path):
    p = tmp_path / "w.nupkg"
    sha = package(p, {pz.IN_PACKAGE + "msedgewebview2.exe": b"x", pz.IN_PACKAGE + "Locales/en-US.pak": b"y", "LICENSE.txt": b"z"})
    assert pz.unpack(p, sha, tmp_path / "out") == 2
    assert sorted(f.name for f in (tmp_path / "out").rglob("*") if f.is_file()) == ["en-US.pak", "msedgewebview2.exe"]
    with pytest.raises(SystemExit, match="SHA-256"):
        pz.unpack(p, "0" * 64, tmp_path / "no")
    assert not (tmp_path / "no").exists()


def test_used_version_is_the_one_of_the_profile(tmp_path):
    assert pz.used_version(tmp_path) == ""
    f = tmp_path / "webview" / "EBWebView" / "Last Version"
    f.parent.mkdir(parents=True)
    f.write_text("157.0.4341.60")
    assert pz.used_version(tmp_path) == pz.OWN_VERSION


def test_own_webview_runs_at_night_and_never_in_a_release():
    step = WF[WF.index("- name: Portable zip with its own web view"):].split("- name:")[1]
    assert "schedule" in step and "!inputs.published" in step and "--own-webview" in step


def program(flags: int) -> bytes:
    """The header of a 64-bit Windows program with one section, which holds the load configuration."""
    b = bytearray(0x400)
    struct.pack_into("<I", b, 0x3C, 0x80)
    b[0x80:0x84] = b"PE\0\0"
    struct.pack_into("<H", b, 0x80 + 6, 1)                       # sections
    struct.pack_into("<H", b, 0x80 + 20, 240)                    # size of the optional header
    struct.pack_into("<II", b, 0x80 + 24 + 112 + 80, 0x1010, 0x140)
    struct.pack_into("<4I", b, 0x80 + 24 + 240 + 8, 0x200, 0x1000, 0x200, 0x200)
    struct.pack_into("<H", b, 0x210 + 78, flags)
    return bytes(b)


def test_the_flag_that_keeps_the_libraries_to_the_system_is_read():
    assert pz.load_flags(program(0x800)) == 0x800
    assert pz.load_flags(program(0)) == 0
