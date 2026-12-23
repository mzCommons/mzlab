"""Self-update of the REAL app on Linux (AppImage), macOS (`.app`) and Windows (NSIS installer): the app installs a new version of itself from a local
latest.json. No WebDriver (none reaches the window of macOS): the app itself does what a click does (src/selfupdate_try.rs) and writes its answers.
«Install and relaunch»:
  forged   the new version is signed with another key: refused, nothing changes
  good     the new version starts, its engine boots, the watcher keeps it
  broken   the new version never confirms (Linux, macOS: exits at once; Windows: hangs): the watcher puts the previous version back and starts it
Install at close, with the background download kept:
  close    the window closes, the new version is in place and nothing opens it; the user starts it and the guard keeps it
  dies     as `close`, but the new version is ended before its engine is up: the guard puts the previous version back and starts it
Old and new differ by a mark in the program, so every case knows which of the two is installed. The signature is made with the key of the build
(TAURI_SIGNING_PRIVATE_KEY and its password), so the app's compiled public key checks it.

    python3 crates/mzlab-desktop/tests/e2e_selfupdate.py --package PATH [--case NAME ...] [--here]

PATH: the `.AppImage`, the `.app.tar.gz` or the NSIS `.exe` of a build with `createUpdaterArtifacts` and that key. Needs `cargo tauri` (signer), on Linux
xvfb-run, on Windows rustc and the makensis of the Tauri bundler. On Windows it installs and removes mzLab: outside CI only with --here.
Exit 0 ok, 1 failed, 2 cannot run."""
import argparse
import http.server
import io
import json
import os
import re
import shutil
import subprocess
import sys
import tarfile
import tempfile
import threading
import time
from pathlib import Path

VERSION = "99.0.0"
IDENT = "io.github.freeesta.mzlab"
WIN, MAC = sys.platform == "win32", sys.platform == "darwin"
CASES = ["forged", "good", "broken", "close", "dies"]
MARK = b"mzlab-e2e-mark"          # after the end of the AppImage or of the .exe, where the system does not look
MARK_FILE = "Contents/Resources/e2e-mark"
LIMIT = 180                       # src/selfupdate.rs: how long a new version has to confirm


def sign(path: Path, other: bool = False) -> str:
    """The updater signature of `path` bound to VERSION, made with the build key (the signer reads it from the environment) or, `other`,
    with a key made here."""
    env = dict(os.environ)
    if other:
        key = path.parent / "other.key"
        subprocess.run(["cargo", "tauri", "signer", "generate", "--ci", "-p", "x", "-w", str(key)], check=True, stdout=subprocess.DEVNULL)
        env.update(TAURI_SIGNING_PRIVATE_KEY=key.read_text(), TAURI_SIGNING_PRIVATE_KEY_PASSWORD="x")
        key.unlink()
    subprocess.run(["cargo", "tauri", "signer", "sign", "--app-version", VERSION, str(path)], check=True, stdout=subprocess.DEVNULL, env=env)
    return path.with_name(path.name + ".sig").read_text().strip()


def serve(root: Path) -> tuple[http.server.ThreadingHTTPServer, int]:
    class Quiet(http.server.SimpleHTTPRequestHandler):
        def __init__(self, *a, **k):
            super().__init__(*a, directory=str(root), **k)

        def log_message(self, *a):
            pass
    srv = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Quiet)
    threading.Thread(target=srv.serve_forever, daemon=True).start()
    return srv, srv.server_address[1]


def _read(p: Path) -> str:
    try:
        return p.read_text(encoding="utf-8")
    except OSError:
        return ""


