"""Start check of the REAL app window on Linux, Windows and macOS: the built binary opens four synthetic LR mzML files given on its command line and, with
MZLAB_SMOKE set, reports whether the page's engine started and the file's TIC was drawn (crates/mzlab-desktop/src/smoke.rs), then quits.
With MZLAB_SMOKE_FLOW as well it runs Flow on those files first (crates/mzlab-desktop/src/smoke_flow.rs) and the report says how each group ended.
The same start follows one outside link of each kind (`_blank`, `window.open`, plain navigation; MZLAB_OPEN_LOG, so no browser starts): all three
must reach the system opener and the page stay the app. On macOS (and on the Windows CI runner) a second start then checks that the window fills
the work area although `window.json` holds a small one shifted down, and a third that a window pushed off the screen comes back (Linux has e2e_window_state.py). On Windows the first start also checks
the title bar (`check_caption`), on macOS the place of the window buttons (`check_lights`).
No WebDriver, so it also runs on macOS, where none reaches WKWebView; e2e_window.py drives the Linux window through tauri-driver.

    python3 crates/mzlab-desktop/tests/e2e_smoke.py --app PATH [--timeout 180] [--site DIR]

--site DIR (the gate of pages.yml): the built site is served on 127.0.0.1 and applied by the app as an update before the check (MZLAB_SMOKE_WEB),
so a new site is tried in an existing binary; a binary older than that variable checks only its own page and the run says so (warning, exit 0).

PATH: the binary (Linux target/desktop/mzlab, Windows target/desktop/mzlab.exe) or a macOS .app bundle (its Contents/MacOS binary is used).
Linux without DISPLAY runs itself under xvfb-run. Exit 0 ok, 1 failed, 2 missing app."""
import argparse
import functools
import http.server
import json
import threading
import os
import platform
import subprocess
import sys
import tempfile
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "tools"))


IDENT = "io.github.freeesta.mzlab"
FILES = 4  # synthetic files opened together: the times below are for this set


def write_lr(path: Path, seed: int = 7) -> None:
    import numpy as np
    import dati_sintetici
    dati_sintetici.full_scan(path, 15.0, np.random.default_rng(seed))


def report_times(r: dict, took: float) -> None:
    """One line on stderr and, on CI, a row in the job summary: where the time goes on this system (not a gate)."""
    t = r.get("times")
    if not t:
        return
    ready, op, eng = t["ready_ms"], t["open_ms"], t["engine_ms"]
    print(f"times: page ready {ready:.0f} ms, {FILES} files open {op:.0f} ms, engine busy {eng:.0f} ms of it, {took:.1f} s in all", file=sys.stderr)
    summary = os.environ.get("GITHUB_STEP_SUMMARY")
    if summary:
        with open(summary, "a", encoding="utf-8") as f:
            f.write(f"### App start times ({os.environ.get('RUNNER_OS', sys.platform)}, synthetic data)\n\n"
                    f"| page ready | {FILES} files open | engine busy while they open |\n|---|---|---|\n"
                    f"| {ready / 1000:.2f} s | {op / 1000:.2f} s | {eng / 1000:.2f} s |\n\n")


LINKS = [f"https://example.org/mzlab-{k}" for k in ("blank", "window", "plain")]
RESTORED = (900, 640)  # logical size written for the second start: not the first-start size (maximised), inside any runner screen


def check_links(state: dict, log: Path) -> list[str]:
    got = log.read_text(encoding="utf-8").split() if log.exists() else []
    print(f"outside links handed to the system: {got}", file=sys.stderr)
    fails = [f"the link did not reach the system opener: {u}" for u in LINKS if u not in got]
    if "example.org" in state.get("url", ""):
        fails.append(f"the window left the app: {state['url']}")
    return fails


