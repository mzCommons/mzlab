"""The REAL app window on Linux gives the work back after a crash: the built binary under xvfb and a window manager, driven through tauri-driver, killed with SIGKILL.
A file with a note and an integration: after the kill «Reopen last session» gives them back, a plain reload of the page keeps them, and a second kill right after the reopen
loses nothing. A drawing made with no file open: after the kill «Reopen last drawing» puts it back. Only the real window shows this: its address (tauri://localhost) has no
path, so `history.replaceState` with a path alone left the "start empty" order in it and every later load of the page emptied the session.

    python3 crates/mzlab-desktop/tests/e2e_window_reopen.py [--app target/desktop/mzlab] [--driver tauri-driver] [--timeout 180]

Needs what e2e_window_state.py needs. Exit 0 ok, 1 failed, 2 missing tool."""
import argparse
import os
import shutil
import signal
import subprocess
import sys
import tempfile
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
sys.path[:0] = [str(ROOT / "tools"), str(Path(__file__).resolve().parent)]
from e2e_window import DRAW_DONE, OPEN, OPENED, READY  # noqa: E402
from measure_old_pc_app import DRIVER_PORT, Driver  # noqa: E402

SAMPLE = ROOT / "mzlab/web/esempi/FullScan-10min.mzML"
WORK = """const c = E.panels.find(p => p.type === 'chrom'); c.note = 'kept';
c.ints = [{ id: 900, k: 0, key: 'c|0|tic', a: 1, b: 2, ion: 'tic', file: E.files[0].label }]; uiSave(true);"""
# the file is shown before its index is ready, on provisional panels that no save writes (tic-provvisorio.js)
SETTLED = "nbEverLoaded && !E.files.some(f => f._pre) && !E.panels.some(p => p._pre)"
SAVED = "!nbTimer || nbLast === JSON.stringify(NB)"
GOT = "return (() => { const c = E.panels.find(p => p.type === 'chrom'); return [E.files.length, c?.note, c?.ints?.length]; })()"
SHOWN = "(() => { const b = document.querySelector('%s'); return !!b && b.getClientRects().length > 0; })()"
DRAW = """const cb = arguments[arguments.length - 1];
document.getElementById('kframe').contentWindow.ketcher.setMolecule('c1ccccc1O').then(() => cb(true), e => cb(String(e)));"""
ATOMS = """const cb = arguments[arguments.length - 1];
document.getElementById('kframe').contentWindow.ketcher.getMolfile().then(m => cb(m.split('\\n').filter(l => / [CO]  /.test(l)).length), e => cb(String(e)));"""


class App:
    """One run of the app on the shared home folder."""

    def __init__(self, app: str, driver: str, env: dict, timeout: float):
        self.app, self.timeout = app, timeout
        self.drv = subprocess.Popen([driver, "--port", str(DRIVER_PORT)], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.STDOUT, start_new_session=True)
        time.sleep(1.5)
        self.d = Driver(DRIVER_PORT)
        self.d.start([app])
        self.ready()

    def ready(self) -> None:
        self.d.wait(READY, self.timeout)

    def reloaded(self, act: str) -> None:
        """Runs `act`, which loads the page again, and waits for the new page."""
        self.d.js("window.BEFORE = 1; " + act)
        self.d.wait("!window.BEFORE", self.timeout)
        self.ready()

    def kill(self) -> None:
        """SIGKILL to the app, as the out-of-memory killer does, then to the driver with its web processes."""
        for exe in Path("/proc").glob("[0-9]*/exe"):
            try:
                if os.readlink(exe) == self.app:
                    os.kill(int(exe.parent.name), signal.SIGKILL)
            except OSError:
                pass
        try:
            os.killpg(self.drv.pid, signal.SIGKILL)
        except ProcessLookupError:
            pass
        self.drv.wait()
        time.sleep(1.5)


