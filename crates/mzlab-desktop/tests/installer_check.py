"""Check of the REAL installer on a CI runner: install the last release, use it, install the new build over it, use it again, open a file the way a double
click does, uninstall. The other start checks run the program of the build folder; this one runs what a user gets.

    python3 crates/mzlab-desktop/tests/installer_check.py --installer PATH [--old PATH | --no-old] [--timeout 180]

PATH: the NSIS `.exe` (Windows, per-user, silent), the `.dmg` (macOS, copied to ~/Applications) or the `.deb` (Linux, apt, needs root or sudo).
Without --old the last published release is downloaded (public files of github.com/mzCommons/mzlab, names of tools/note_release.py).
Gates: both versions start and draw a file (e2e_smoke.py's report); the settings file and the window size written before the update are used after it;
a data file opened through the system starts the installed program with it (Windows, Linux); the user's folder outlives the uninstall; on Windows the
update stays in the folder the user chose, as the only copy, a program that already owned `.raw` keeps it after install, update and uninstall, the types
turned on and off in the app stay so at the update, and the command that Windows lists for it removes the app without questions;
on a Mac the signature covers the whole app (else a downloaded copy is called damaged). Not proved here: SmartScreen, the question of Gatekeeper, a PC without WebView2.
It installs programs and writes the registry: it refuses to run outside CI without --here. Exit 0 ok, 1 failed, 2 cannot run.
The check itself runs in a second process that writes to a file (`watch`): on Windows it hung three times, and the limit of the workflow step could not end it,
so the whole log was lost. After --limit seconds the first process prints where the second one is, the programs started since and their windows, and ends."""
import argparse
import faulthandler
import json
import os
import platform
import shutil
import subprocess
import sys
import tempfile
import time
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "tools"))
from e2e_selfupdate import unsealed  # noqa: E402
from e2e_smoke import IDENT, RESTORED, binary, check_recent, launch, write_lr  # noqa: E402
from note_release import nomi  # noqa: E402

REPO = "https://github.com/mzCommons/mzlab"
WIN, MAC = sys.platform == "win32", sys.platform == "darwin"
FOREIGN = "OtherLab.Raw"          # the class of an invented program that owns .raw before mzLab comes
CLASSES = r"Software\Classes"


def sh(*cmd, **kw) -> subprocess.CompletedProcess:
    print("+", *cmd, file=sys.stderr)
    return subprocess.run([str(c) for c in cmd], check=True, **kw)


def last_release(to: Path, kind: str = "") -> Path:
    """The installer of the last published release for this system, or its file `kind` (a key of tools/note_release.py `nomi`)."""
    with urllib.request.urlopen(f"{REPO}/releases/latest", timeout=60) as r:
        tag = r.url.rsplit("/", 1)[1]
    arm = platform.machine().lower() in ("arm64", "aarch64")
    kind = kind or (("windows_arm" if arm else "windows") if WIN else "mac" if MAC else "deb")
    out = to / nomi(tag.removeprefix("v"))[kind]
    print(f"last release: {tag}, {out.name}", file=sys.stderr)
    with urllib.request.urlopen(f"{REPO}/releases/download/{tag}/{out.name}", timeout=300) as r, open(out, "wb") as f:
        shutil.copyfileobj(r, f)
    return out


def install(pkg: Path, folder: str = "") -> Path:
    """Installs like a user, without questions; the installed program. `folder` (Windows, no spaces): the one the user chooses."""
    if WIN:
        sh(pkg, "/S", *([f"/D={folder}"] if folder else []), timeout=300)
        return Path(listed("InstallLocation").strip('"')) / "mzlab.exe"
    if MAC:
        with tempfile.TemporaryDirectory() as vol:
            sh("hdiutil", "attach", pkg, "-mountpoint", vol, "-nobrowse", "-quiet")
            try:
                src = next(Path(vol).glob("*.app"))
                app = Path.home() / "Applications" / src.name
                app.parent.mkdir(exist_ok=True)
                shutil.rmtree(app, ignore_errors=True)
                sh("ditto", src, app)
            finally:
                sh("hdiutil", "detach", vol, "-quiet")
        return binary(app)
    root = [] if os.geteuid() == 0 else ["sudo"]
    sh(*root, "apt-get", "install", "-y", "-qq", "--allow-downgrades", "--reinstall", pkg.resolve(), stdout=subprocess.DEVNULL)
    return Path("/usr/bin/mzlab")