class Linux:
    platforms = ["linux-x86_64"]

    def __init__(self, package: Path, tmp: Path):
        self.package = package
        self.unit = self.program = tmp / "apps" / "mzlab.AppImage"
        self.unit.parent.mkdir()
        shutil.copy2(package, self.unit)
        self.home = tmp / "home"
        self.state = self.home / "data" / IDENT / "selfupdate"

    def env(self) -> dict:
        h = self.home
        return dict(os.environ, HOME=str(h), XDG_DATA_HOME=str(h / "data"), XDG_CACHE_HOME=str(h / "cache"), XDG_CONFIG_HOME=str(h / "config"),
                    APPIMAGE_EXTRACT_AND_RUN="1")

    def payload(self, pub: Path, broken: bool) -> Path:
        out = pub / "mzlab-new.AppImage"
        if broken:
            shutil.copy2(shutil.which("false"), out)
        else:
            shutil.copy2(self.package, out)
            with open(out, "ab") as f:
                f.write(MARK)
        return out

    def new(self) -> bool:
        return self.unit.read_bytes().endswith(MARK)

    def intact(self) -> bool:
        return self.unit.read_bytes() == self.package.read_bytes()

    @staticmethod
    def processes() -> list[tuple[int, str]]:
        """(pid, command line) of every mzLab: the app, a watcher or a guard."""
        out = subprocess.run(["ps", "-axww", "-o", "pid=,command="], capture_output=True, text=True, check=True).stdout
        rows = (line.strip().split(None, 1) for line in out.splitlines())
        return [(int(r[0]), r[1]) for r in rows if len(r) == 2 and re.search(r"^(\S*/)?(mzlab(\.AppImage|-new\.AppImage)?)(\s|$)", r[1])]

    def running(self) -> list[int]:
        """The app itself, without the old copy that watches."""
        return [pid for pid, cmd in self.processes() if "--selfupdate-" not in cmd]

    def end(self, pids: list[int]) -> None:
        for pid in pids:
            try:
                os.kill(pid, 9)
            except ProcessLookupError:
                pass

    def close(self) -> None:
        self.end([pid for pid, _ in self.processes()])


class Mac(Linux):
    platforms = ["darwin-aarch64", "darwin-x86_64"]

    def __init__(self, package: Path, tmp: Path):
        self.package = package
        apps = tmp / "apps"
        apps.mkdir()
        subprocess.run(["tar", "-xzf", str(package), "-C", str(apps)], check=True)
        self.unit = next(apps.glob("*.app"))
        self.program = next((self.unit / "Contents" / "MacOS").iterdir())
        self.first = self.program.read_bytes()
        self.home = tmp / "home"
        self.state = self.home / "Library" / "Application Support" / IDENT / "selfupdate"

    def env(self) -> dict:
        return dict(os.environ, HOME=str(self.home))

    def payload(self, pub: Path, broken: bool) -> Path:
        """The same archive with the mark, or with a program that exits at once."""
        out = pub / "mzlab-new.app.tar.gz"
        exe = self.program.relative_to(self.unit.parent).as_posix()
        with tarfile.open(self.package) as src, tarfile.open(out, "w:gz", compresslevel=1) as dst:
            for m in src.getmembers():
                data = src.extractfile(m) if m.isfile() else None
                if broken and m.name.removeprefix("./") == exe:
                    body = b"#!/bin/sh\nexit 1\n"
                    m.size, data = len(body), io.BytesIO(body)
                dst.addfile(m, data)
            m = tarfile.TarInfo(f"{self.unit.name}/{MARK_FILE}")
            m.size = len(MARK)
            dst.addfile(m, io.BytesIO(MARK))
        return out

    def new(self) -> bool:
        return (self.unit / MARK_FILE).exists()

    def intact(self) -> bool:
        return not self.new() and self.program.read_bytes() == self.first


