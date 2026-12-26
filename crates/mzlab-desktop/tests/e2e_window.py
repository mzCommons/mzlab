"""Smoke test of the REAL app window on Linux: the built binary under xvfb, driven through tauri-driver and WebKitWebDriver (WebKitGTK, not Chromium).
e2e_shim.py drives the page in Chromium, so an engine that never starts in the webview (WebKitGTK ships the storage features off) went unseen.
Asserts: the page's engine starts (no load failure such as "this browser is too old"), one synthetic LR mzML opens and its TIC is drawn, dropped folders open as their runs, and the
Draw editor (Ketcher in its frame) starts, the
window buttons drawn by the page (no system title bar on Linux and Windows) are there, minimise / maximise answer (needs a window manager), and Close really closes the window.

    python3 crates/mzlab-desktop/tests/e2e_window.py [--app target/desktop/mzlab] [--driver tauri-driver] [--timeout 180]

Needs Linux, the app built with `--features app`, `tauri-driver`, WebKitWebDriver (package webkit2gtk-driver), xvfb-run and, for the maximise check, a
window manager (package openbox; started here under xvfb, without one the maximise state cannot change and that one check is skipped with a note). Exit 0 ok, 1 failed, 2 missing tool."""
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
from measure_old_pc_app import DRIVER_PORT, OPEN, OPENED, Driver  # noqa: E402

# engine up; a load failure (window.qqFailed, e.g. load.err.oldBrowser) is read on a timeout
READY = "typeof E !== 'undefined' && typeof window.upload === 'function' && window.MZLAB_RUST && document.querySelector('#drop')"
# the chromatogram panel of the opened file holds a drawn trace with a positive top
TIC = "E.panels.some(q => q.type === 'chrom' && q._a && q._a.ymax > 0)"
FAILED_FOR = 10
STATE = "return {failed: window.qqFailed || null, rust: !!window.MZLAB_RUST, storage: !!(navigator.storage && navigator.storage.getDirectory), url: location.href}"


def write_lr(path: Path) -> None:
    import numpy as np
    import dati_sintetici
    dati_sintetici.full_scan(path, 15.0, np.random.default_rng(7))


# the window has no system bar: the header carries the buttons at its right end, and the panels button is its first control
BUTTONS = """const h = document.querySelector('header').getBoundingClientRect(), c = document.getElementById('win-ctl'), t = document.getElementById('sb-toggle');
if (!c || !t) return {missing: true};
const b = [...c.querySelectorAll('button')].map(x => { const r = x.getBoundingClientRect(); return {id: x.id, w: Math.round(r.width), right: Math.round(r.right), top: Math.round(r.top)}; });
return {custom: document.documentElement.classList.contains('desk-custom'), buttons: b, headerRight: Math.round(h.right), toggleLeft: Math.round(t.getBoundingClientRect().left)}"""
MAXIMIZED = "const cb = arguments[arguments.length - 1]; __TAURI__.window.getCurrentWindow().isMaximized().then(cb)"


def check_buttons(d) -> list[str]:
    """The window buttons: present, at the right end of the header, minimise / maximise answer; the Close button is pressed last by the caller."""
    r = d.js(BUTTONS)
    if r.get("missing"):
        return ["no #win-ctl / #sb-toggle in the header"]
    fails = []
    if not r["custom"] or [b["id"] for b in r["buttons"]] != ["win-min", "win-max", "win-cls"]:
        fails.append(f"window buttons wrong: {r}")
    elif abs(r["buttons"][-1]["right"] - r["headerRight"]) > 2 or any(b["w"] < 30 for b in r["buttons"]):
        fails.append(f"window buttons not at the right end of the header: {r}")
    if r["toggleLeft"] > 40:
        fails.append(f"the panels button is not the first control: left {r['toggleLeft']} px")
    if not shutil.which("openbox"):
        print("no window manager (openbox): the maximise check is skipped", file=sys.stderr)
        return fails
    before = d.js_async(MAXIMIZED, timeout=20)
    d.js("document.getElementById('win-max').click()")
    end = time.monotonic() + 8
    while time.monotonic() < end and d.js_async(MAXIMIZED, timeout=20) == before:
        time.sleep(0.3)
    if d.js_async(MAXIMIZED, timeout=20) == before:
        fails.append("the maximise button did not change the state of the window")
    else:
        d.js("document.getElementById('win-max').click()")             # back to the size it had
        end = time.monotonic() + 8                                      # the double click below must find the window restored
        while time.monotonic() < end and d.js_async(MAXIMIZED, timeout=20) != before:
            time.sleep(0.3)
    # a double click on the free part of the header maximises as well (dragging needs a real pointer: not checked here)
    d.js("document.querySelector('header').dispatchEvent(new MouseEvent('dblclick', {bubbles: true}))")
    end = time.monotonic() + 8
    while time.monotonic() < end and d.js_async(MAXIMIZED, timeout=20) == before:
        time.sleep(0.3)
    if d.js_async(MAXIMIZED, timeout=20) == before:
        fails.append("a double click on the header did not maximise the window")
    else:
        d.js("document.querySelector('header').dispatchEvent(new MouseEvent('dblclick', {bubbles: true}))")
    d.js("document.getElementById('win-min').click()")                  # must not throw; the window may be restored by the window manager
    return fails


