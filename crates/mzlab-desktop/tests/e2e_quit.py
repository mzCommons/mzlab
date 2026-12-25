"""Quit of the REAL app with unsaved work, asked from outside as the system does: the close of the window on Linux and Windows, on macOS the quit that the Dock
and a log out send. First the process that draws the page is killed: the window must come back by itself, or it could not even be closed (src/view_lost_app.rs).
The question must come both times; the first answer is «Cancel» and the app stays, the second is «Don't save» and it ends.
No WebDriver: the page answers by itself (src/smoke_quit.rs) and writes its steps to a file.

    python3 crates/mzlab-desktop/tests/e2e_quit.py --app PATH [--timeout SECONDS]

PATH: as for e2e_smoke.py. Linux needs xvfb-run, openbox and wmctrl. Exit 0 ok, 1 failed, 2 cannot run."""
import argparse
import os
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path

from e2e_smoke import IDENT, binary


def ask_to_quit() -> None:
    if sys.platform == "darwin":
        # refused by the app, so osascript says «User canceled»: not an error here
        subprocess.run(["osascript", "-e", f'tell application id "{IDENT}" to quit'], capture_output=True, timeout=60, check=False)
    elif sys.platform == "win32":
        subprocess.run(["taskkill", "/IM", "mzlab.exe"], capture_output=True, check=False)          # without /F: the window is asked to close
    else:
        subprocess.run(["wmctrl", "-c", "mzLab"], check=True)


def lose_page(app: int) -> None:
    """Ends the process of the page, as a lack of memory or a graphics driver does."""
    if sys.platform == "win32":
        tree = ("$all = Get-CimInstance Win32_Process; $ids = @(%d); do { $n = $ids.Count; $ids += $all | Where-Object { $ids -contains $_.ParentProcessId -and $ids -notcontains $_.ProcessId } | "
                "ForEach-Object ProcessId } while ($ids.Count -gt $n); $all | Where-Object { $ids -contains $_.ProcessId -and $_.CommandLine -match '--type=renderer' } | ForEach-Object { Stop-Process -Force $_.ProcessId }")
        subprocess.run(["powershell", "-NoProfile", "-Command", tree % app], check=True, timeout=60)
    elif sys.platform == "darwin":
        subprocess.run(["pkill", "-9", "-f", "com.apple.WebKit.WebContent"], check=True)        # started by launchd: not a child of the app
    else:
        subprocess.run(["pkill", "-9", "-P", str(app), "-f", "WebKitWebProcess"], check=True)


def run(app: Path, timeout: float) -> list[str]:
    with tempfile.TemporaryDirectory(prefix="mzlab-quit-", ignore_cleanup_errors=True) as tmp:
        home, steps = Path(tmp) / "home", Path(tmp) / "steps.txt"
        env = dict(os.environ, MZLAB_SMOKE_QUIT=str(steps), XDG_DATA_HOME=str(home / "data"), XDG_CACHE_HOME=str(home / "cache"), XDG_CONFIG_HOME=str(home / "config"))
        if sys.platform != "win32":
            env["HOME"] = str(home)
        p = subprocess.Popen([str(app)], env=env, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)

        def seen(n: int, limit: float) -> bool:
            end = time.monotonic() + limit
            while time.monotonic() < end and p.poll() is None:
                if steps.exists() and len(steps.read_text().splitlines()) >= n:
                    return True
                time.sleep(0.2)
            return False
        try:
            if not seen(1, timeout):
                return [f"the page was not ready (exit code {p.poll()})"]
            lose_page(p.pid)
            if not seen(2, 60):
                return ["the page did not come back after its process ended" + ("" if p.poll() is None else ", and the app ended")]
            if steps.read_text().split()[1] != "back":
                return ["the page came back and said nothing"]
            ask_to_quit()
            if not seen(3, 30):
                return ["the app ended with no question" if p.poll() is not None else "no question, and the app stays open"]
            time.sleep(3)
            if p.poll() is not None:
                return ["the app ended after «Cancel»"]
            ask_to_quit()
            if not seen(4, 30):
                return ["the second quit brought no question"]
            try:
                code = p.wait(60)
            except subprocess.TimeoutExpired:
                return ["the app did not end after «Don't save»"]
            return [f"exit code {code}"] if code else []
        finally:
            if p.poll() is None:
                p.kill()


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--app", required=True, type=Path)
    ap.add_argument("--timeout", type=float, default=180)
    a = ap.parse_args()
    if sys.platform.startswith("linux") and not os.environ.get("DISPLAY"):
        os.execvp("xvfb-run", ["xvfb-run", "-a", "-s", "-screen 0 1500x1000x24", sys.executable, __file__, *sys.argv[1:]])
    app = binary(a.app.resolve())
    if not app.is_file() or not os.access(app, os.X_OK) or (sys.platform.startswith("linux") and not shutil.which("wmctrl")):
        print(f"not found: {app}, or wmctrl", file=sys.stderr)
        return 2
    wm = subprocess.Popen(["openbox"], stderr=subprocess.DEVNULL) if sys.platform.startswith("linux") else None
    fails = run(app, a.timeout)
    if wm:
        wm.terminate()
    for f in fails:
        print(f"FAIL: {f}", file=sys.stderr)
    print("app quit check: " + ("FAILED" if fails else "ok"))
    return 1 if fails else 0


if __name__ == "__main__":
    raise SystemExit(main())