class Windows:
    platforms = ["windows-x86_64", "windows-aarch64"]

    def __init__(self, package: Path, tmp: Path):
        self.package, self.tmp = package, tmp
        self.close()
        subprocess.run([str(package), "/S"], check=True, timeout=300)
        self.unit = self.program = Path(os.environ["LOCALAPPDATA"]) / "mzLab" / "mzlab.exe"
        with open(self.unit, "ab") as f:          # here the OLD one carries the mark: the installer brings a program without it
            f.write(MARK)
        self.first = self.unit.read_bytes()
        self.state = Path(os.environ["APPDATA"]) / IDENT / "selfupdate"
        shutil.rmtree(self.state, ignore_errors=True)

    def env(self) -> dict:
        return dict(os.environ)

    def payload(self, pub: Path, broken: bool) -> Path:
        out = pub / "mzlab-new-setup.exe"
        if not broken:
            shutil.copy2(self.package, out)
            return out
        # an installer whose program hangs without a window, started by it as the real one does
        src, exe, nsi = self.tmp / "hang.rs", self.tmp / "hang.exe", self.tmp / "hang.nsi"
        src.write_text("fn main() { std::thread::sleep(std::time::Duration::from_secs(900)); }")
        subprocess.run(["rustc", "-o", str(exe), str(src)], check=True)
        nsi.write_text(f'''Unicode true
Name "mzLab"
OutFile "{out}"
RequestExecutionLevel user
SilentInstall silent
Section
  Sleep 3000
  SetOutPath "{self.unit.parent}"
  File "/oname=mzlab.exe" "{exe}"
  Exec '"{self.unit}"'
SectionEnd
''', encoding="utf-8")
        make = next((Path(os.environ["LOCALAPPDATA"]) / "tauri").rglob("makensis.exe"))
        subprocess.run([str(make), "/V2", str(nsi)], check=True)
        return out

    def new(self) -> bool:
        try:
            return not self.unit.read_bytes().endswith(MARK)
        except OSError:          # the installer is writing it
            return False

    def intact(self) -> bool:
        return self.unit.read_bytes() == self.first

    def running(self) -> list[int]:
        out = subprocess.run(["tasklist", "/FI", "IMAGENAME eq mzlab.exe", "/NH", "/FO", "CSV"], capture_output=True, text=True, check=True).stdout
        return [int(line.split('","')[1]) for line in out.splitlines() if line.startswith('"mzlab.exe"')]

    def end(self, pids: list[int]) -> None:
        for pid in pids:
            subprocess.run(["taskkill", "/F", "/PID", str(pid)], capture_output=True, check=False)

    def close(self) -> None:
        for name in ("mzlab.exe", "mzlab-prev.exe", "mzlab-new-setup.exe"):
            subprocess.run(["taskkill", "/F", "/T", "/IM", name], capture_output=True, check=False)


def until(what, limit: float, step: float = 0.5) -> bool:
    end = time.monotonic() + limit
    while time.monotonic() < end:
        if what():
            return True
        time.sleep(step)
    return bool(what())