def listed(name: str) -> str:
    """A value of mzLab in the list of installed programs of Windows, empty without one."""
    import winreg
    try:
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\Uninstall\mzLab") as k:
            return winreg.QueryValueEx(k, name)[0]
    except OSError:
        return ""


def copies() -> list[str]:
    """The keys of every mzLab in the list of installed programs, of the user and of the machine."""
    import winreg
    found = []
    for hive, root in ((winreg.HKEY_CURRENT_USER, "Software"), (winreg.HKEY_LOCAL_MACHINE, "Software"), (winreg.HKEY_LOCAL_MACHINE, r"Software\WOW6432Node")):
        try:
            with winreg.OpenKey(hive, root + r"\Microsoft\Windows\CurrentVersion\Uninstall") as k:
                for name in [winreg.EnumKey(k, i) for i in range(winreg.QueryInfoKey(k)[0])]:
                    with winreg.OpenKey(k, name) as app:
                        try:
                            if winreg.QueryValueEx(app, "DisplayName")[0] == "mzLab":
                                found.append(name)
                        except OSError:
                            pass      # an entry without a name
        except OSError:
            pass
    return found


def forget_folder() -> None:
    """The chosen folder is remembered after the uninstall, for the next install: the checks that run after this one expect the usual folder."""
    import winreg
    try:
        winreg.DeleteKey(winreg.HKEY_CURRENT_USER, r"Software\github\mzLab")      # MANUPRODUCTKEY of the Tauri template: second word of the identifier, product name
    except FileNotFoundError:
        pass


def uninstallers() -> list[str]:
    """The copies of an NSIS uninstaller at work (`Un_A.exe`, `Un_B.exe`...)."""
    out = subprocess.run(["tasklist", "/FO", "CSV", "/NH"], capture_output=True, text=True, errors="replace", timeout=60, check=True).stdout
    return [name for line in out.splitlines() if (name := line.split('","')[0].strip('"')).lower().startswith("un_")]


def uninstall(app: Path) -> None:
    if WIN:
        # the command that winget runs. The uninstaller copies itself elsewhere and returns at once: wait for the copy to end. mzLab leaves the list of
        # programs before the file types go back to their owners, so an empty list is not the end
        subprocess.run(listed("QuietUninstallString"), check=True, timeout=300)
        end = time.monotonic() + 60
        while (app.exists() or listed("DisplayName") or uninstallers()) and time.monotonic() < end:
            time.sleep(0.5)
    elif MAC:
        shutil.rmtree(app.parents[2])
    else:
        sh(*([] if os.geteuid() == 0 else ["sudo"]), "apt-get", "remove", "-y", "-qq", "mz-lab", stdout=subprocess.DEVNULL)


def data_dir(home: Path) -> Path:
    if WIN:
        return Path(os.environ["APPDATA"]) / IDENT
    return home / ("Library/Application Support" if MAC else ".local/share") / IDENT


def environment(home: Path, report: Path, timeout: float) -> dict:
    env = {k: v for k, v in os.environ.items() if WIN or not k.startswith("XDG_")}
    env.update(MZLAB_SMOKE=str(report), MZLAB_SMOKE_TIMEOUT=str(int(timeout)), MZLAB_SMOKE_FILES="1")
    if not WIN:
        env["HOME"] = str(home)
    return env


def verdict(what: str, report: Path) -> tuple[dict, list[str]]:
    if not report.exists():
        return {}, [f"{what}: no report"]
    r = json.loads(report.read_text(encoding="utf-8"))
    print(f"{what}: {json.dumps(r)}", file=sys.stderr)
    return r.get("state", {}), [] if r.get("ok") else [f"{what}: the file did not open: {json.dumps(r)[:600]}"]


def start(what: str, app: Path, lr: Path, home: Path, report: Path, timeout: float) -> tuple[dict, list[str]]:
    report.unlink(missing_ok=True)
    print(f"{what}: starts", file=sys.stderr, flush=True)
    code, tail = launch(app, [lr], environment(home, report, timeout), timeout + 60)
    if code is None or not report.exists():
        print(f"{what}: exit code {code}, report written: {report.exists()}, {tail[-1500:]}", file=sys.stderr, flush=True)
    if code is None:
        return {}, [f"{what}: the program did not quit"]
    return verdict(what, report)