# Draw: Ketcher's frame started (or the «Ketcher did not start» notice of draw.js, which ends the wait at once)
DRAW_DONE = "(!!(window.TPDraw && TPDraw.ready()) && !document.getElementById('kframe').classList.contains('kwait')) || !document.getElementById('kfail').hidden"


def check_draw(d, timeout: float) -> list[str]:
    """The Draw page: Ketcher starts in the window (an app CSP without 'unsafe-eval' on its frame left «Ketcher did not start»)."""
    d.js("document.querySelector('#nav [data-v=draw]').click()")
    try:
        d.wait(DRAW_DONE, timeout)
    except TimeoutError:
        return [f"Draw did not start in {timeout:.0f} s"]
    if not d.js("return document.getElementById('kfail').hidden"):
        return ["Draw shows «Ketcher did not start»"]
    print("Draw editor ready", file=sys.stderr)
    d.js("document.querySelector('#nav [data-v=data]').click()")
    return []


# three ways out of the page: a link in a new tab, window.open, a plain navigation (`links.rs`)
LINKS = ["https://example.org/mzlab-link-blank", "https://example.org/mzlab-window-open", "https://example.org/mzlab-navigate"]
# a webview opens a new window only for a real click (a scripted click is a blocked pop-up), so the two controls are clicked through WebDriver
GO_OUT = """const [blank, opened] = arguments;
const box = document.createElement('div'); box.id = 'lnk-test';
box.style.cssText = 'position:fixed;left:0;top:0;z-index:2147483647;background:#fff';
const a = document.createElement('a'); a.id = 'lnk-blank'; a.href = blank; a.target = '_blank'; a.rel = 'noopener noreferrer'; a.textContent = 'blank';
const b = document.createElement('button'); b.id = 'lnk-open'; b.textContent = 'open'; b.onclick = () => window.open(opened, '_blank', 'noopener');
for (const e of [a, b]) { e.style.cssText = 'display:inline-block;padding:20px;font-size:20px'; box.appendChild(e); }
document.body.appendChild(box);"""
NAVIGATE = "const [nav] = arguments; const c = document.createElement('a'); c.href = nav; document.body.appendChild(c); c.click(); c.remove();"


def click(d, css: str) -> None:
    """A real pointer click through WebDriver (the page sees a user gesture)."""
    el = d.call("POST", f"/session/{d.sid}/element", {"using": "css selector", "value": css}, 20)
    d.call("POST", f"/session/{d.sid}/element/{next(iter(el.values()))}/click", {}, 20)


def check_links(d, log: Path) -> list[str]:
    """Outside links leave through the system (here MZLAB_OPEN_LOG, the app's test hook, takes the place of the browser) and the window stays on the app."""
    before = d.js("return location.href")
    d.js(GO_OUT, *LINKS[:2])
    click(d, "#lnk-blank")
    click(d, "#lnk-open")
    d.js("document.getElementById('lnk-test').remove()")
    d.js(NAVIGATE, LINKS[2])
    end, seen = time.monotonic() + 10, []
    while time.monotonic() < end:
        seen = log.read_text().split() if log.exists() else []
        if set(LINKS) <= set(seen):
            break
        time.sleep(0.3)
    fails = [f"the link {u} did not reach the system opener (got {seen})" for u in LINKS if u not in seen]
    now = d.js("return location.href")
    if now != before or not d.js(f"return !!({READY})"):
        fails.append(f"the window left the app: {before} -> {now}")
    if not fails:
        print("outside links handed to the system, window still on the app", file=sys.stderr)
    return fails