def start(app, env: dict) -> subprocess.Popen:
    p = subprocess.Popen([str(app.program)], env=env, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    # as the desktop does with a program it started: without it the ended app stays as a zombie, which `kill -0` of the guard takes for a running one
    threading.Thread(target=p.wait, daemon=True).start()
    return p


def watched(app, kind: str, log: Path, env: dict, limit: float) -> list[str]:
    """The end of a trial, from the log of the watcher or guard, and what it must leave."""
    kept = kind in ("good", "close")
    want = ": kept" if kept else "restored and started"
    if not until(lambda: want in _read(log), limit):
        return [f"{kind}: the watch did not finish ({want!r} missing)"]
    fails = []
    if not until(lambda: not (app.state / "trial.json").exists(), 5):
        fails.append(f"{kind}: trial.json left behind")
    if kept:
        if not app.new():
            fails.append(f"{kind}: the new version is not in place")
        if (app.state / "rolled.json").exists():
            fails.append(f"{kind}: rolled.json after a good start")
    else:
        rolled = json.loads(_read(app.state / "rolled.json") or "{}")
        if not app.intact():
            fails.append(f"{kind}: the previous version was not put back")
        if rolled.get("version") != VERSION:
            fails.append(f"{kind}: rolled.json {rolled}")
    time.sleep(3)
    if not app.running():
        fails.append(f"{kind}: the app is not running at the end")
    # the copy of the old version goes now or, where the watcher still runs from it, at the next start
    gone = lambda: not (app.state / "prev").exists()  # noqa: E731
    if not until(gone, 5):
        app.end(app.running())
        time.sleep(3)
        start(app, env)
        if not until(gone, 60):
            fails.append(f"{kind}: the copy of the old version stays on the disk")
    return fails


def drive(app, kind: str, answers: Path, env: dict, timeout: float) -> list[str]:
    log = app.state / "watch.log"
    first = start(app, env)
    lines = lambda: _read(answers).splitlines()  # noqa: E731
    if not until(lambda: len(lines()) >= 1, timeout):
        return [f"{kind}: the app wrote no answer (exit code {first.poll()})"]
    r = json.loads(lines()[0])
    if r.get("status") != "newer" or r.get("version") != VERSION:
        return [f"{kind}: selfupdate_check answered {r}"]
    if kind == "forged":
        if not until(lambda: len(lines()) >= 2, timeout):
            return ["forged: no answer to the install"]
        r = json.loads(lines()[1])
        print(f"forged: {r}", file=sys.stderr)
        fails = [] if r.get("status") == "error" and "signature" in r.get("detail", "").lower() else [f"forged: install answered {r}"]
        if not app.intact() or (app.state / "trial.json").exists() or (app.state / "prev").exists():
            fails.append("forged: something changed")
        return fails
    if kind in ("good", "broken"):
        return watched(app, kind, log, env, timeout + LIMIT + 30)
    # the install at close
    try:
        first.wait(timeout)
    except subprocess.TimeoutExpired:
        return [f"{kind}: the app did not close; answers {lines()}"]
    if not until(app.new, 120):
        return [f"{kind}: nothing was installed at close; answers {lines()}"]
    time.sleep(10)          # the Windows installer goes on after the program is written
    fails = [f"{kind}: the app opened again after the user closed it"] if app.running() else []
    if fails:
        return fails
    if (app.state / "pending").exists() and any((app.state / "pending").iterdir()):
        fails.append(f"{kind}: the installed download is still kept")
    start(app, env)
    if kind == "dies":
        if not until(lambda: "guard started" in _read(log), timeout, 0.05):
            return fails + ["dies: no guard for the new version"]
        app.end(app.running())
    return fails + watched(app, kind, log, env, timeout)


def case(host, kind: str, package: Path, timeout: float) -> list[str]:
    # the webview's helper processes can still hold files when the folder goes (Windows)
    with tempfile.TemporaryDirectory(prefix=f"mzlab-selfupdate-{kind}-", ignore_cleanup_errors=True) as t:
        tmp = Path(t).resolve()
        app = host(package, tmp)
        pub = tmp / "pub"
        pub.mkdir()
        payload = app.payload(pub, kind == "broken")
        srv, port = serve(pub)
        entry = {"url": f"http://127.0.0.1:{port}/{payload.name}", "signature": sign(payload, kind == "forged")}
        (pub / "latest.json").write_text(json.dumps({"version": VERSION, "notes": "test", "platforms": {p: entry for p in app.platforms}}))
        answers = tmp / "answers.txt"
        env = app.env() | {"MZLAB_SELFUPDATE_TEST_ENDPOINT": f"http://127.0.0.1:{port}/latest.json", "MZLAB_SELFUPDATE_TEST_RUN": str(answers),
                           "MZLAB_SELFUPDATE_TEST_ACT": "close" if kind in ("close", "dies") else "install"}
        t0 = time.monotonic()
        try:
            return drive(app, kind, answers, env, timeout)
        finally:
            print(f"{kind}: {time.monotonic() - t0:.1f} s\n{_read(app.state / 'watch.log')}", file=sys.stderr)
            app.close()
            srv.shutdown()


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--package", required=True, type=Path)
    ap.add_argument("--case", choices=CASES, action="append", help="only this case (can be repeated; default: all)")
    ap.add_argument("--timeout", type=float, default=180)
    ap.add_argument("--here", action="store_true", help="really install on this computer, outside CI (Windows)")
    a = ap.parse_args()
    if WIN and not (os.environ.get("GITHUB_ACTIONS") or a.here):
        print("this installs and removes mzLab on this computer: add --here to do it outside CI", file=sys.stderr)
        return 2
    missing = [] if a.package.is_file() else [str(a.package)]
    missing += [] if os.environ.get("TAURI_SIGNING_PRIVATE_KEY") else ["TAURI_SIGNING_PRIVATE_KEY"]
    if missing:
        print(f"not found or not set: {', '.join(missing)} (see the module docstring)", file=sys.stderr)
        return 2
    if sys.platform.startswith("linux") and not os.environ.get("DISPLAY"):
        os.execvp("xvfb-run", ["xvfb-run", "-a", "-s", "-screen 0 1500x1000x24", sys.executable, __file__, *sys.argv[1:]])
    host = Windows if WIN else Mac if MAC else Linux
    fails = []
    for k in a.case or CASES:
        fails += case(host, k, a.package.resolve(), a.timeout)
    if WIN:
        folder = Path(os.environ["LOCALAPPDATA"]) / "mzLab"
        subprocess.run([str(folder / "uninstall.exe"), "/S", f"_?={folder}"], check=False, timeout=300)
    for f in fails:
        print(f"FAIL: {f}", file=sys.stderr)
    print("app self-update: " + ("FAILED" if fails else "ok"))
    return 1 if fails else 0


if __name__ == "__main__":
    raise SystemExit(main())