def check_flow(f: dict | None) -> list[str]:
    """The Flow batch the page ran on the open files: every group complete, with a table that has rows."""
    if f is None:
        return ["the report carries no Flow run"]
    if f.get("skipped"):                   # a local folder may hold no plan module; CI builds it, so there its absence is a failure
        if os.environ.get("GITHUB_ACTIONS") == "true":
            return [f"Flow not run: {f['skipped']} (the job builds that module: see desktop.yml)"]
        print(f"Flow not run: {f['skipped']}")
        return []
    if f.get("error"):
        # the probe of the engine route goes with it: a route that already answers the page says where the fault is
        return [f"Flow did not finish: {f['error']} | engine route: {json.dumps(f.get('route'))}"]
    if f.get("schema") != "flowbatch/1":
        return [f"the Flow answer is not flowbatch/1: {json.dumps(f)}"]
    groups = f.get("groups") or []
    bad = [g for g in groups if g.get("state") != "complete"]
    empty = [g for g in groups if not g.get("rows") or not g.get("bytes")]
    if f.get("inputs") != FILES or f.get("unreadable"):
        return [f"Flow did not take the {FILES} open files: {json.dumps(f)}"]
    if not groups or len(groups) != f.get("planned"):
        return [f"Flow ran {len(groups)} groups of {f.get('planned')} planned: {json.dumps(f)}"]
    fails = []
    if bad:
        fails.append(f"group not complete: {json.dumps(bad)}")
    if empty:
        fails.append(f"group with an empty table: {json.dumps(empty)}")
    return fails


def check_caption(c: dict | None) -> list[str]:
    """Windows: the title bar the page draws and the window of the app over its maximise button (src/caption_win.rs): same place in physical pixels before and
    after a press on it, answered as a maximise button, the bar dimmed while the window is not active, the system menu opens."""
    print(f"title bar: {json.dumps(c)}", file=sys.stderr)
    if not c or c.get("error"):
        return [f"the title bar check did not run: {c}"]
    fails = []
    for page, window, when in (("page", "window", "at the start"), ("page2", "window2", "after a press on it")):
        w = c.get(window) or {}
        if not w.get("at") or any(abs(a - b) > 1 for a, b in zip(w["at"], c[page])):
            fails.append(f"the window over the maximise button is not on it {when}: window {w.get('at')}, page {c[page]}, on the button: {c.get('under')}, helper off: {w.get('off')}")
        elif not w.get("max"):
            fails.append(f"the window over the maximise button does not answer as a maximise button {when}")
    said = {"clicked": "a press on the maximise button did not reach the page", "back": "a second press did not bring the window back",
            "idle": "the bar is not dimmed while the window is not active", "active": "the bar stays dimmed in the active window",
            "menu": "the system menu did not open"}
    return fails + [text for key, text in said.items() if not c.get(key)]


def data_folder(app: Path, home: Path) -> Path:
    """Where the app keeps its settings: `data/` beside a portable program (src/portable.rs), else the app's folder: in the throwaway HOME, on Windows of the runner."""
    if (app.parent / "portable").is_file():
        return app.parent / "data"
    if sys.platform == "win32":
        return Path(os.environ["APPDATA"]) / IDENT
    return home / ("Library/Application Support" if sys.platform == "darwin" else "data") / IDENT


def launch(app: Path, files: list[Path], env: dict, limit: float) -> tuple[int | None, str]:
    """One start of the app until it quits: exit code and end of stderr. A start still alive after `limit` s is ended: code None, and on macOS the
    stacks of its main thread, because a window that hangs leaves no other trace."""
    # a file and not a pipe: a process of the web view that outlives the app (or its end) keeps a pipe open, and the wait for its end has no limit
    with tempfile.TemporaryFile() as log:
        tail = lambda: (log.seek(0), log.read()[-4000:].decode(errors="replace"))[1]  # noqa: E731
        p = subprocess.Popen([str(app), *map(str, files)], env=env, stdout=subprocess.DEVNULL, stderr=log)
        try:
            return p.wait(timeout=limit), tail()
        except subprocess.TimeoutExpired:
            stacks = ""
            if sys.platform == "darwin":
                out = Path(env["MZLAB_SMOKE"]).with_suffix(".sample")
                subprocess.run(["sample", str(p.pid), "1", "-file", str(out)], capture_output=True, timeout=60)
                stacks = out.read_text(encoding="utf-8", errors="replace")[:12000] if out.exists() else "no stacks"
            if sys.platform == "win32":          # the processes of the web view as well: they hold files that the next step needs
                subprocess.run(["taskkill", "/T", "/F", "/PID", str(p.pid)], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, timeout=60, check=False)
            p.kill()
            p.wait(timeout=60)
            return None, tail() + stacks