def double_click(lr: Path, home: Path, report: Path, timeout: float) -> list[str]:
    """The system chooses the program from the type of the file, as in the file manager."""
    if MAC:
        return []          # `open` hands the file over through launchd, without the variables of the start check
    report.unlink(missing_ok=True)
    env = environment(home, report, timeout)
    if WIN:
        os.environ.update(env)
        try:
            os.startfile(lr)  # type: ignore[attr-defined]
        except OSError as e:
            return [f"double click: {e}"]
    else:
        subprocess.run(["gio", "open", str(lr)], env=env, check=False, timeout=timeout)
    end = time.monotonic() + timeout + 30
    while time.monotonic() < end and not report.exists():
        time.sleep(0.5)
    time.sleep(3)          # the program writes the report and then quits
    return verdict("double click", report)[1]


def raw_owner(set_to: str | None = None) -> str:
    """Who opens `.raw` for the system (HKEY_CLASSES_ROOT); with `set_to`, first registers an invented program for the whole machine."""
    import winreg
    if set_to:
        for key, text in ((r"\.raw", set_to), (rf"\{set_to}\shell\open\command", 'notepad.exe "%1"')):
            with winreg.CreateKey(winreg.HKEY_LOCAL_MACHINE, CLASSES + key) as k:
                winreg.SetValueEx(k, "", 0, winreg.REG_SZ, text)
    try:
        return winreg.QueryValue(winreg.HKEY_CLASSES_ROOT, ".raw")
    except OSError:
        return ""


def choices(write: bool = False) -> list[str]:
    """Who the user's registry names for .lcd and .qgd. With `write`, first leaves what the app writes (src/assoc_win.rs): .lcd turned on over another program, .qgd off."""
    import winreg
    if write:
        for ext, values in (("lcd", {"": "lcd", "lcd_backup": "OtherLab.Lcd", "mzLab_choice": "1"}), ("qgd", {"": None, "qgd_backup": "", "mzLab_choice": "0"})):
            with winreg.CreateKey(winreg.HKEY_CURRENT_USER, CLASSES + "\\." + ext) as k:
                for name, text in values.items():
                    if text is not None:
                        winreg.SetValueEx(k, name, 0, winreg.REG_SZ, text)
                        continue
                    try:
                        winreg.DeleteValue(k, name)
                    except FileNotFoundError:
                        pass
    got = []
    for ext in ("lcd", "qgd"):
        try:
            got.append(winreg.QueryValue(winreg.HKEY_CURRENT_USER, CLASSES + "\\." + ext))
        except OSError:
            got.append("")
    try:           # alone in this list mzLab would still open the type that the user turned off
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, CLASSES + r"\.qgd\OpenWithProgids") as k:
            winreg.QueryValueEx(k, "qgd")
        got[1] += " (in the list of Open with)"
    except OSError:
        pass
    return got


# opens the file of argv[1] for reading, lets others do what argv[2] says (1 read, 2 write, 4 delete), and ends by itself with 7 after argv[3] seconds
HOLDER = """import ctypes, sys, time
f = ctypes.windll.kernel32.CreateFileW
f.restype = ctypes.c_void_p
h = f(sys.argv[1], 0x80000000, int(sys.argv[2]), None, 3, 0, None)
print("no" if h in (None, ctypes.c_void_p(-1).value) else "open", flush=True)
time.sleep(float(sys.argv[3]))
sys.exit(7)"""


def holder(app: Path, share: int, seconds: float) -> subprocess.Popen:
    """Another program that has mzlab.exe open, like the services of Windows that check a new program (issue 9153)."""
    # with a console of its own: Windows closes a console program with Ctrl+C, which would end this check too, without a word
    p = subprocess.Popen([sys.executable, "-c", HOLDER, str(app), str(share), str(seconds)], stdout=subprocess.PIPE, text=True,
                         creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0))
    if (line := p.stdout.readline().strip()) != "open":
        raise RuntimeError(f"mzlab.exe could not be held open: {line!r}")
    return p


def types_of_mzlab() -> list[str]:
    import winreg
    got = []
    for ext in (".mzML", ".wiff", ".raw"):
        try:
            got.append(winreg.QueryValue(winreg.HKEY_CURRENT_USER, CLASSES + "\\" + ext))
        except OSError:
            got.append("")
    return got


def busy(pkg: Path, app: Path) -> list[str]:
    """The program file is locked for good: the installer gives up, says so with its exit code, and leaves the installed version and its file types as they are."""
    fails, was, types = [], app.read_bytes(), types_of_mzlab()
    p = holder(app, 1, 600)
    try:
        code = subprocess.run([str(pkg), "/S"], timeout=300).returncode
        if p.poll() is not None:
            fails.append("the installer closed another program that had mzlab.exe open")
    finally:
        p.kill()
        p.wait()
    if code == 0:
        fails.append("the program file was locked and the installer said that all went well")
    if app.read_bytes() != was:
        fails.append("an installer that gave up changed the program")
    if (now := types_of_mzlab()) != types:
        fails.append(f"an installer that gave up changed the file types from {types} to {now}")
    return fails


