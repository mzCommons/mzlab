"""Self-update of the REAL app, for every package of a release (the hosts beyond the AppImage, the `.app` and the Windows installer are in selfupdate_places.py): the app installs a new version of itself from a local
latest.json. No WebDriver (none reaches the window of macOS): the app itself does what a click does (src/selfupdate_try.rs) and writes its answers.
«Install and relaunch»:
  forged   the new version is signed with another key: refused, nothing changes
  good     the new version starts, its engine boots, the watcher keeps it
  broken   the new version never confirms (Linux, macOS: exits at once; Windows: hangs): the watcher puts the previous version back and starts it
Install at close, with the background download kept:
  close    the window closes, the new version is in place and nothing opens it; the user starts it and the guard keeps it
  dies     as `close`, but the new version is ended before its engine is up: the guard puts the previous version back and starts it
The page by itself, with no click:
  alone    no file is open: the app relaunches on the new version (needs the focus: on Linux openbox runs)
  builds   as `alone`, with «Test builds» on and the new version among the builds of main: no release is newer
  held     a file is open: no relaunch in 90 s; the system asks the app to quit, then as `close`; the settings and the files of the last session are still there afterwards
  release  the last PUBLISHED version, with the page of this build in it, takes the new one on a click (needs the owner's key)
Old and new differ by a mark in the program, so every case knows which of the two is installed. The signature is made with the key of the build
(TAURI_SIGNING_PRIVATE_KEY and its password), so the app's compiled public key checks it.

    python3 crates/mzlab-desktop/tests/e2e_selfupdate.py --package PATH [--package PATH ...] [--case NAME ...] [--here]

PATH: the `.AppImage`, `.app.tar.gz` or NSIS `.exe` of a build with `createUpdaterArtifacts` and that key; also its `.deb`, `.dmg` or portable `.zip`. Needs
`cargo tauri` (signer), on Linux xvfb-run and openbox, on Windows rustc and the makensis of the Tauri bundler. The Windows installer, the `.deb` and the
`.dmg` put mzLab on this computer and take it away: outside CI only with --here.
Exit 0 ok, 1 failed, 2 cannot run."""
import argparse
import faulthandler
import http.server
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import threading
import time
import traceback
from pathlib import Path

VERSION = "99.0.0"
BUILD = "99.0.1-main.203001020304"   # the number of a build of main (tools/note_app_main.py)
IDENT = "io.github.freeesta.mzlab"
WIN, MAC = sys.platform == "win32", sys.platform == "darwin"
AT_CLOSE = ("close", "dies", "held")                                   # nothing starts the new version: the user does
KEPT = ("good", "close", "alone", "builds", "held", "release")
OWNER = "UPDATER_MODE"             # set by desktop.yml: `owner` when the build has the key of the published versions
MARK = b"mzlab-e2e-mark"          # after the end of the AppImage or of the .exe, where the system does not look
MARK_FILE = "Contents/Resources/e2e-mark"
LIMIT = 180                       # src/selfupdate.rs: how long a new version has to confirm
STUCK = 1200                      # a case that takes longer hangs: the check ends with the line where it waits, before the limit of the step takes the log away too


def sign(path: Path, other: bool = False, version: str = VERSION) -> str:
    """The updater signature of `path` bound to `version`, made with the build key (the signer reads it from the environment) or, `other`,
    with a key made here."""
    env = dict(os.environ)
    if other:
        key = path.parent / "other.key"
        subprocess.run(["cargo", "tauri", "signer", "generate", "--ci", "-p", "x", "-w", str(key)], check=True, stdout=subprocess.DEVNULL)
        env.update(TAURI_SIGNING_PRIVATE_KEY=key.read_text(), TAURI_SIGNING_PRIVATE_KEY_PASSWORD="x")
        key.unlink()
    subprocess.run(["cargo", "tauri", "signer", "sign", "--app-version", version, str(path)], check=True, stdout=subprocess.DEVNULL, env=env)
    return path.with_name(path.name + ".sig").read_text().strip()


def unsealed(app: Path) -> str:
    """Why macOS would call a downloaded copy of this bundle damaged; empty when its signature covers every file."""
    r = subprocess.run(["codesign", "--verify", "--deep", "--strict", str(app)], capture_output=True, text=True, check=False)
    return (r.stderr or f"codesign: exit {r.returncode}").strip() if r.returncode else ""


def serve(root: Path) -> tuple[http.server.ThreadingHTTPServer, int]:
    class Quiet(http.server.SimpleHTTPRequestHandler):
        def __init__(self, *a, **k):
            super().__init__(*a, directory=str(root), **k)

        def log_message(self, *a):
            pass
    srv = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Quiet)
    srv.handle_error = lambda *_: None          # an app ended in the middle of a download
    threading.Thread(target=srv.serve_forever, daemon=True).start()
    return srv, srv.server_address[1]


