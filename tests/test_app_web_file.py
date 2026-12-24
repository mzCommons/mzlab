"""The page of the Mac app in one file (crates/mzlab-desktop/web_file.py): every file of dist/ comes back, and only the Mac build leaves the page out of the program."""
import importlib.util
import json
import pathlib
import shutil
import subprocess

import pytest

ROOT = pathlib.Path(__file__).resolve().parent.parent
DESK = ROOT / "crates/mzlab-desktop"
spec = importlib.util.spec_from_file_location("web_file", DESK / "web_file.py")
web_file = importlib.util.module_from_spec(spec)
spec.loader.exec_module(web_file)


@pytest.mark.skipif(shutil.which("zstd") is None, reason="zstd is not installed")
def test_every_file_comes_back(tmp_path):
    dist, out = tmp_path / "dist", tmp_path / web_file.NAME
    files = {"index.html": b"<!doctype html>" * 50, "static/a/b.js": b"let a=1;" * 90, "static/dot.png": bytes(range(200)), "static/empty.txt": b""}
    for n, b in files.items():
        (dist / n).parent.mkdir(parents=True, exist_ok=True)
        (dist / n).write_bytes(b)
    web_file.build(dist, out)
    raw = out.read_bytes()
    n = len(web_file.MAGIC)
    assert raw[:n] == web_file.MAGIC
    body = n + 8 + int.from_bytes(raw[n:n + 8], "little")
    index = json.loads(raw[n + 8:body])
    assert [i[0] for i in index] == sorted("/" + f for f in files)
    for path, at, stored, size in index:
        part = raw[body + at:body + at + stored]
        if stored != size:
            assert stored < size
            part = subprocess.run(["zstd", "-dqc"], input=part, stdout=subprocess.PIPE, check=True).stdout
        assert part == files[path[1:]] and len(part) == size
    assert body + sum(i[2] for i in index) == len(raw)


def test_only_the_mac_reads_the_file():
    mac = json.loads((DESK / "tauri.macos.conf.json").read_text(encoding="utf-8"))
    assert mac["build"] == {"frontendDist": None} and mac["bundle"]["resources"] == {web_file.NAME: web_file.NAME}
    assert json.loads((DESK / "tauri.conf.json").read_text(encoding="utf-8"))["build"]["frontendDist"] == "dist"
    assert not (DESK / "tauri.linux.conf.json").exists() and not (DESK / "tauri.windows.conf.json").exists()
    rust = (DESK / "src/web_file.rs").read_text(encoding="utf-8")
    assert f'NAME: &str = "{web_file.NAME}"' in rust and 'b"mzweb/1\\n"' in rust


def test_no_zstd_program_stops_the_build(tmp_path, monkeypatch):
    monkeypatch.setattr(web_file.shutil, "which", lambda _: None)
    with pytest.raises(SystemExit, match="zstd"):
        web_file.build(tmp_path, tmp_path / "x")
