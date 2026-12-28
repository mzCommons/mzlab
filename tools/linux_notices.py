#!/usr/bin/env python3
"""The licence texts of the system libraries inside the Linux AppImage (desktop.yml, before and after the build of the installers).
linuxdeploy copies the libraries of the runner (GTK, WebKitGTK, GLib...) and most of their Debian `copyright` files, but it misses some,
not the same ones on every system, and never the common licence texts those files refer to. LGPL, BSD and MIT ask for both.

    python3 tools/linux_notices.py --stage DIR --config OUT.json    # copies the texts to DIR, writes the Tauri config that puts them in the AppImage
    python3 tools/linux_notices.py --check APPDIR                   # exit 1 when a library of APPDIR comes from a package without its copyright file

Runs on the machine that builds the package: it reads dpkg and /usr/share. Exit codes: 0 ok, 1 a text is missing, 2 usage."""
import argparse, json, re, shutil, subprocess, sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SHARE = Path("/usr/share")
# what the app links or loads: the texts of these packages and of everything they depend on are staged; --check names a library outside them
ROOTS = ("libwebkit2gtk-4.1-0", "libgtk-3-0", "librsvg2-common", "dconf-gsettings-backend", "glib-networking")
OWN = {"copyright": "LICENSE", "THIRD-PARTY-LICENSES.md": "docs/licenses/THIRD-PARTY-LICENSES.md", "THIRD-PARTY-NOTICES.txt": "docs/licenses/THIRD-PARTY-NOTICES.txt"}


def closure(rows: str) -> list[str]:
    """ROOTS and every installed package they need, from lines `name|provides|depends` (the answer of dpkg-query). A name can be virtual (`libgtk-3-0` on newer systems)."""
    real: dict[str, str] = {}
    needs: dict[str, list[str]] = {}
    names = lambda text: [re.split(r"[\s:(]", n.strip())[0] for n in re.split(r"[,|]", text) if n.strip()]
    for line in rows.splitlines():
        name, provides, depends = line.split("|", 2)
        real[name] = name
        needs[name] = names(depends)
        for v in names(provides):
            real.setdefault(v, name)
    seen: set[str] = set()
    todo = list(ROOTS)
    while todo:
        pkg = real.get(todo.pop())
        if pkg and pkg not in seen:
            seen.add(pkg)
            todo += needs[pkg]
    return sorted(seen)


def installed() -> str:
    return subprocess.run(["dpkg-query", "-W", "-f", "${Package}|${Provides}|${Depends}, ${Pre-Depends}\\n"], capture_output=True, text=True, check=True).stdout


def stage(out: Path, packages: list[str], share: Path = SHARE) -> list[str]:
    """Fills `out/doc` and `out/common-licenses` with real files (no links); returns what this machine does not have."""
    shutil.rmtree(out, ignore_errors=True)
    lost = []
    for name, src in OWN.items():
        (out / "doc/mz-lab").mkdir(parents=True, exist_ok=True)
        shutil.copyfile(ROOT / src, out / "doc/mz-lab" / name)
    for pkg in packages:
        src = share / "doc" / pkg / "copyright"
        if not src.is_file():
            lost.append(pkg)
            continue
        (out / "doc" / pkg).mkdir()
        shutil.copyfile(src, out / "doc" / pkg / "copyright")
    (out / "common-licenses").mkdir()
    for f in sorted((share / "common-licenses").glob("*")):
        shutil.copyfile(f, out / "common-licenses" / f.name)       # `LGPL` is a link to the newest version: copied as a file
    return lost if any((out / "common-licenses").iterdir()) else [*lost, "common-licenses"]


def config(out: Path) -> dict:
    return {"bundle": {"linux": {"appimage": {"files": {f"/usr/share/{d}": str((out / d).resolve()) for d in ("doc", "common-licenses")}}}}}


def owners(names: set[str]) -> dict[str, set[str]]:
    """{file name: packages of this machine that own a file of that name under a lib folder}, from the lists of dpkg."""
    r = subprocess.run(["dpkg", "-S", *sorted(f"*/{n}" for n in names)], capture_output=True, text=True, check=False)     # exit 1 only says that some name has no owner
    out: dict[str, set[str]] = {}
    for line in r.stdout.splitlines():
        pkgs, _, path = line.rpartition(": ")
        if re.match(r"/(usr/)?lib/", path):
            out.setdefault(path.rsplit("/", 1)[1], set()).update(p.split(":")[0].strip() for p in pkgs.split(","))
    return out


def unlicensed(appdir: Path, find=owners) -> dict[str, list[str]]:
    """The libraries whose package has no copyright file in the AppImage. The `-dev` package of a link counts as its library. A library no package owns is ours or of Tauri."""
    usr = appdir / "usr"
    have = {p.parent.name for p in (usr / "share/doc").glob("*/copyright")}
    own = find({p.name for p in (usr / "lib").rglob("*.so*") if p.is_file()})
    return {n: sorted(o) for n, o in sorted(own.items()) if not o & have and not all(p.endswith("-dev") for p in o)}


def main(argv: list[str]) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--stage", type=Path)
    ap.add_argument("--config", type=Path)
    ap.add_argument("--check", type=Path)
    a = ap.parse_args(argv)
    if bool(a.stage) != bool(a.config) or bool(a.stage) == bool(a.check):
        ap.error("give --stage with --config, or --check")
    if a.check:
        bad = unlicensed(a.check)
        for name, pkgs in bad.items():
            print(f"::error::{name}: no copyright file of {' or '.join(pkgs)} in the AppImage; add a package that needs it to ROOTS in tools/linux_notices.py", file=sys.stderr)
        if not (a.check / "usr/share/common-licenses/LGPL-2.1").is_file():
            print("::error::the common licence texts are not in the AppImage", file=sys.stderr)
            return 1
        return 1 if bad else 0
    lost = stage(a.stage, closure(installed()))
    for pkg in lost:
        print(f"::error::{pkg}: no licence text on this machine", file=sys.stderr)
    a.config.write_text(json.dumps(config(a.stage)), encoding="utf-8")
    return 1 if lost else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