def run(app: str, driver: str, timeout: float) -> list[str]:
    """The failures, empty when everything came back."""
    fails = []
    a = None

    def check(what: str, got, want) -> None:
        print(f"{what}: {got}", file=sys.stderr)
        if got != want:
            fails.append(f"{what}: wanted {want}, got {got}")

    with tempfile.TemporaryDirectory(prefix="mzlab-window-reopen-", ignore_cleanup_errors=True) as tmp:
        def env(name: str) -> dict:
            h = Path(tmp) / name
            return dict(os.environ, HOME=str(h), XDG_DATA_HOME=str(h / "data"), XDG_CACHE_HOME=str(h / "cache"), XDG_CONFIG_HOME=str(h / "config"), MZLAB_TEST_DROPPED=str(SAMPLE))
        try:
            files = env("files")
            a = App(app, driver, files, timeout)
            a.d.js_async(OPEN, [str(SAMPLE)], timeout=60)
            a.d.wait(f"{OPENED.format(n=1)} && {SETTLED}", 60)
            a.d.js(WORK)
            a.d.wait(f"nbLast.includes('kept') && ({SAVED})", 20)
            a.kill()
            want = [1, "kept", 1]
            for turn in ("after the kill", "after a kill right after the reopen"):
                a = App(app, driver, files, timeout)
                a.d.wait(SHOWN % "#last-session button", 30)
                a.reloaded("document.querySelector('#last-session button').click()")
                a.d.wait("E.files.length === 1", 30)
                end = time.monotonic() + 10          # the page lists the file first, then fills the panel
                while a.d.js(GOT) != want and time.monotonic() < end:
                    time.sleep(0.2)
                check(turn, a.d.js(GOT), want)
                if turn == "after the kill":
                    a.kill()
            a.reloaded("location.reload()")
            time.sleep(1)
            check("after a plain reload", a.d.js(GOT), want)
            a.kill()

            draw = env("draw")
            a = App(app, driver, draw, timeout)
            a.d.js("document.querySelector('#nav [data-v=draw]').click()")
            a.d.wait(DRAW_DONE, 60)
            a.d.js_async(DRAW, timeout=60)
            a.d.wait("(NB.ket || '').length > 100", 30)
            time.sleep(1)
            a.d.wait(SAVED, 20)
            a.kill()
            a = App(app, driver, draw, timeout)
            a.d.wait(SHOWN % "#last-drawing", 30)
            a.reloaded("document.getElementById('last-drawing').click()")
            a.d.wait(DRAW_DONE, 60)
            time.sleep(1)
            check("atoms of the drawing", a.d.js_async(ATOMS, timeout=60), 7)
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
        print("e2e_window_reopen.py needs Linux (WebKitGTK)", file=sys.stderr)
        return 2
    wm = shutil.which("openbox")
    missing = [p for p in (a.app, a.driver) if not os.access(p, os.X_OK)] + [t for t in ("WebKitWebDriver", "xvfb-run") if not shutil.which(t)] + ([] if wm else ["openbox"])
    if missing:
        print(f"not found or not executable: {', '.join(missing)} (see the module docstring)", file=sys.stderr)
        return 2
    if os.environ.get("MZLAB_WINDOW_REOPEN_SCREEN") != "1":
        os.environ["MZLAB_WINDOW_REOPEN_SCREEN"] = "1"
        cmd = [sys.executable, __file__, *sys.argv[1:]]
        os.execvp("xvfb-run", ["xvfb-run", "-a", "-s", "-screen 0 1500x1000x24", "sh", "-c", f'{wm} >/dev/null 2>&1 & sleep 1; exec "$@"', "sh", *cmd])
    fails = run(os.path.realpath(a.app), a.driver, a.timeout)
    for f in fails:
        print(f"FAIL: {f}", file=sys.stderr)
    print("window reopen: " + ("FAILED" if fails else "ok"))
    return 1 if fails else 0


if __name__ == "__main__":
    raise SystemExit(main())
