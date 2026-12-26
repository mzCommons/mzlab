"""The REAL app window on Linux remembers how it was closed: the built binary under xvfb and a window manager, driven through tauri-driver.
First start: maximised, with 80 % of the screen (at most 1400 x 900), centred, underneath. Then: resized and moved, closed, reopened at the same size and place; maximised,
closed, reopened maximised with the earlier size underneath; a saved place that is on no screen comes back onto the screen.

    python3 crates/mzlab-desktop/tests/e2e_window_state.py [--app target/desktop/mzlab] [--driver tauri-driver] [--timeout 180]

Needs what e2e_window.py needs, and openbox (without a window manager nothing can be maximised). Exit 0 ok, 1 failed, 2 missing tool."""
import argparse
import json
import os
import shutil
import signal
import subprocess
import sys
import tempfile
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "tools"))
from measure_old_pc_app import DRIVER_PORT, Driver  # noqa: E402

SCREEN = (1500, 1000)
# the page is up far enough to draw its own window buttons (Close ends each run)
READY = "!!document.getElementById('win-cls') && !!window.__TAURI__"
MAXIMIZED = "const cb = arguments[arguments.length - 1]; __TAURI__.window.getCurrentWindow().isMaximized().then(cb)"
RECT = """const cb = arguments[arguments.length - 1], w = __TAURI__.window.getCurrentWindow();
Promise.all([w.outerPosition(), w.innerSize()]).then(([p, s]) => cb([p.x, p.y, s.width, s.height]))"""


class App:
    """One run of the app on the shared home folder; `close()` presses the page's Close button, as a user does."""

    def __init__(self, app: str, driver: str, env: dict, timeout: float):
        self.drv = subprocess.Popen([driver, "--port", str(DRIVER_PORT)], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.STDOUT, start_new_session=True)
        time.sleep(1.5)
        self.d = Driver(DRIVER_PORT)
        self.d.start([app])
        self.d.wait(READY, timeout)

    def rect(self) -> list[int]:
        return self.d.js_async(RECT, timeout=20)

    def maximized(self) -> bool:
        return bool(self.d.js_async(MAXIMIZED, timeout=20))

    def settle(self, want, read, what: str) -> None:
        end = time.monotonic() + 10
        while time.monotonic() < end and read() != want:
            time.sleep(0.3)
        if read() != want:
            raise AssertionError(f"{what}: wanted {want}, got {read()}")

    def set_rect(self, x: int, y: int, w: int, h: int) -> None:
        self.d.call("POST", f"/session/{self.d.sid}/window/rect", {"x": x, "y": y, "width": w, "height": h})
        self.settle([x, y, w, h], self.rect, "the window did not take the new rectangle")

    def close(self) -> None:
        time.sleep(1.0)                                                # the state is written half a second after the last move
        try:
            self.d.js("document.getElementById('win-cls').click()")
        except (RuntimeError, OSError):
            pass
        self.kill()

    def kill(self) -> None:
        self.d.quit()
        try:
            os.killpg(self.drv.pid, signal.SIGKILL)
        except ProcessLookupError:
            pass
        self.drv.wait()


def near(a: list[int], b: list[int], by: int = 2) -> bool:
    return all(abs(x - y) <= by for x, y in zip(a, b))


