"""tools/deb_xz.py: the .deb of the desktop app keeps every byte of its tar, dpkg reads it, and desktop.yml packs it before the signature."""
import gzip
import io
import lzma
import pathlib
import shutil
import subprocess
import sys
import tarfile

import pytest

ROOT = pathlib.Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools"))
import deb_xz  # noqa: E402

WORKFLOW = (ROOT / ".github/workflows/desktop.yml").read_text()


def tar(files: dict[str, tuple[bytes, int]]) -> bytes:
    out = io.BytesIO()
    with tarfile.open(fileobj=out, mode="w") as t:
        for name, (body, mode) in files.items():
            i = tarfile.TarInfo(name)
            i.size, i.mode, i.uname, i.gname = len(body), mode, "root", "root"
            t.addfile(i, io.BytesIO(body))
    return out.getvalue()


def package(data: bytes) -> bytes:
    control = tar({"./control": (b"Package: demo\nVersion: 1\nArchitecture: amd64\nMaintainer: demo\nDescription: demo\n", 0o644)})
    out = b"!<arch>\n"
    for name, body in ((b"debian-binary", b"2.0\n"), (b"control.tar.gz", gzip.compress(control, mtime=0)), (b"data.tar.gz", gzip.compress(data, mtime=0))):
        out += name.ljust(16) + b"0".ljust(12) + b"0".ljust(6) * 2 + b"100644".ljust(8) + str(len(body)).encode().ljust(10) + b"`\n" + body + b"\n" * (len(body) % 2)
    return out


PROGRAM = bytes(range(256)) * 400
DATA = tar({"./usr/bin/one": (PROGRAM, 0o755), "./usr/share/two.txt": (b"text\n", 0o644)})


def test_same_tar_and_same_other_members():
    old, new = deb_xz.members(package(DATA)), deb_xz.members(deb_xz.repack(package(DATA)))
    assert new[:2] == old[:2]
    assert new[2][0].startswith(b"data.tar.xz ") and lzma.decompress(new[2][1]) == DATA


def test_a_packed_package_stays_as_it_is():
    once = deb_xz.repack(package(DATA))
    assert deb_xz.repack(once) == once


@pytest.mark.parametrize("bad", [b"PK\x03\x04", package(DATA)[:-40], package(DATA) + b"x" * 60], ids=["not a package", "cut", "damaged member"])
def test_a_damaged_package_is_refused(bad):
    with pytest.raises(ValueError):
        deb_xz.repack(bad)


def test_dpkg_reads_it(tmp_path):
    if not shutil.which("dpkg-deb"):
        assert sys.platform != "linux", "dpkg-deb is part of the Linux runner"
        return
    f = tmp_path / "demo.deb"
    f.write_bytes(package(DATA))
    assert deb_xz.main([str(f)]) == 0
    subprocess.run(["dpkg-deb", "-x", f, tmp_path / "out"], check=True)
    one = tmp_path / "out/usr/bin/one"
    assert one.read_bytes() == PROGRAM and one.stat().st_mode & 0o777 == 0o755


def test_the_workflow_packs_before_it_signs():
    pack, sign = WORKFLOW.index("tools/deb_xz.py target/desktop/bundle/deb/"), WORKFLOW.index("cargo tauri signer sign")
    assert WORKFLOW.index("cargo tauri build") < pack < WORKFLOW.index("dpkg-deb -x") < sign
