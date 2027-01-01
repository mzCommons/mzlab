"""Probe, never merged: the PUBLISHED 1.4.3 installed on this runner updates itself to the PUBLISHED 1.5.0 from the real address, with no test variable.

A file is open in the old app, the user has chosen another program for the data files; the app downloads the update in the background, the user closes it,
the update is installed at close, the user starts it again."""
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

OLD, NEW, IDENT = "1.4.3", "1.5.0", "io.github.freeesta.mzlab"
REL = "https://github.com/mzCommons/mzlab/releases/download/v" + OLD
WIN, MAC = sys.platform == "win32", sys.platform == "darwin"
EXTS = ["mzML", "mzXML", "raw", "wiff", "mgf"]
work = Path(tempfile.mkdtemp(prefix="probe-"))
sample = work / "Lake water run 1.mzML"
shutil.copy2("mzlab/web/esempi/FullScan-10min.mzML", sample)
if WIN:
    data = Path(os.environ["APPDATA"]) / IDENT
elif MAC:
    data = Path.home() / "Library/Application Support" / IDENT
else:
    data = Path.home() / ".local/share" / IDENT
fails: list[str] = []


def say(*a):
    print(*a, flush=True)


def check(what: str, ok: bool, got=""):
    say(("ok   " if ok else "FAIL ") + what, got)
    if not ok:
        fails.append(what)


def get(name: str) -> Path:
    out = work / name
    urllib.request.urlretrieve(f"{REL}/{name}", out)
    return out


def text(p: Path) -> str:
    try:
        return p.read_text(encoding="utf-8")
    except OSError:
        return ""


def until(what, limit: float) -> bool:
    end = time.monotonic() + limit
    while time.monotonic() < end:
        try:
            if what():
                return True
        except (OSError, subprocess.SubprocessError, ValueError):
            pass
        time.sleep(2)
    return False


def run(*cmd, **kw) -> str:
    r = subprocess.run([str(c) for c in cmd], capture_output=True, text=True, errors="replace", timeout=300, **kw)
    return (r.stdout + r.stderr).strip()


SWIFT = r"""
import AppKit
import CoreServices
let a = CommandLine.arguments
for ext in a.dropFirst(3) {
  let uti = UTTypeCreatePreferredIdentifierForTag(kUTTagClassFilenameExtension, ext as CFString, kUTTypeData)!.takeRetainedValue()
  if a[1] == "set" { let r = LSSetDefaultRoleHandlerForContentType(uti, .all, "com.apple.TextEdit" as CFString); FileHandle.standardError.write("set \(ext) \(uti): \(r)\n".data(using: .utf8)!) }
  else {
    let u = URL(fileURLWithPath: a[2] + "/x." + ext)
    print(ext, NSWorkspace.shared.urlForApplication(toOpen: u)?.lastPathComponent ?? "none", (try? u.resourceValues(forKeys: [.typeIdentifierKey]).typeIdentifier) ?? "?")
  }
}
"""


class Mac:
    unit = Path("/Applications/mzLab.app")

    def install(self):
        arch = "x86_64" if platform.machine() == "x86_64" else "aarch64"
        say("machine", platform.machine(), platform.mac_ver()[0], arch)
        (work / "h.swift").write_text(SWIFT)
        say(run("swiftc", "-suppress-warnings", work / "h.swift", "-o", work / "h"))
        self.files = work / "types"
        self.files.mkdir()
        for e in EXTS:
            (self.files / f"x.{e}").write_text("x")
        self.choose_other()
        say("chosen before mzLab is installed:\n" + self.handlers())
        vol = work / "vol"
        vol.mkdir()
        run("hdiutil", "attach", get(f"mzLab-{OLD}-Mac.dmg"), "-mountpoint", vol, "-nobrowse", "-quiet")
        run("ditto", next(vol.glob("*.app")), self.unit)
        run("hdiutil", "detach", vol, "-quiet")
        run("/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister", "-f", self.unit)
        run("defaults", "write", IDENT, "ApplePersistenceIgnoreState", "-bool", "YES")

    def version(self) -> str:
        return run("defaults", "read", self.unit / "Contents/Info", "CFBundleShortVersionString")

    def start(self, *files):
        run("open", "-a", self.unit, *files)
        time.sleep(3)
        run("osascript", "-e", f'tell application id "{IDENT}" to activate')

    def running(self) -> bool:
        return bool(run("pgrep", "-f", str(self.unit / "Contents/MacOS")))

    def quit(self):
        say("quit:", run("osascript", "-e", f'tell application id "{IDENT}" to quit'))

    def choose_other(self):
        say(run(work / "h", "set", self.files, *EXTS))
        time.sleep(3)

    def handlers(self) -> str:
        return run(work / "h", "get", self.files, *EXTS)

    def cli(self) -> Path:
        return self.unit / "Contents/MacOS" / run("defaults", "read", self.unit / "Contents/Info", "CFBundleExecutable")

    def extra(self):
        say("codesign:", run("codesign", "--verify", "--deep", "--strict", self.unit) or "ok")