def run(new: Path, old: Path | None, tmp: Path, timeout: float) -> list[str]:
    fails: list[str] = []
    lr, report = tmp / "Full scan 1.mzML", tmp / "report.json"
    home = tmp / "home"
    home.mkdir()
    write_lr(lr)
    settings = data_dir(home) / "config.json"

    def owner(when: str) -> None:
        if WIN and (who := raw_owner()) != FOREIGN:
            fails.append(f".raw belonged to another program and {when} belongs to {who!r}")

    if WIN and raw_owner(FOREIGN) != FOREIGN:
        fails.append("the invented owner of .raw could not be registered")
    if old:
        app = before = install(old, str(Path(os.environ["LOCALAPPDATA"]) / "Chosen" / "mzLab") if WIN else "")
        if WIN:
            print(f"after the old installer .raw belongs to {raw_owner()!r}", file=sys.stderr)
        # a published version can end by itself at the start on a Mac (APP-MAC-ABORT, fixed since): it gets more than one start, the new one never
        for _ in range(5):
            f = start("old version", app, lr, home, report, timeout)[1]
            if report.exists():
                break
        fails += f
        # what a user leaves behind: an answer and a window size
        saved = json.loads((data_dir(home) / "window.json").read_text(encoding="utf-8"))
        saved["normal"].update(w=round(RESTORED[0] * saved["scale"]), h=round(RESTORED[1] * saved["scale"]))
        saved.update(maximized=False, fullscreen=False)
        (data_dir(home) / "window.json").write_text(json.dumps(saved), encoding="utf-8")
        conf = json.loads(settings.read_text(encoding="utf-8")) if settings.exists() else {}
        settings.write_text(json.dumps(conf | {"risposta": "mai"}), encoding="utf-8")
    reader = None
    if WIN and old:
        fails += busy(new, before)
        reader = holder(before, 7, 6)
        choices(write=True)
    app = install(new)
    if reader and (code := reader.wait(60)) != 7:
        fails.append(f"the installer closed another program that had mzlab.exe open (its exit code: {code})")
    if not app.is_file():
        return fails + [f"the installer left no {app}"]
    if WIN and (keys := copies()) != ["mzLab"]:
        fails.append(f"one mzLab is installed and Windows lists {keys}")
    if WIN and old and app != before:
        fails.append(f"the update went to {app}, the user had chosen {before.parent}")
    if MAC and (why := unsealed(app.parents[2])):
        fails.append(f"macOS would call a downloaded copy damaged: {why}")
    owner("after the install")
    if WIN and old and (now := choices()) != ["lcd", ""]:
        fails.append(f"the update changed the types that the user had turned on and off in the app: {now}")
    state, f = start("new version", app, lr, home, report, timeout)
    fails += f
    if old and state:
        if json.loads(settings.read_text(encoding="utf-8")).get("risposta") != "mai":
            fails.append("the settings of the old version were lost")
        kept = json.loads((data_dir(home) / "window.json").read_text(encoding="utf-8"))
        size = [kept["normal"]["w"] / kept["scale"], kept["normal"]["h"] / kept["scale"]]
        if any(abs(a - b) > 2 for a, b in zip(size, RESTORED)):
            fails.append(f"the window lost its size under the maximised one at the update: {size}, saved {list(RESTORED)}")
    fails += double_click(lr, home, report, timeout)
    fails += check_recent(data_dir(home), [lr])
    if WIN and (quiet := listed("QuietUninstallString")).lower() != (want := f'"{app.parent}\\uninstall.exe" /S').lower():
        return fails + [f"the command that removes the app without questions is {quiet!r}, not {want!r}"]
    if WIN and listed("Publisher") != "mzCommons":
        fails.append(f"Windows lists the app with the publisher {listed('Publisher')!r}")
    uninstall(app)
    if app.exists():
        fails.append(f"the uninstall left {app}")
    if WIN and listed("DisplayName"):
        fails.append("the uninstall left mzLab in the list of installed programs")
    if not data_dir(home).is_dir():
        fails.append("the uninstall removed the user's folder without asking")
    owner("after the uninstall")
    if WIN and old and (now := choices()) != ["OtherLab.Lcd", ""]:
        fails.append(f"the uninstall did not give the types back: {now}")
    return fails