def check_lights(state: dict) -> list[str]:
    """macOS: the three window buttons are level with the controls of the header and clear of them, after everything that lays the title bar out again (src/smoke_lights.js)."""
    seen = state.get("lights")
    if state.get("lightsError") or not seen:
        return [f"the window buttons were not checked: {state.get('lightsError')}, {json.dumps(seen)}"]
    for s in seen:
        print(f"window buttons: {json.dumps(s)}", file=sys.stderr)
    bad = [f"{s['name']}: {s['error']}" for s in seen if "error" in s]
    for s in seen:
        if s.get("skip") or "error" in s:
            continue
        if not s["at"] or any(abs(y - s["line"]) > 1 for _, y in s["at"]):
            bad.append(f"{s['name']}: the window buttons are at {s['at']}, the controls of the header at {s['line']:.1f}")
        elif s["at"][2][0] + 7 / s["zoom"] + 8 > s["first"]:
            bad.append(f"{s['name']}: the last window button at {s['at'][2][0]:.1f} touches the first control at {s['first']:.1f}")
    names = {s["name"] for s in seen}
    if not {"start", "zoom in", "zoom out", "tall header", "full screen and back", "still"} <= names:
        bad.append(f"checks missing: {sorted(names)}")
    still = seen[-1]
    if still.get("moves", 0) - still.get("before", 0) > 2:
        bad.append(f"the window buttons are moved again and again with nothing happening: {still}")
    return bad


def check_place(w: dict | None, pushed: bool) -> list[str]:
    """Where the window ended (src/window_keep/check.rs), in physical pixels: its visible part on the work area, and the small window under it kept and all on the screen.
    `pushed`: the app was asked to push its own window down once, so it must also have put it back."""
    print(f"window{' pushed down' if pushed else ''}: {json.dumps(w)}", file=sys.stderr)
    if not w:
        return ["the report does not say where the window is"]
    edges = lambda r: (r["x"], r["y"], r["x"] + r["w"], r["y"] + r["h"])  # noqa: E731
    k, work, under = w["scale"], edges(w["work"]), edges(w["restored"])
    fails = []
    if not w["maximized"] or any(abs(a - b) > 12 * k for a, b in zip(edges(w["frame"]), work)):
        fails.append(f"the window is not on the work area of its screen: {w}")
    if pushed and not w["fixes"]:
        fails.append("the window pushed off the screen was not put back")
    if any(abs(w["restored"][side] - want * k) > 4 * k for side, want in zip("wh", RESTORED)):
        fails.append(f"the restore button does not give the kept size {list(RESTORED)}: {w}")
    # Windows counts the unseen resize borders in the outer position
    if under[0] < work[0] - 16 * k or under[1] < work[1] - 16 * k or under[2] > work[2] + 16 * k or under[3] > work[3] + 16 * k:
        fails.append(f"the restored window hangs off the screen: {w}")
    return fails


def check_window(app: Path, lr: Path, env: dict, home: Path, report: Path, timeout: float, own: bool = True, pushed: bool = False) -> list[str]:
    """Another start with a small normal window written in `window.json`, shifted down so that it hangs off the bottom of the screen: the window still fills the screen.
    `own`: the binary is of this source and reports its place (the gate of pages.yml runs a published one). `pushed`: the maximised window is itself pushed down once after the start."""
    f = data_folder(app, home) / "window.json"
    if not f.exists():
        return ["the first start wrote no window.json"]
    saved = json.loads(f.read_text(encoding="utf-8"))
    print(f"window.json after the first start: {json.dumps(saved)}", file=sys.stderr)
    scale = saved["scale"]
    saved["normal"].update(y=saved["normal"]["y"] + round(RESTORED[1] * scale * 0.7), w=round(RESTORED[0] * scale), h=round(RESTORED[1] * scale))
    saved.update(maximized=False, fullscreen=False)
    f.write_text(json.dumps(saved), encoding="utf-8")
    report.unlink()
    env = {k: v for k, v in env.items() if k not in ("MZLAB_OPEN_LOG", "MZLAB_SMOKE_WEB")} | {"MZLAB_SMOKE_FILES": "1", "MZLAB_SMOKE_WINDOW": "1"}
    if pushed:
        env["MZLAB_SMOKE_SHIFT"] = "1"
    t0 = time.monotonic()
    code, tail = launch(app, [lr], env, timeout + 60)
    if code is None:
        return [f"the second start did not quit within {timeout + 60:.0f} s (report written: {report.exists()}); stderr tail:\n{tail}"]
    if not report.exists():
        return [f"no report from the second start (exit code {code} after {time.monotonic() - t0:.1f} s); stderr tail:\n{tail}"]
    state = json.loads(report.read_text(encoding="utf-8"))["state"]
    inner, avail = state["inner"], state["avail"]
    print(f"page size at the second start: {inner}, screen without its bars {avail}, window.json {list(RESTORED)}", file=sys.stderr)
    # Windows keeps a few pixels of the resize frame around a maximised window
    if any(abs(a - b) > 16 for a, b in zip(inner, avail)):
        return [f"the window does not fill the screen: page {inner}, screen {avail}"]
    return check_place(state.get("window"), pushed) if own else []


