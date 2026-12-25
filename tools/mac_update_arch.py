#!/usr/bin/env python3
"""The updates of the Mac app, one for each processor: `python3 tools/mac_update_arch.py mzLab.app OUT` (desktop.yml, after the bundle, before the signatures).
Writes OUT/mzLab-aarch64.app.tar.gz and OUT/mzLab-x86_64.app.tar.gz: the same app with one of the two programs of the universal file, so an update is about
40 % smaller. The .dmg stays universal. Each program has its own code signature inside, which covers the rest of the bundle: it is checked, not made again.
macOS only (`lipo`, `codesign`); stdlib only."""
import gzip
import subprocess
import sys
import tarfile
import tempfile
from pathlib import Path

ARCH = {"aarch64": "arm64", "x86_64": "x86_64"}      # the name in latest.json: the name for Apple


def plain(t: tarfile.TarInfo) -> tarfile.TarInfo:
    """The app takes folders and plain files only (selfupdate_swap.rs); who built it does not matter."""
    if not (t.isdir() or t.isfile()):
        raise ValueError(f"{t.name}: neither a folder nor a file")
    t.uid = t.gid = 0
    t.uname = t.gname = ""
    return t


def archive(app: Path, out: Path) -> None:
    with out.open("wb") as f, gzip.GzipFile("", "wb", 9, f, mtime=0) as z, tarfile.open(fileobj=z, mode="w", format=tarfile.GNU_FORMAT) as t:
        t.add(app, app.name, filter=plain)


def main(argv: list[str]) -> int:
    if len(argv) != 2:
        print("usage: mac_update_arch.py APP OUT", file=sys.stderr)
        return 2
    app, out = Path(argv[0]), Path(argv[1])
    program = f"Contents/MacOS/{next((app / 'Contents/MacOS').iterdir()).name}"
    for name, apple in ARCH.items():
        with tempfile.TemporaryDirectory() as t:
            one = Path(t) / app.name
            subprocess.run(["ditto", str(app), str(one)], check=True)
            subprocess.run(["lipo", str(app / program), "-thin", apple, "-output", str(one / program)], check=True)
            subprocess.run(["codesign", "--verify", "--deep", "--strict", str(one)], check=True)
            to = out / f"{app.stem}-{name}.app.tar.gz"
            archive(one, to)
            print(f"{to.name}: {to.stat().st_size} B")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