def programs(since: float) -> str:
    """The programs started since then and the windows on the screen: a question nobody answers shows here."""
    if not WIN:
        cmd = ["ps", "-A", "-ww", "-o", "pid,ppid,stat,etime,args"]          # -ww: whole lines, else 80 characters without a terminal
    else:
        age = int(time.time() - since) + 5
        cmd = ["powershell", "-NoProfile", "-Command", f"$t = (Get-Date).AddSeconds(-{age}); Get-CimInstance Win32_Process | Where-Object {{ $_.CreationDate -gt $t }} | "
               "ForEach-Object { '{0} (parent {1}) {2:HH:mm:ss} {3} {4}' -f $_.ProcessId, $_.ParentProcessId, $_.CreationDate, $_.Name, $_.CommandLine }; "
               "'windows:'; Get-Process | Where-Object MainWindowTitle | ForEach-Object { '{0} {1}: {2}' -f $_.Id, $_.Name, $_.MainWindowTitle }"]
    try:
        out = subprocess.run(cmd, capture_output=True, text=True, errors="replace", timeout=90).stdout
    except (OSError, subprocess.TimeoutExpired) as e:
        return f"no list of programs: {e}"
    return "\n".join(line[:300] for line in out.splitlines())


def watch(cmd: list[str], limit: float) -> int:
    """Runs the check and passes its lines on. One that is not over after `limit` s is told with all that is known and left behind: a process that
    Windows cannot end must not hold this one, whose output is all that the job keeps."""
    began = time.time()
    fd, name = tempfile.mkstemp(prefix="mzlab-installer-check-", suffix=".log")
    with os.fdopen(fd, "wb") as out, open(name, encoding="utf-8", errors="replace") as seen:
        p = subprocess.Popen(cmd, stdin=subprocess.DEVNULL, stdout=out, stderr=subprocess.STDOUT, env=dict(os.environ, PYTHONUNBUFFERED="1", PYTHONIOENCODING="utf-8"))
        while (code := p.poll()) is None and time.time() - began < limit:
            print(seen.read(), end="", flush=True)
            time.sleep(0.2)
        print(seen.read(), end="", flush=True)
        if code is None:
            print(f"FAIL: the installer check was not over after {limit:.0f} s. The last line above says the step, the stack where it waits. Programs since its start:\n{programs(began)}", flush=True)
            p.kill()
            print("installer check: FAILED", flush=True)
            return 1
    return code


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--installer", required=True, type=Path)
    ap.add_argument("--old", type=Path, help="installer of the version to update (default: the last release, downloaded)")
    ap.add_argument("--no-old", action="store_true", help="a first install only")
    ap.add_argument("--timeout", type=float, default=180)
    ap.add_argument("--limit", type=float, default=600, help="seconds for the whole check, usually 25 (the step of desktop.yml has 15 minutes)")
    ap.add_argument("--inside", action="store_true", help=argparse.SUPPRESS)          # the second process
    ap.add_argument("--here", action="store_true", help="really install on this computer, outside CI")
    a = ap.parse_args()
    if not (os.environ.get("GITHUB_ACTIONS") or a.here):
        print("this installs and removes mzLab on this computer: add --here to do it outside CI", file=sys.stderr)
        return 2
    if not a.installer.is_file():
        print(f"not found: {a.installer}", file=sys.stderr)
        return 2
    if not a.inside:
        return watch([sys.executable, __file__, *sys.argv[1:], "--inside"], a.limit)
    faulthandler.dump_traceback_later(max(a.limit - 5, 1))
    if sys.platform.startswith("linux") and not os.environ.get("DISPLAY"):
        os.execvp("xvfb-run", ["xvfb-run", "-a", "-s", "-screen 0 1500x1000x24", sys.executable, __file__, *sys.argv[1:]])
    # the webview's helper processes can still hold files when the folder goes (Windows): the check is decided by then
    with tempfile.TemporaryDirectory(prefix="mzlab-installer-", ignore_cleanup_errors=True) as t:
        tmp = Path(t).resolve()
        old = None if a.no_old else a.old or last_release(tmp)
        try:
            fails = run(a.installer, old, tmp, a.timeout)
        finally:
            if WIN:
                forget_folder()
    for f in fails:
        print(f"FAIL: {f}", file=sys.stderr)
    print("installer check: " + ("FAILED" if fails else "ok"))
    faulthandler.cancel_dump_traceback_later()
    return 1 if fails else 0


if __name__ == "__main__":
    raise SystemExit(main())