class Windows:
    unit = Path(os.environ.get("LOCALAPPDATA", "")) / "mzLab" / "mzlab.exe"

    def install(self):
        arm = "ARM" in os.environ.get("PROCESSOR_ARCHITECTURE", "")
        setup = get(f"mzLab-{OLD}-Windows{'-ARM64' if arm else ''}.exe")
        say("install", run(setup, "/S"))

    def _reg(self, sub: str, name: str = "") -> str:
        import winreg
        try:
            with winreg.OpenKey(winreg.HKEY_CURRENT_USER, sub) as k:
                return str(winreg.QueryValueEx(k, name)[0])
        except OSError:
            return ""

    def version(self) -> str:
        return self._reg(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\mzLab", "DisplayVersion")

    def start(self, *files):
        self.proc = subprocess.Popen([str(self.unit), *map(str, files)], stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                         creationflags=subprocess.DETACHED_PROCESS | subprocess.CREATE_NEW_PROCESS_GROUP)

    def running(self) -> bool:
        return '"mzlab.exe"' in run("tasklist", "/FI", "IMAGENAME eq mzlab.exe", "/NH", "/FO", "CSV")

    def quit(self):
        say("quit:", run("taskkill", "/PID", self.proc.pid))

    def choose_other(self):
        import winreg
        for e in EXTS:
            with winreg.CreateKey(winreg.HKEY_CURRENT_USER, rf"Software\Classes\.{e}") as k:
                winreg.SetValueEx(k, "", 0, winreg.REG_SZ, f"OtherLab.{e}")
            with winreg.CreateKey(winreg.HKEY_CURRENT_USER, rf"Software\Classes\OtherLab.{e}\shell\open\command") as k:
                winreg.SetValueEx(k, "", 0, winreg.REG_SZ, 'notepad.exe "%1"')

    def handlers(self) -> str:
        return "\n".join(f"{e} {self._reg(rf'Software\Classes\.{e}')}" for e in EXTS)

    def cli(self) -> Path:
        return self.unit

    def extra(self):
        pass


class Linux:
    unit = work / "mzlab.AppImage"

    def install(self):
        shutil.copy2(get(f"mzLab-{OLD}-Linux.AppImage"), self.unit)
        self.unit.chmod(0o755)

    def version(self) -> str:
        first = run(self.unit, "cli", "--version").splitlines()
        return first[0].split()[1].split("+")[0] if first else ""

    def start(self, *files):
        subprocess.Popen([str(self.unit), *map(str, files)], stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True)

    def running(self) -> bool:
        return bool(run("pgrep", "-x", "mzlab"))

    def quit(self):
        say("quit:", run("wmctrl", "-c", "mzLab"))

    def choose_other(self):
        pass

    def handlers(self) -> str:
        return ""

    def cli(self) -> Path:
        return self.unit

    def extra(self):
        pass


def main() -> int:
    app = Mac() if MAC else Windows() if WIN else Linux()
    app.install()
    check(f"installed {OLD}", app.version() == OLD, app.version())
    data.mkdir(parents=True, exist_ok=True)
    (data / "config.json").write_text(json.dumps({"risposta": "mai"}), encoding="utf-8")
    log = data / "selfupdate" / "watch.log"
    pending = data / "selfupdate" / "pending" / f"{NEW}.bin"
    app.start(sample)
    check("old app runs", until(app.running, 60))
    got = until(lambda: "background download " + NEW in text(log), 600)
    check("update downloaded in the background from the real address", got, text(log))
    if not (MAC and "mzML TextEdit.app" in app.handlers()):
        app.choose_other()
    before = app.handlers()
    say("programs chosen for the files, before the update:\n" + before)
    if MAC:
        check("another program opens .mzML before the update", "mzML TextEdit.app" in before, before.splitlines()[:1])
    time.sleep(45)  # the file is read and the session is on disk before the user closes
    held = [p.name for p in (data / "sessione").glob("*.json") if sample.name in text(p)]
    check("old app holds the file", bool(held), held)
    check("old app still open with the file (no restart by itself)", app.running() and app.version() == OLD)
    app.quit()
    check("old app closed", until(lambda: not app.running(), 90))
    check(f"installed at close: {NEW}", until(lambda: app.version() == NEW, 300), app.version())
    time.sleep(20)
    check("stays closed after the close", not app.running())
    app.start()
    check("new app starts and is kept", until(lambda: ": kept" in text(log), 300), "\n" + text(log))
    time.sleep(20)
    check("new app runs", app.running())
    after = app.handlers()
    check("programs chosen for the files are the same after the update", after == before, "\n" + after)
    check("settings kept", json.loads(text(data / "config.json") or "{}").get("risposta") == "mai", text(data / "config.json"))
    last = json.loads(text(data / "sessione" / "last-session.json") or "{}").get("paths", [])
    check("last session has the file of before", [Path(p).name for p in last] == [sample.name], last)
    ver = run(app.cli(), "cli", "--version").splitlines()[:1]
    check("command line says " + NEW, bool(ver) and NEW in ver[0], ver)
    ask = '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"t","version":"1"}}}\n'
    mcp = subprocess.run([str(app.cli()), "cli", "mcp", "--root", str(work)], input=ask, capture_output=True, text=True, timeout=120).stdout.strip()
    check("MCP server says " + NEW, f'"version":"{NEW}"' in mcp.replace(" ", ""), mcp[:300])
    app.extra()
    prev = data / "selfupdate" / "prev"
    say(f"after the update: download left {pending.exists()}, copy of the old version left {prev.exists()}")
    app.quit()
    check("new app closed", until(lambda: not app.running(), 90))
    app.start()
    check("new app starts again", until(app.running, 60))
    time.sleep(30)
    check("no leftover after the next start", not pending.exists() and not prev.exists(), f"download {pending.exists()}, old copy {prev.exists()}")
    app.quit()
    until(lambda: not app.running(), 60)
    say("RESULT:", "ok" if not fails else f"FAILED: {fails}")
    return 1 if fails else 0


if __name__ == "__main__":
    raise SystemExit(main())