def check_start_again(app: Path, lr: Path, env: dict, report: Path, timeout: float) -> list[str]:
    """A start whose page does not get one of its first scripts, twice: the page starts again by itself (shim/start-again.js) and opens the file."""
    report.unlink()
    env = {k: v for k, v in env.items() if k not in ("MZLAB_OPEN_LOG", "MZLAB_SMOKE_FLOW")} | {"MZLAB_SMOKE_FILES": "1", "MZLAB_SMOKE_LOSE": "2:/static/i18n.js"}
    code, tail = launch(app, [lr], env, timeout + 60)
    if not report.exists():
        return [f"no report from the start without a script (exit code {code}); stderr tail:\n{tail}"]
    r = json.loads(report.read_text(encoding="utf-8"))
    print(f"start without a script: {json.dumps(r)}", file=sys.stderr)
    if code != 0 or not r["ok"] or r["state"].get("lost") != 2:
        return [f"the page did not start again after it lost a script: exit code {code}, {json.dumps(r)}; stderr tail:\n{tail}"]
    return []


def check_recent(data: Path, files: list[Path]) -> list[str]:
    """The files given from outside the window are the first entry of the Recent list (`recent.json` of the app's data folder)."""
    f = data / "recent.json"
    first = json.loads(f.read_text(encoding="utf-8"))[:1] if f.exists() else []
    got = sorted(Path(p).name for e in first for p in e["paths"])
    return [] if got == sorted(p.name for p in files) else [f"the files opened from outside are not first in the Recent list: {got}"]


def missing_links(files: list[Path], limit: float = 10) -> list[str]:
    """The links to `files` that are not in the recent files of Windows after `limit` seconds."""
    folder = Path(os.environ["APPDATA"]) / "Microsoft" / "Windows" / "Recent"
    want, end = {f.name + ".lnk" for f in files}, time.monotonic() + limit
    while True:
        lost = want - {p.name for p in folder.glob("*.lnk")}
        if not lost or time.monotonic() > end:
            return sorted(lost)
        time.sleep(0.5)


def windows_keeps_links() -> bool:
    """Whether this Windows makes a link when a program other than mzLab gives it a file: the one of the ARM64 runner never does."""
    import ctypes
    with tempfile.TemporaryDirectory() as d:
        f = Path(d) / f"control-{os.getpid()}.mzML"
        f.write_text("x")
        ctypes.windll.ole32.CoInitializeEx(None, 2)
        ctypes.windll.shell32.SHAddToRecentDocs(3, ctypes.c_wchar_p(str(f)))
        return not missing_links([f])


def check_jump_list(files: list[Path]) -> list[str]:
    """Windows: the same files went to the system's own recent files (src/recent_os.rs), from which the jump list of the taskbar button is made.
    On ARM64 a missing link counts only if Windows makes one for another program; on x64 it always counts."""
    lost = missing_links(files)
    if lost and platform.machine().upper() == "ARM64" and not windows_keeps_links():
        print("recent files of Windows: NOT CHECKED, this Windows makes no link for any program")
        return []
    return [f"files missing from the recent files of Windows: {lost}"] if lost else []


def binary(app: Path) -> Path:
    if app.suffix == ".app":
        found = sorted((app / "Contents" / "MacOS").glob("*"))
        return found[0] if found else app
    return app


def serve(site: Path) -> tuple[http.server.ThreadingHTTPServer, str]:
    """The site on a free loopback port, quietly."""
    class Quiet(http.server.SimpleHTTPRequestHandler):
        def log_message(self, *a):
            pass
    srv = http.server.ThreadingHTTPServer(("127.0.0.1", 0), functools.partial(Quiet, directory=str(site)))
    threading.Thread(target=srv.serve_forever, daemon=True).start()
    return srv, f"http://127.0.0.1:{srv.server_address[1]}/"


