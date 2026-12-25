"""The packages of e2e_selfupdate.py that do not update in place: the `.deb` (a package of the system, with the password asked by `pkexec`), the Windows portable
zip and the Mac disk image, whose app goes to the Applications folder; and the update that starts from the last published version."""
import hashlib
import json
import os
import platform
import shutil
import subprocess
import sys
import zipfile
from pathlib import Path

import e2e_selfupdate as e2e
from e2e_selfupdate import MAC, MARK, WIN, Linux, Mac, Windows, rust_program, start, until

SUDO = [] if WIN or os.geteuid() == 0 else ["sudo"]
STARTS = 15                # of the published version in one case, before the check says that it does not work


class Deb(Linux):
    platforms = ["linux-x86_64-deb"]
    cases = ["refused", "good", "broken"]
    installs = True

    def __init__(self, package: Path, tmp: Path):
        self.package, self.tmp = package, tmp
        subprocess.run([*SUDO, "apt-get", "install", "-y", "-qq", "--reinstall", "--allow-downgrades", str(package)], check=True, stdout=subprocess.DEVNULL)
        self.unit = self.program = Path("/usr/bin/mzlab")
        self.first = self.unit.read_bytes()
        self.home = tmp / "home"
        self.state = self.home / "data" / e2e.IDENT / "selfupdate"
        # nobody can type a password on a runner: this `pkexec` answers for the user, yes or no
        fake = tmp / "bin" / "pkexec"
        fake.parent.mkdir()
        fake.write_text(f'#!/bin/sh\n[ -e "{tmp}/refuse" ] && exit 126\nexec {" ".join(SUDO)} "$@"\n')
        fake.chmod(0o755)

    def env(self) -> dict:
        return super().env() | {"PATH": f"{self.tmp}/bin:{os.environ['PATH']}"}

    def payload(self, pub: Path, broken: bool) -> Path:
        root, out = self.tmp / "deb", pub / "mzlab-new.deb"
        subprocess.run(["dpkg-deb", "-R", str(self.package), str(root)], check=True)
        exe, control = root / "usr/bin/mzlab", root / "DEBIAN/control"
        if broken:
            shutil.copy2(shutil.which("false"), exe)
        else:
            with open(exe, "ab") as f:
                f.write(MARK)
        control.write_text("".join(f"Version: {e2e.VERSION}\n" if line.startswith("Version:") else line for line in control.read_text().splitlines(True)))
        subprocess.run(["dpkg-deb", "-Znone", "--root-owner-group", "-b", str(root), str(out)], check=True, stdout=subprocess.DEVNULL)
        return out

    def intact(self) -> bool:
        return self.unit.read_bytes() == self.first

    def remove(self) -> None:
        name = subprocess.run(["dpkg-deb", "-f", str(self.package), "Package"], capture_output=True, text=True, check=True).stdout.strip()
        subprocess.run([*SUDO, "apt-get", "purge", "-y", "-qq", name], check=False, stdout=subprocess.DEVNULL)


class Portable(Windows):
    """The zip unpacked in a folder, as on a stick: data, copy and new program stay beside the program."""
    platforms = ["windows-x86_64-portable"]
    cases = ["good", "broken", "alone", "builds"]
    installs = False

    def __init__(self, package: Path, tmp: Path):
        self.package, self.tmp = package, tmp
        self.close()
        zipfile.ZipFile(package).extractall(tmp / "stick")
        self.unit = self.program = tmp / "stick" / "mzLab" / "mzlab.exe"
        with open(self.unit, "ab") as f:
            f.write(MARK)
        self.first = self.unit.read_bytes()
        self.state = self.unit.parent / "data" / "selfupdate"

    def payload(self, pub: Path, broken: bool) -> Path:
        out = pub / "mzlab-new.zip"
        if not broken:
            shutil.copy2(self.package, out)
            return out
        with zipfile.ZipFile(out, "w") as z:
            z.write(rust_program(self.tmp, "std::process::exit(1);"), "mzLab/mzlab.exe")
            z.writestr("mzLab/portable", "")
        return out

    def remove(self) -> None:
        pass


class DiskImage(Mac):
    """The app started inside the open `.dmg`: it cannot be written, so the new version goes to the Applications folder."""
    cases = ["good", "broken"]
    installs = True

    def __init__(self, package: Path, tmp: Path):
        arch = {"arm64": "aarch64"}.get(platform.machine(), platform.machine())
        self.package = next(package.parents[1].glob(f"macos/*-{arch}.app.tar.gz"))      # what the updater downloads: the image holds both processors
        self.volume = tmp / "volume"
        self.volume.mkdir()
        subprocess.run(["hdiutil", "attach", str(package), "-mountpoint", str(self.volume), "-nobrowse", "-quiet"], check=True)
        inside = next(self.volume.glob("*.app"))
        self.source = next((inside / "Contents" / "MacOS").iterdir())
        self.first = self.source.read_bytes()
        self.unit = Path("/Applications") / inside.name
        if self.unit.exists():
            raise SystemExit(f"{self.unit} is already there: this check would replace it")
        self.home = tmp / "home"
        self.state = self.home / "Library" / "Application Support" / e2e.IDENT / "selfupdate"

    @property
    def program(self) -> Path:
        """From the disk image the first time, then the installed one."""
        there = self.unit / "Contents" / "MacOS" / self.source.name
        return there if there.exists() else self.source

    def remove(self) -> None:
        shutil.rmtree(self.unit, ignore_errors=True)
        subprocess.run(["hdiutil", "detach", str(self.volume), "-force", "-quiet"], check=False)


