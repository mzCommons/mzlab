"""Trial of an updated web part in the REAL app window (Linux, xvfb): the app is started on a data folder that holds an update under
trial (`trial.json`, `web.prev.json`, a small `web/` with its `check.json`), as `update::apply` leaves it.
- good update: the engine boots, the probe of `update_watch.rs` confirms the trial (`trial.json` goes), `web/` stays;
- broken update (its `browser.js` reports a start failure): the app puts the previous version back (`web/` -> `web.bad/`,
  `rolled.json` with reason `failed`) and restarts on it.

    python3 crates/mzlab-desktop/tests/e2e_trial.py [--app target/desktop/mzlab] [--timeout 120]

Needs Linux, the app built with `--features app` after `prepare.py` (its `dist/` is the embedded copy) and xvfb-run. Exit 0 ok, 1 failed, 2 missing tool."""
import argparse
import hashlib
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
DIST = ROOT / "crates" / "mzlab-desktop" / "dist"
IDENT = json.loads((ROOT / "crates" / "mzlab-desktop" / "tauri.conf.json").read_text())["identifier"]


def put(web: Path, rel: str, body: bytes) -> None:
    p = web / rel
    p.parent.mkdir(parents=True, exist_ok=True)
    p.write_bytes(body)


def stage(data: Path, broken: bool) -> None:
    """A data folder as `apply` leaves it: `web/` with a newer manifest (and, when broken, a `browser.js` that fails), its `check.json`, the trial."""
    web = data / "web"
    man = json.loads((DIST / "static" / "manifest.json").read_text())
    man["version"] = "trial-broken" if broken else "trial-good"
    put(web, "static/manifest.json", json.dumps(man).encode())
    if broken:
        js = (DIST / "static" / "browser.js").read_bytes()
        put(web, "static/browser.js", b'window.qqFailed = "load.err.engineStart";\n' + js)
    check = {}
    for p in sorted(web.rglob("*")):
        if p.is_file():
            b = p.read_bytes()
            check[p.relative_to(web).as_posix()] = {"sha256": hashlib.sha256(b).hexdigest(), "size": len(b)}
    put(web, "check.json", json.dumps(check).encode())
    (data / "web.prev.json").write_text(json.dumps({"version": "before", "embedded": True}))
    (data / "trial.json").write_text(json.dumps({"version": man["version"], "starts": 0}))


def wait(cond, timeout: float) -> bool:
    t0 = time.time()
    while time.time() - t0 < timeout:
        if cond():
            return True
        time.sleep(0.5)
    return False


def case(app: str, broken: bool, timeout: float) -> list[str]:
    with tempfile.TemporaryDirectory(prefix="mzlab-trial-", ignore_cleanup_errors=True) as tmp:
        tmp = Path(tmp)
        env = dict(os.environ, HOME=str(tmp), XDG_DATA_HOME=str(tmp / "data"), XDG_CACHE_HOME=str(tmp / "cache"), XDG_CONFIG_HOME=str(tmp / "config"))
        data = tmp / "data" / IDENT
        data.mkdir(parents=True)
        stage(data, broken)
        proc = subprocess.Popen(["xvfb-run", "-a", app], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, start_new_session=True)
        try:
            if broken:
                ok = wait(lambda: (data / "rolled.json").is_file(), timeout)
                if not ok:
                    return ["broken update: no return to the previous version"]
                rolled = json.loads((data / "rolled.json").read_text())
                errs = []
                if rolled != {"from": "trial-broken", "to": "before", "reason": "failed"}:
                    errs.append(f"broken update: rolled.json {rolled}")
                if (data / "web").exists() or not (data / "web.bad").is_dir() or (data / "trial.json").exists():
                    errs.append("broken update: web/ should be set aside in web.bad/ and the trial closed")
                return errs
            ok = wait(lambda: not (data / "trial.json").exists(), timeout)
            if not ok:
                return ["good update: the trial was not confirmed"]
            if not (data / "web" / "check.json").is_file() or (data / "rolled.json").exists():
                return ["good update: web/ should stay and nothing should be rolled back"]
            return []
        finally:
            try:
                os.killpg(proc.pid, signal.SIGTERM)
            except ProcessLookupError:
                pass
            try:
                proc.wait(10)
            except subprocess.TimeoutExpired:
                os.killpg(proc.pid, signal.SIGKILL)
            # a restarted app is a new process outside the group: stop it too
            subprocess.run(["pkill", "-f", f"^{app}"], check=False)


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--app", default=str(ROOT / "target" / "desktop" / "mzlab"))
    ap.add_argument("--timeout", type=float, default=120)
    a = ap.parse_args()
    if not shutil.which("xvfb-run") or not Path(a.app).is_file() or not (DIST / "static" / "manifest.json").is_file():
        print("missing: xvfb-run, the app or dist/ (prepare.py)", file=sys.stderr)
        return 2
    errs = []
    for broken in (False, True):
        t0 = time.time()
        e = case(a.app, broken, a.timeout)
        print(("FAIL " if e else "ok   ") + ("broken" if broken else "good") + f" update ({time.time() - t0:.0f} s)", *e, file=sys.stderr)
        errs += e
    return 1 if errs else 0


if __name__ == "__main__":
    sys.exit(main())