def run(app: Path, timeout: float, site: Path | None = None) -> list[str]:
    """The failures, empty when the window passed."""
    # a web process that is still closing can write its shader cache while the folder goes away
    with tempfile.TemporaryDirectory(prefix="mzlab-smoke-", ignore_cleanup_errors=True) as tmp:
        tmp = Path(tmp)
        lrs = [tmp / f"FullScan-smoke-{i}.mzML" for i in range(FILES)]
        report, home = tmp / "report.json", tmp / "home"
        for i, lr in enumerate(lrs):
            write_lr(lr, 7 + i)
        # an empty profile where the system honours the variables (Linux, macOS); the Windows runner starts empty anyway
        env = dict(os.environ, MZLAB_SMOKE=str(report), MZLAB_SMOKE_TIMEOUT=str(int(timeout)), MZLAB_SMOKE_FILES=str(FILES), HOME=str(home),
                   XDG_DATA_HOME=str(home / "data"), XDG_CACHE_HOME=str(home / "cache"), XDG_CONFIG_HOME=str(home / "config"),
                   MZLAB_OPEN_LOG=str(tmp / "open.log"))
        if not site:          # the gate of pages.yml runs a published binary that may know nothing of Flow in the check
            env["MZLAB_SMOKE_FLOW"] = "1"
        if sys.platform == "win32":
            env.pop("HOME")
        srv = None
        if site:
            srv, env["MZLAB_SMOKE_WEB"] = serve(site)
        t0 = time.monotonic()
        try:
            code, tail = launch(app, lrs, env, timeout + 60)
        finally:
            if srv:
                srv.shutdown()
        took = time.monotonic() - t0
        if code is None:
            return [f"the app did not quit within {timeout + 60:.0f} s (report written: {report.exists()}); stderr tail:\n{tail}"]
        if not report.exists():
            return [f"no report (exit code {code} after {took:.1f} s); stderr tail:\n{tail}"]
        r = json.loads(report.read_text(encoding="utf-8"))
        print(f"report after {took:.1f} s: {json.dumps(r)}", file=sys.stderr)
        report_times(r, took)
        if not r.get("ok") or code != 0:
            return [f"exit code {code}, report {json.dumps(r)}; stderr tail:\n{tail}"]
        if site:
            want = json.loads((site / "static" / "manifest.json").read_text(encoding="utf-8"))["version"]
            if "web" not in r:
                print("::warning::this binary predates MZLAB_SMOKE_WEB: only its own page was checked, not the new site", file=sys.stderr)
            elif r["web"] != want:
                return [f"the site was not applied: report web {r['web']!r}, site version {want!r}"]
        state = r["state"]
        if "links" not in state:
            # only the gate of pages.yml runs an older binary, whose probe has neither check
            return [] if site else ["the report carries no links check"]
        fails = check_links(state, tmp / "open.log")
        if not site:
            fails += check_flow(state.get("flow"))
        if sys.platform == "darwin" and not site:
            fails += check_lights(state)
        if sys.platform == "win32" and not site:
            fails += check_caption(state.get("caption"))
            fails += check_jump_list(lrs)
        if not site:          # that gate runs the published binary, which may be older than the note
            fails += check_recent(data_folder(app, home), lrs)
        if sys.platform == "darwin" or (sys.platform == "win32" and os.environ.get("GITHUB_ACTIONS")):
            fails += check_window(app, lrs[0], env, home, report, timeout, own=not site)
            if not site:
                fails += check_window(app, lrs[0], env, home, report, timeout, pushed=True)
        if not site:
            fails += check_start_again(app, lrs[0], env, report, timeout)
        return fails


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--app", required=True, type=Path)
    ap.add_argument("--timeout", type=float, default=180)
    ap.add_argument("--site", type=Path, help="built site to apply as an update first (pages.yml gate)")
    a = ap.parse_args()
    if sys.platform.startswith("linux") and not os.environ.get("DISPLAY"):
        os.execvp("xvfb-run", ["xvfb-run", "-a", "-s", "-screen 0 1500x1000x24", sys.executable, __file__, *sys.argv[1:]])
    app = binary(a.app.resolve())
    if not app.is_file() or not os.access(app, os.X_OK):
        print(f"not found or not executable: {app}", file=sys.stderr)
        return 2
    site = a.site.resolve() if a.site else None
    if site and not (site / "static" / "manifest.json").is_file():
        print(f"no static/manifest.json in {site}", file=sys.stderr)
        return 2
    fails = run(app, a.timeout, site)
    for f in fails:
        print(f"FAIL: {f}", file=sys.stderr)
    print("app start check: " + ("FAILED" if fails else "ok"))
    return 1 if fails else 0


if __name__ == "__main__":
    raise SystemExit(main())