def run(app: str, driver: str, timeout: float) -> list[str]:
    """The failures, empty when the window remembered everything."""
    fails = []
    with tempfile.TemporaryDirectory(prefix="mzlab-window-state-", ignore_cleanup_errors=True) as tmp:
        home = Path(tmp) / "home"
        env = dict(os.environ, HOME=str(home), XDG_DATA_HOME=str(home / "data"), XDG_CACHE_HOME=str(home / "cache"), XDG_CONFIG_HOME=str(home / "config"))
        kept = home / "data" / "io.github.freeesta.mzlab" / "window.json"
        a = None
        try:
            # 1. first start: maximised; restored, it is 80 % of the screen, centred
            a = App(app, driver, env, timeout)
            if not a.maximized():
                fails.append(f"first start not maximised: {a.rect()}")
            else:
                a.d.js("document.getElementById('win-max').click()")
                a.settle(False, a.maximized, "the first window did not come back from maximised")
                time.sleep(0.5)
            first = a.rect()
            want = [SCREEN[0] // 10, SCREEN[1] // 10, SCREEN[0] * 8 // 10, SCREEN[1] * 8 // 10]
            if not near(first, want, 4):
                fails.append(f"first start restored: wanted about {want}, got {first}")
            print(f"first start maximised; restored to {first}", file=sys.stderr)
            # 2. resized and moved, closed, reopened: the same rectangle
            mine = [233, 77, 1011, 693]
            a.set_rect(*mine)
            a.close()
            if not kept.is_file():
                return fails + [f"nothing was written at {kept}"]
            a = App(app, driver, env, timeout)
            again = a.rect()
            if not near(again, mine):
                fails.append(f"reopened: wanted {mine}, got {again}")
            print(f"reopened at {again}", file=sys.stderr)
            # 3. maximised, closed, reopened maximised; restoring gives the size it had before
            a.d.js("document.getElementById('win-max').click()")
            a.settle(True, a.maximized, "the window did not maximise")
            a.close()
            a = App(app, driver, env, timeout)
            if not a.maximized():
                fails.append(f"reopened not maximised: {a.rect()}, kept {kept.read_text()}")
            elif a.d.js("return document.getElementById('win-max').title") != "Restore":
                fails.append("reopened maximised but the page's button does not say Restore")
            a.d.js("document.getElementById('win-max').click()")
            a.settle(False, a.maximized, "the window did not come back from maximised")
            time.sleep(0.5)
            under = a.rect()
            if not near(under[2:], mine[2:]):
                fails.append(f"restored from maximised: wanted size {mine[2:]}, got {under[2:]}")
            print(f"maximised came back; restored to {under}", file=sys.stderr)
            a.close()
            # 4. a kept place that is on no screen (a second screen unplugged): back onto the screen, same size
            state = json.loads(kept.read_text())
            state.update(normal={"x": 4000, "y": 150, "w": 1011, "h": 693}, maximized=False)
            kept.write_text(json.dumps(state))
            a = App(app, driver, env, timeout)
            back = a.rect()
            if not near(back, [SCREEN[0] - 1011, 150, 1011, 693], 4):
                fails.append(f"a window kept off every screen: wanted {[SCREEN[0] - 1011, 150, 1011, 693]}, got {back}")
            print(f"off-screen place came back at {back}", file=sys.stderr)
            a.close()
            a = None
        except (RuntimeError, OSError, TimeoutError, AssertionError) as e:
            fails.append(f"{type(e).__name__}: {str(e)[:300]}")
        finally:
            if a:
                a.kill()
    return fails


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--app", default=str(ROOT / "target/desktop/mzlab"))
    ap.add_argument("--driver", default=shutil.which("tauri-driver") or str(Path.home() / ".cargo/bin/tauri-driver"))
    ap.add_argument("--timeout", type=float, default=180)
    a = ap.parse_args()
    if not sys.platform.startswith("linux"):
        print("e2e_window_state.py needs Linux (WebKitGTK)", file=sys.stderr)
        return 2
    wm = shutil.which("openbox")
    missing = [p for p in (a.app, a.driver) if not os.access(p, os.X_OK)] + [t for t in ("WebKitWebDriver", "xvfb-run") if not shutil.which(t)] + ([] if wm else ["openbox"])
    if missing:
        print(f"not found or not executable: {', '.join(missing)} (see the module docstring)", file=sys.stderr)
        return 2
    if os.environ.get("MZLAB_WINDOW_STATE_SCREEN") != "1":
        # always its own screen of a known size, with the window manager running for the life of the screen
        os.environ["MZLAB_WINDOW_STATE_SCREEN"] = "1"
        cmd = [sys.executable, __file__, *sys.argv[1:]]
        os.execvp("xvfb-run", ["xvfb-run", "-a", "-s", f"-screen 0 {SCREEN[0]}x{SCREEN[1]}x24", "sh", "-c", f'{wm} >/dev/null 2>&1 & sleep 1; exec "$@"', "sh", *cmd])
    fails = run(os.path.realpath(a.app), a.driver, a.timeout)
    for f in fails:
        print(f"FAIL: {f}", file=sys.stderr)
    print("window state: " + ("FAILED" if fails else "ok"))
    return 1 if fails else 0


if __name__ == "__main__":
    raise SystemExit(main())