def host_of(package: Path):
    kinds = {".deb": Deb, ".zip": Portable, ".dmg": DiskImage, ".AppImage": Linux, ".exe": Windows, ".gz": Mac}
    if package.suffix not in kinds:
        raise SystemExit(f"{package}: not a package of the app")
    return kinds[package.suffix]


# The click of the user, inside the page of this build: the published program has no driver
CLICK = """
;setInterval(() => { const b = document.querySelector("#relbox button") || document.querySelector("#updchip"); if (b && !b.disabled) b.click(); }, 1000);
"""


def site_with_click(tmp: Path) -> Path:
    """A copy of the site with `CLICK` in it, signed as the published one."""
    site = Path(shutil.copytree(Path(__file__).resolve().parents[3] / "site", tmp / "site"))
    name, manifest = "static/aggiorna-app.js", site / "static" / "manifest.json"
    with open(site / name, "a", encoding="utf-8", newline="\n") as f:
        f.write(CLICK)
    body, doc = (site / name).read_bytes(), json.loads(manifest.read_text(encoding="utf-8"))
    doc["files"][name] = {"sha256": hashlib.sha256(body).hexdigest(), "size": len(body)}
    manifest.write_text(json.dumps(doc), encoding="utf-8")
    subprocess.run(["cargo", "tauri", "signer", "sign", str(manifest)], check=True, stdout=subprocess.DEVNULL)
    return site


def unasked(env: dict) -> None:
    """After a start that ended badly macOS can ask at the next one whether to open the windows again, and the app waits for the answer for ever."""
    for e in (env, None):
        subprocess.run(["defaults", "write", e2e.IDENT, "ApplePersistenceIgnoreState", "-bool", "YES"], env=e, check=True, timeout=60)


def from_release(app, answers: Path, env: dict, timeout: float) -> list[str]:
    """The last published version with the page of this build in it, as a user has after the update of the pages: the page finds the new version and downloads
    it, a click installs it, the new version opens and the settings and the last session are still there."""
    from e2e_smoke import launch, serve
    log, left, report = app.state / "watch.log", e2e.Left(app, answers.parent), answers.parent / "report.json"
    # Windows has one data folder for all the cases: the mark of the build before makes the published version put the new page aside, as after a downgrade
    (left.data / "web.base").unlink(missing_ok=True)
    srv, base = serve(site_with_click(answers.parent))
    # the page arrives in a run that finds no new version: the click belongs to the next one
    pages = env | {"MZLAB_SELFUPDATE_TEST_ENDPOINT": "http://127.0.0.1:9/latest.json", "MZLAB_SMOKE": str(report), "MZLAB_SMOKE_TIMEOUT": str(int(timeout)), "MZLAB_SMOKE_WEB": base}
    try:
        # the published version can end by itself at the start on a Mac, on an Intel one often (APP-MAC-ABORT, fixed since)
        if MAC:
            unasked(env)
        for _ in range(STARTS):
            code, tail = launch(app.program, [left.file], pages, timeout + 60)
            if report.exists():
                break
    finally:
        srv.shutdown()
    # with the page in place, an earlier release that hangs while it closes on a Mac was ended by `launch` (code None): see below
    took = json.loads(e2e._read(report) or "{}").get("ok") is True and (code == 0 or (MAC and code is None))
    if not took:
        return [f"release: the published version did not take the page of this build: {e2e._read(report)[:600]} {tail[-600:]}"]
    # the page has just worked: without this, starts of the published version that end by themselves count against it and put the page of that version back
    (left.data / "trial.json").unlink(missing_ok=True)
    for _ in range(STARTS):
        if MAC:
            app.close()               # `front` asks the system by name: when the version has just ended, that starts another copy, and the next start hands over to it
        first = start(app, env)
        if MAC:
            app.front(first)          # the page of a covered window can stand still, and with it the click
        until(lambda: " over " in e2e._read(log) or first.poll() is not None, timeout)
        if " over " in e2e._read(log) or first.poll() is None:
            break
    if " over " not in e2e._read(log):
        return [f"release: nothing was installed (exit code {first.poll()}); downloaded: {any((app.state / 'pending').glob('*.bin'))}; "
                f"page of this build put aside: {(left.data / 'web.bad').is_dir()}"]
    e2e.nothing_newer(answers)
    if MAC:
        try:
            first.wait(60)
        except subprocess.TimeoutExpired:
            # known in an earlier release on a Mac: the app that closes can wait for itself for ever (APP-MAC-QUIT, fixed since); a user ends it
            print("release: the published version did not close by itself", file=sys.stderr)
            app.end([first.pid])
    return e2e.watched(app, "release", log, env, timeout + e2e.LIMIT + 30) + left.check()