def check_close(d) -> list[str]:
    """Close ends the window (and the webdriver session with it)."""
    try:
        d.js("document.getElementById('win-cls').click()")
    except (RuntimeError, OSError):
        return []
    end = time.monotonic() + 10
    while time.monotonic() < end:
        try:
            d.js("return 1", timeout=3)
        except (RuntimeError, OSError):
            return []
        time.sleep(0.3)
    return ["the Close button did not close the window"]


# what the shim hears when the system drops something on the window
DROP = """const cb = arguments[arguments.length - 1];
__TAURI__.event.emit('tauri://drag-drop', {paths: arguments[0], position: {x: 300, y: 300}}).then(() => cb('ok'), e => cb(String(e)))"""
NAMES = "return ST.files.map(f => f.name)"


def write_folders(tmp: Path) -> list[Path]:
    """What check_folders drops: an Agilent .D, a folder with two files of one name in two places, a path that is not there."""
    import agilent_sintetico
    agilent_sintetico.write(tmp, "run1.D")
    plain = tmp / "campaign"
    for sub in ("a", "b"):
        (plain / sub).mkdir(parents=True)
        write_lr(plain / sub / "same.mzML")
    return [tmp / "run1.D", plain, tmp / "not there.mzML"]


def check_folders(d, paths: list[Path], timeout: float) -> list[str]:
    """A dropped folder opens as its runs, not as its single files, and a path that cannot be read is named."""
    if (r := d.js_async(DROP, [str(p) for p in paths], timeout=timeout)) != "ok":
        return [f"the drop event was refused: {r!r}"]
    want = ["run1.mzML", "same.mzML", "same (b).mzML"]
    try:
        d.wait(f"UPBUSY === 0 && {want!r}.every(n => ST.files.some(f => f.name === n && f.size > 0))", timeout)
        d.wait("document.body.innerText.includes('not there.mzML')", 10)
    except TimeoutError:
        return [f"dropped folders: rows {d.js(NAMES)}, wanted {want} and a notice for the missing file"]
    return []


def write_pointed(tmp: Path, home: Path) -> None:
    """The remembered folder («Open folder») of this run, as the app keeps it: a .D one level down."""
    import agilent_sintetico
    agilent_sintetico.write(tmp / "pointed" / "series", "run2.D")
    settings = home / "data" / "io.github.freeesta.mzlab"
    settings.mkdir(parents=True)
    (settings / "config.json").write_text(json.dumps({"dati": str(tmp / "pointed")}), encoding="utf-8")


def check_pointed(d, timeout: float) -> list[str]:
    """A .D of the remembered folder opens as one run, not as one of its members."""
    row = "[...document.querySelectorAll('#cartbody .cprow')].find(e => e.textContent.includes('run2.D'))"
    try:
        d.js("STATO.aggiunta(true, 'test'); applyView()")
        d.wait(row, 20)
        d.js(row + ".click()")
        d.wait("UPBUSY === 0 && ST.files.some(f => f.name === 'run2.mzML' && f.size > 0)", timeout)
    except TimeoutError:
        seen = d.js("return [document.getElementById('cartbody')?.innerText, document.getElementById('cartinfo')?.innerText, document.getElementById('unopen')?.innerText]")
        return [f"a .D of the remembered folder did not open: rows {d.js(NAMES)}, list {seen}"]
    return []