def _read(p: Path) -> str:
    try:
        return p.read_text(encoding="utf-8")
    except OSError:
        return ""


class Linux:
    platforms = ["linux-x86_64"]
    cases = ["forged", "good", "broken", "close", "dies", "alone", "builds", "held", "release"]
    released = "appimage"             # the same package in a release (tools/note_release.py)
    installs = False                  # leaves this computer as it was

    def __init__(self, package: Path, tmp: Path):
        self.package = package
        self.unit = self.program = tmp / "apps" / "mzlab.AppImage"
        self.unit.parent.mkdir()
        shutil.copy2(package, self.unit)
        self.unit.chmod(0o755)          # the one downloaded from a release is not a program yet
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

    def quit(self) -> None:
        """What the close button does, asked by the system."""
        subprocess.run(["wmctrl", "-c", "mzLab"], check=True)

    def remove(self) -> None:
        """Takes away what the host installed on this computer."""


class Mac(Linux):
    platforms = ["darwin-aarch64", "darwin-x86_64"]
    released = "mac_update"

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
        """The same app with the mark, or with a program that exits at once, signed again as the build signs it."""
        out = pub / "mzlab-new.app.tar.gz"
        with tempfile.TemporaryDirectory() as t:
            subprocess.run(["tar", "-xzf", str(self.package), "-C", t], check=True)
            app = Path(t) / self.unit.name
            (app / MARK_FILE).write_bytes(MARK)
            if broken:
                (app / "Contents" / "MacOS" / self.program.name).write_bytes(b"#!/bin/sh\nexit 1\n")
            subprocess.run(["codesign", "--force", "--sign", "-", str(app)], check=True)
            subprocess.run(["tar", "-czf", str(out), "--options", "compression-level=1", "-C", t, app.name], check=True)
        return out

    def new(self) -> bool:
        return (self.unit / MARK_FILE).exists()

    def intact(self) -> bool:
        return not self.new() and self.program.read_bytes() == self.first

    def quit(self) -> None:
        subprocess.run(["osascript", "-e", f'tell application id "{IDENT}" to quit'], check=True, timeout=60)

    def unasked(self, env: dict) -> None:
        """After a start that ended badly macOS can ask at the next one whether to open the windows again, and the app waits for the answer for ever."""
        for e in (env, None):
            subprocess.run(["defaults", "write", IDENT, "ApplePersistenceIgnoreState", "-bool", "YES"], env=e, check=True, timeout=60)

    def front(self, first: subprocess.Popen) -> None:
        """A program started by another one can stay behind the Finder, and an app that nobody looks at does not relaunch by itself."""
        def info(*what: str) -> str:
            return subprocess.run(["lsappinfo", *what], capture_output=True, text=True, check=False, timeout=60).stdout.strip()

        def ahead() -> bool:
            if not info("find", f"bundleid={IDENT}"):          # not known to the system yet: asked now, it would start a second one
                return False
            subprocess.run(["osascript", "-e", f'tell application id "{IDENT}" to activate'], check=False, timeout=60)
            time.sleep(1)
            return IDENT in info("info", "-only", "bundleid", info("front"))
        if not until(lambda: first.poll() is not None or ahead(), 60):
            print(f"the window did not come to the front; there is {info('info', '-only', 'name', info('front'))}", file=sys.stderr)
            for pid in self.running():          # where it stands: a program that hangs, or a question of the system on the screen
                told = subprocess.run(["sample", str(pid), "1", "-mayDie"], capture_output=True, text=True, check=False, timeout=60).stdout
                print("\n".join(told[told.find("Call graph"):].splitlines()[:60]), file=sys.stderr)


class Windows:
    platforms = ["windows-x86_64", "windows-aarch64"]
    cases = Linux.cases
    released = "windows_arm" if "ARM" in os.environ.get("PROCESSOR_ARCHITECTURE", "").upper() else "windows"
    installs = True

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
        nsi, exe = self.tmp / "hang.nsi", rust_program(self.tmp, "std::thread::sleep(std::time::Duration::from_secs(900));")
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
            # no /T: it also ends every program whose dead parent had a number that Windows gave to the app again, the runner's own included
            subprocess.run(["taskkill", "/F", "/IM", name], capture_output=True, check=False)

    def quit(self) -> None:
        subprocess.run(["taskkill", "/IM", "mzlab.exe"], check=True, capture_output=True)      # without /F: the window is asked to close

    def remove(self) -> None:
        folder = self.unit.parent
        subprocess.run([str(folder / "uninstall.exe"), "/S", f"_?={folder}"], check=False, timeout=300)


