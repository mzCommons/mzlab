"""tools/mac_update_arch.py: the two updates of the Mac app. The tools of macOS are replaced by small scripts: lipo keeps the line of its processor."""
import sys
import tarfile
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
import mac_update_arch as m  # noqa: E402

TOOLS = {
    "ditto": 'cp -R "$1" "$2"',
    "lipo": 'grep "^$3 " "$1" > "$5"',     # FILE -thin ARCH -output OUT
    "codesign": 'test "$1" = --verify',
}


@pytest.fixture
def app(tmp_path, monkeypatch):
    bin_ = tmp_path / "bin"
    bin_.mkdir()
    for name, line in TOOLS.items():
        (bin_ / name).write_text(f"#!/bin/sh\n{line}\n")
        (bin_ / name).chmod(0o755)
    monkeypatch.setenv("PATH", f"{bin_}:/usr/bin:/bin")
    a = tmp_path / "mzLab.app"
    for f, text in {"MacOS/mzlab": "x86_64 one\narm64 two\n", "Resources/web.pack": "page", "Info.plist": "plist"}.items():
        (a / "Contents" / f).parent.mkdir(parents=True, exist_ok=True)
        (a / "Contents" / f).write_text(text)
    (a / "Contents/MacOS/mzlab").chmod(0o755)
    return a


@pytest.mark.skipif(sys.platform == "win32", reason="shell scripts stand for the tools of macOS")
def test_each_update_has_the_program_of_its_processor_and_the_rest_of_the_app(app, tmp_path):
    assert m.main([str(app), str(tmp_path)]) == 0
    for name, program in {"aarch64": b"arm64 two\n", "x86_64": b"x86_64 one\n"}.items():
        with tarfile.open(tmp_path / f"mzLab-{name}.app.tar.gz") as t:
            files = {i.name: t.extractfile(i).read() for i in t if i.isfile()}
            assert t.getmember("mzLab.app/Contents/MacOS/mzlab").mode & 0o111 and {i.uid for i in t} == {0}
        assert files == {"mzLab.app/Contents/MacOS/mzlab": program, "mzLab.app/Contents/Resources/web.pack": b"page", "mzLab.app/Contents/Info.plist": b"plist"}
    # the app of the .dmg keeps both
    assert (app / "Contents/MacOS/mzlab").read_text().count("\n") == 2


@pytest.mark.skipif(sys.platform == "win32", reason="shell scripts stand for the tools of macOS")
def test_a_link_stops_it_because_the_app_would_refuse_the_update(app, tmp_path):
    (app / "Contents/link").symlink_to("Info.plist")
    with pytest.raises(ValueError, match="neither a folder nor a file"):
        m.main([str(app), str(tmp_path)])