def run(app: str, driver: str, timeout: float) -> list[str]:
    """The failures, empty when the window passed."""
    with tempfile.TemporaryDirectory(prefix="mzlab-window-", ignore_cleanup_errors=True) as tmp:
        tmp = Path(tmp)
        lr = tmp / "FullScan-smoke.mzML"
        write_lr(lr)
        folders = write_folders(tmp)
        home = tmp / "home"
        write_pointed(tmp, home)
        env = dict(os.environ, HOME=str(home), XDG_DATA_HOME=str(home / "data"), XDG_CACHE_HOME=str(home / "cache"), XDG_CONFIG_HOME=str(home / "config"), MZLAB_OPEN_LOG=str(tmp / "opened.log"), MZLAB_TEST_DROPPED=os.pathsep.join(map(str, [lr, *folders])))
        log = open(tmp / "driver.log", "w+b")
        drv = subprocess.Popen([driver, "--port", str(DRIVER_PORT)], env=env, stdout=log, stderr=subprocess.STDOUT, start_new_session=True)
        d, fails, t0 = Driver(DRIVER_PORT), [], time.monotonic()
        try:
            time.sleep(1.5)
            d.start([app])
            # a load failure still shown FAILED_FOR seconds later ends the wait (the page may fail once before the reload that turns the storage on)
            try:
                d.wait(f"({READY}) || (window.qqFailed && (window.__smokeFail = window.__smokeFail || Date.now()) < Date.now() - {FAILED_FOR * 1000})", timeout)
            except TimeoutError:
                pass
            if not d.js(f"return !!({READY})"):
                return [f"the engine did not start: {d.js(STATE)}"]
            print(f"engine ready in {time.monotonic() - t0:.1f} s", file=sys.stderr)
            # the file is "dropped" at start (MZLAB_TEST_DROPPED): it registers once, a path never dropped not at all (src/dropped.rs)
            r = d.js_async(OPEN, [str(lr), str(tmp / "driver.log")], timeout=timeout)
            if r != 1:
                return [f"register_paths answered {r!r}"]
            if (r := d.js_async(OPEN, [str(lr)], timeout=timeout)) != 0:
                return [f"a path dropped once registered twice: {r!r}"]
            try:
                d.wait(OPENED.format(n=1) + " && " + TIC, timeout)
                print(f"file open and TIC drawn in {time.monotonic() - t0:.1f} s", file=sys.stderr)
            except TimeoutError:
                fails.append(f"the LR file did not open with its TIC in {timeout:.0f} s: {d.js(STATE)}")
            if not fails:
                fails += check_folders(d, folders, min(timeout, 60))
            if not fails:
                fails += check_pointed(d, min(timeout, 60))
            if not fails:
                fails += check_draw(d, timeout)
            if not fails:
                fails += check_links(d, tmp / "opened.log")
            if not fails:
                fails += check_buttons(d)
                if not fails:
                    fails += check_close(d)
            return fails
        except (RuntimeError, OSError) as e:
            return [f"{type(e).__name__}: {str(e)[:300]}"]
        finally:
            d.quit()
            os.killpg(drv.pid, signal.SIGKILL)
            drv.wait()
            if fails or time.monotonic() - t0 > timeout:
                log.seek(0)
                sys.stderr.write(log.read()[-4000:].decode(errors="replace"))
            log.close()


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--app", default=str(ROOT / "target/desktop/mzlab"))
    ap.add_argument("--driver", default=shutil.which("tauri-driver") or str(Path.home() / ".cargo/bin/tauri-driver"))
    ap.add_argument("--timeout", type=float, default=180)
    a = ap.parse_args()
    if not sys.platform.startswith("linux"):
        print("e2e_window.py needs Linux (WebKitGTK)", file=sys.stderr)
        return 2
    if not os.environ.get("DISPLAY"):
        wm = shutil.which("openbox")
        cmd = [sys.executable, __file__, *sys.argv[1:]]
        # the window manager runs for the life of the screen: maximise and minimise are its work
        os.execvp("xvfb-run", ["xvfb-run", "-a", "-s", "-screen 0 1500x1000x24", "sh", "-c", (f"{wm} >/dev/null 2>&1 & sleep 1; " if wm else "") + 'exec "$@"', "sh", *cmd])
    missing = [p for p in (a.app, a.driver) if not os.access(p, os.X_OK)] + ([] if shutil.which("WebKitWebDriver") else ["WebKitWebDriver"])
    if missing:
        print(f"not found or not executable: {', '.join(missing)} (see the module docstring)", file=sys.stderr)
        return 2
    fails = run(os.path.realpath(a.app), a.driver, a.timeout)
    for f in fails:
        print(f"FAIL: {f}", file=sys.stderr)
    print("app window: " + ("FAILED" if fails else "ok"))
    return 1 if fails else 0


if __name__ == "__main__":
    raise SystemExit(main())