def rust_program(tmp: Path, body: str) -> Path:
    src, exe = tmp / "stub.rs", tmp / "stub.exe"
    src.write_text("fn main() { %s }" % body)
    subprocess.run(["rustc", "-o", str(exe), str(src)], check=True)
    return exe


def until(what, limit: float, step: float = 0.5) -> bool:
    end = time.monotonic() + limit
    while time.monotonic() < end:
        if what():
            return True
        time.sleep(step)
    return bool(what())


def unlocked(program: Path) -> bool:
    """Windows: the installer can keep the new program open for a while after it is written, and starting it then fails (#7520)."""
    if sys.platform != "win32":
        return True
    try:
        with program.open("r+b"):
            return True
    except PermissionError:
        return False


def start(app, env: dict, *files: Path) -> subprocess.Popen:
    p = subprocess.Popen([str(app.program), *map(str, files)], env=env, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    # as the desktop does with a program it started: without it the ended app stays as a zombie, which `kill -0` of the guard takes for a running one
    threading.Thread(target=p.wait, daemon=True).start()
    return p


def watched(app, kind: str, log: Path, env: dict, limit: float) -> list[str]:
    """The end of a trial, from the log of the watcher or guard, and what it must leave."""
    kept = kind in KEPT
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
    if MAC and app.unit.exists() and (why := unsealed(app.unit)):
        fails.append(f"{kind}: the installed app is not whole for macOS: {why}")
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
    left = Left(app, answers.parent) if kind == "held" else None
    first = start(app, env, *([left.file] if left else []))
    lines = lambda: _read(answers).splitlines()  # noqa: E731
    if not until(lambda: len(lines()) >= 1, timeout):
        return [f"{kind}: the app wrote no answer (exit code {first.poll()})"]
    r = json.loads(lines()[0])
    if r.get("status") != "newer" or r.get("version") != (BUILD if kind == "builds" else VERSION):
        return [f"{kind}: selfupdate_check answered {r}"]
    if kind in ("forged", "refused"):
        if not until(lambda: len(lines()) >= 2, timeout):
            return [f"{kind}: no answer to the install"]
        r = json.loads(lines()[1])
        print(f"{kind}: {r}", file=sys.stderr)
        why = "signature" if kind == "forged" else "password"
        fails = [] if r.get("status") == "error" and why in r.get("detail", "").lower() else [f"{kind}: install answered {r}"]
        if not app.intact() or (app.state / "trial.json").exists() or (app.state / "prev").exists():
            fails.append(f"{kind}: something changed")
        return fails
    if kind not in AT_CLOSE:
        if MAC and kind in ("alone", "builds"):
            app.front(first)
        fails = watched(app, kind, log, env, timeout + LIMIT + 30)
        if kind in ("alone", "builds") and "relaunches by itself" not in _read(log):
            fails.append(f"{kind}: somebody else asked for the install")
        return fails
    if left:
        until(lambda: '"still open"' in _read(answers) or first.poll() is not None, timeout + 90)          # `held` itself waits 90 s
        if '"still open"' not in _read(answers) or first.poll() is not None:
            return [f"held: the app went away with a file open; answers {lines()}"]
        app.quit()
    return at_close(app, kind, first, answers, env, timeout) + (left.check() if left else [])


class Left:
    """What a user leaves in the app before an update: an answer in the settings and an open file."""

    def __init__(self, app, tmp: Path):
        sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "tools"))
        from e2e_smoke import write_lr
        self.file, self.data = tmp / "Before the update.mzML", app.state.parent
        write_lr(self.file)
        self.data.mkdir(parents=True, exist_ok=True)
        self.settings = self.data / "config.json"
        self.settings.write_text(json.dumps(json.loads(_read(self.settings) or "{}") | {"risposta": "mai"}), encoding="utf-8")

    def check(self) -> list[str]:
        fails = []
        if json.loads(_read(self.settings) or "{}").get("risposta") != "mai":
            fails.append("the settings of the old version were lost")
        paths = json.loads(_read(self.data / "sessione" / "last-session.json") or "{}").get("paths", [])
        if [Path(p).name for p in paths] != [self.file.name]:
            fails.append(f"«Reopen last session» would not offer the file of before the update: {paths}")
        return fails


def nothing_newer(answers: Path) -> None:
    """The program inside is the same build: without this it would find 99.0.0 again and, with no file open, relaunch in the middle of the check."""
    served = answers.parent / "pub" / "latest.json"
    served.write_text(json.dumps(json.loads(_read(served)) | {"version": "0.0.1"}))


def at_close(app, kind: str, first: subprocess.Popen, answers: Path, env: dict, timeout: float) -> list[str]:
    log, lines = app.state / "watch.log", lambda: _read(answers).splitlines()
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
    nothing_newer(answers)
    if not until(lambda: unlocked(app.program), 120):
        return fails + [f"{kind}: the installer still holds {app.program.name} after two minutes"]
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
        if kind == "release":          # the program of the published version, then this build as its update
            from installer_check import last_release
            app = host(last_release(tmp, host.released), tmp)
            app.package = package
        else:
            app = host(package, tmp)
        if kind == "refused":
            (tmp / "refuse").touch()
        pub = tmp / "pub"
        pub.mkdir()
        payload = app.payload(pub, kind == "broken")
        srv, port = serve(pub)
        version = BUILD if kind == "builds" else VERSION
        entry = {"url": f"http://127.0.0.1:{port}/{payload.name}", "signature": sign(payload, kind == "forged", version)}
        served = {"version": version, "notes": "test", "platforms": {p: entry for p in app.platforms}}
        (pub / "builds.json").write_text(json.dumps(served | {"version": BUILD}))          # in the other cases the switch is off: nobody may take it
        (pub / "latest.json").write_text(json.dumps(served if kind != "builds" else served | {"version": "0.0.1"}))
        answers = tmp / "answers.txt"
        env = app.env() | {"MZLAB_SELFUPDATE_TEST_ENDPOINT": f"http://127.0.0.1:{port}/latest.json", "MZLAB_SELFUPDATE_TEST_RUN": str(answers),
                           "MZLAB_SELFUPDATE_TEST_ACT": {"close": "close", "dies": "close", "alone": "alone", "builds": "builds", "held": "held"}.get(kind, "install")}
        t0 = time.monotonic()
        try:
            if kind == "release":
                from selfupdate_places import from_release
                return from_release(app, answers, {k: v for k, v in env.items() if k != "MZLAB_SELFUPDATE_TEST_RUN"}, timeout)
            return drive(app, kind, answers, env, timeout)
        finally:
            print(f"{host.__name__} {kind}: {time.monotonic() - t0:.1f} s\n{_read(app.state / 'watch.log')}", file=sys.stderr)
            app.close()
            app.remove()
            srv.shutdown()


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--package", required=True, type=Path, action="append", help="can be repeated: each file has its own cases")
    ap.add_argument("--case", action="append", help="only this case (can be repeated; default: all those of the package)")
    ap.add_argument("--timeout", type=float, default=180)
    ap.add_argument("--here", action="store_true", help="really install on this computer, outside CI")
    a = ap.parse_args()
    from selfupdate_places import host_of
    hosts = [(host_of(p), p.resolve()) for p in a.package]
    if any(h.installs for h, _ in hosts) and not (os.environ.get("GITHUB_ACTIONS") or a.here):
        print("this installs and removes mzLab on this computer: add --here to do it outside CI", file=sys.stderr)
        return 2
    missing = [str(p) for p in a.package if not p.is_file()]
    missing += [] if os.environ.get("TAURI_SIGNING_PRIVATE_KEY") else ["TAURI_SIGNING_PRIVATE_KEY"]
    if missing:
        print(f"not found or not set: {', '.join(missing)} (see the module docstring)", file=sys.stderr)
        return 2
    if sys.platform.startswith("linux") and not os.environ.get("DISPLAY"):
        os.execvp("xvfb-run", ["xvfb-run", "-a", "-s", "-screen 0 1500x1000x24", sys.executable, __file__, *sys.argv[1:]])
    wm = subprocess.Popen(["openbox"], stderr=subprocess.DEVNULL) if sys.platform.startswith("linux") and shutil.which("openbox") else None
    fails = []
    for host, package in hosts:
        for k in a.case or host.cases:
            if k == "release" and os.environ.get(OWNER) != "owner":
                print("release: skipped, the published version only trusts the owner's key", file=sys.stderr)
            elif k in host.cases:
                print(f"{host.__name__} {k}", file=sys.stderr, flush=True)
                faulthandler.dump_traceback_later(STUCK, exit=True)
                try:
                    fails += case(host, k, package, a.timeout)
                except (OSError, subprocess.SubprocessError, KeyError, ValueError):          # red, but the cases after it still say what they find
                    fails.append(f"{host.__name__} {k}: {traceback.format_exc()}")
                finally:
                    faulthandler.cancel_dump_traceback_later()
    if wm:
        wm.terminate()
    for f in fails:
        print(f"FAIL: {f}", file=sys.stderr)
    print("app self-update: " + ("FAILED" if fails else "ok"))
    return 1 if fails else 0


if __name__ == "__main__":
    raise SystemExit(main())
