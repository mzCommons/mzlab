"""What the user chooses for the files in the Files step of Flow (#8495), with the real engine: a file left out stays out of the run of Advanced too, one opened later goes in; a time comes back with
its role; the ticks of the side list choose the files in Flow and the charts in Data, each its own; Ctrl+Z takes back a role or a time changed there. The files are the example runs under invented names.
Builds the site and the .wasm (needs cargo and wasm-bindgen: SKIP without). Run from the repo root: python3 tests_e2e/e2e_flow_files_choice.py"""
# covers: flow/lazy/flow-button-canvas.js, flow/lazy/flow-button-files.js, flow/lazy/flow-button-ticks.js, flow/lazy/flow-button-roles.js, flow/lazy/flow-button.js, flow/lazy/flow-live.js, flow/lazy/flow-samples.js, mzlab/web/history.js
import os, re, shutil, subprocess, sys, tempfile, threading, urllib.request
from pathlib import Path
from playwright.sync_api import expect, sync_playwright
HERE = Path(__file__).resolve().parent; ROOT = HERE.parent
sys.path.insert(0, str(ROOT / "tools")); sys.path.insert(0, str(HERE)); import lib
lib.AUTO_TIMES = False      # the raw proposals

step = steps = lib.Steps()

if not (shutil.which("cargo") and shutil.which("wasm-bindgen")):
    print("SKIP cargo and wasm-bindgen are needed to build crates/mzlab-feat-wasm"); sys.exit(0)

tmp = Path(tempfile.mkdtemp(prefix="flow_files_choice_"))
site = tmp / "site"
subprocess.run([sys.executable, str(ROOT / "tools" / "build_site.py"), "--out", str(site)], check=True)
from lib_sito import add_wasm; add_wasm(site)
from lib import build_feat; build_feat(site / "static", dict(os.environ, RUNNER_TEMP=str(tmp / "rt")))

NAMES = ["C0_Lamp.mzML", "C2_Lamp.mzML", "C5_Lamp.mzML"]; D = "C9_Lamp.mzML"
for k, name in enumerate([*NAMES, D]):      # a byte more in each, or the page takes them for copies
    (tmp / name).write_bytes((ROOT / "mzlab" / "web" / "esempi" / ("HRMS-10min.mzML" if k else "HRMS-0min.mzML")).read_bytes() + b"\n" * k)
A, B, C = NAMES
PORT = lib.free_port()
srv = subprocess.Popen([sys.executable, str(HERE / "servi.py"), str(PORT), str(site)], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
errs = []
URL = f"http://127.0.0.1:{PORT}/"
for _ in range(100):
    try: urllib.request.urlopen(URL, timeout=2); break
    except OSError: threading.Event().wait(0.2)

try:
    with sync_playwright() as p:
        b = p.chromium.launch()
        def page(names):
            """A browser with a storage of its own, on the Flow page, with these files open and their list open."""
            pg = b.new_context(viewport={"width": 1280, "height": 900}, reduced_motion="reduce").new_page(); pg.set_default_timeout(60000)
            pg.add_init_script("try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');sessionStorage.setItem('mzlab.coiReload','1')}catch(_){}")
            pg.on("pageerror", lambda e: errs.append(str(e)))
            pg.goto(URL); pg.wait_for_selector("#drop", state="attached"); add(pg, names)
            pg.locator("#flow-start").click(); pg.locator(".flow-files summary").first.click()
            return pg
        def add(pg, names): pg.set_input_files("#pick", [str(tmp / n) for n in names]); lib.loaded(pg)
        role = lambda pg, n: pg.get_by_label(f"Role of {n}")
        minutes = lambda pg, n: pg.get_by_label(f"Time of {n}, in minutes")
        def row(pg, n, want): got = pg.evaluate("n => { const f = ST.files.find(x => x.name === n); return [f.role, f.time ?? null]; }", n); assert got == want, got

        def times():
            pg = page(NAMES)
            role(pg, C).select_option("blank"); expect(minutes(pg, C)).to_be_hidden()
            role(pg, C).select_option("sample"); expect(minutes(pg, C)).to_have_value("5"); row(pg, C, ["sample", 5])
            pg.context.close()
        step("a file keeps its time when its role goes to blank and back", times)

        def ticks():
            pg = page(NAMES); review = pg.locator("#flow-review"); start = review.get_by_role("button", name="Start", exact=True); summary = review.locator(".flow-files > summary")
            side = lambda n: pg.locator("#flst .fl", has_text=n[:-5]).first.locator("input[data-k]")
            own = lambda n: review.get_by_role("checkbox", name=n, exact=True)
            shown = lambda: pg.evaluate("E.files.map(f => [fileBase(f.file), !!f.vis])")
            charts = shown(); assert sum(v for _, v in charts) < len(charts), charts      # Data opens with one file in the charts
            for n in NAMES: expect(side(n)).to_be_checked()                                # Flow takes them all
            expect(side(B)).to_have_attribute("aria-label", f"Use {B} in Flow"); expect(summary).to_have_text("All 3 open files")
            side(B).uncheck(); expect(own(B)).not_to_be_checked(); expect(summary).to_have_text("2 of 3 open files"); expect(start).to_be_enabled()
            expect(pg.locator("#flow-step-files")).to_contain_text("2 files")
            own(C).uncheck(); expect(side(C)).not_to_be_checked(); expect(summary).to_have_text("1 of 3 open files")
            group = pg.locator("#flst .gall").first; assert group.evaluate("c => c.indeterminate")
            group.check(); expect(summary).to_have_text("All 3 open files"); expect(own(C)).to_be_checked()
            side(A).click(); side(C).click(modifiers=["Shift"]); expect(summary).to_have_text("0 of 3 open files"); expect(start).to_be_disabled()
            review.get_by_role("button", name="Reset", exact=True).click(); expect(summary).to_have_text("All 3 open files"); expect(side(A)).to_be_checked()
            side(B).uncheck(); assert shown() == charts, "a tick in Flow changed the charts"
            pg.locator('#nav button[data-v="data"]').click(); assert shown() == charts
            for n in NAMES: expect(side(n)).to_be_checked(checked=dict(charts)[n])
            expect(side(B)).to_have_attribute("aria-label", re.compile("^Show or hide"))
            side(B).click(); after = shown(); assert after != charts, "the tick of Data does not work after Flow"
            pg.locator("#flow-start").click(); expect(side(B)).not_to_be_checked(); expect(side(A)).to_be_checked(); expect(summary).to_have_text("2 of 3 open files")
            add(pg, [D]); expect(summary).to_have_text("3 of 4 open files"); expect(side(D)).to_be_checked(); expect(side(B)).not_to_be_checked()
            pg.context.close()
        step("a tick of the side list puts a file in the run in Flow and in the charts in Data, each its own", ticks)

        def keys():
            pg = page(NAMES); time = minutes(pg, B)
            time.fill("7.5"); time.press("Enter"); pg.wait_for_function("n => ST.files.find(x => x.name === n).time === 7.5", arg=B)
            role(pg, C).select_option("blank"); expect(minutes(pg, C)).to_be_hidden()
            role(pg, C).press("Control+z"); expect(role(pg, C)).to_have_value("sample"); expect(minutes(pg, C)).to_have_value("5"); expect(time).to_have_value("7.5")
            time.press("Control+z"); expect(time).to_have_value("2"); row(pg, B, ["sample", 2])
            time.press("Control+Shift+z"); expect(time).to_have_value("7.5"); row(pg, B, ["sample", 7.5])
            time.press("End"); time.press("9"); time.press("Control+z"); expect(time).to_have_value("7.5"); row(pg, B, ["sample", 7.5])      # a text not written yet belongs to the browser
            pg.context.close()
        step("Ctrl+Z takes back a role or a time, one step at a time, and Ctrl+Shift+Z puts it again", keys)

        def canvas():
            pg = page([A, B]); review = pg.locator("#flow-review"); start = review.get_by_role("button", name="Start", exact=True); card = pg.locator('.fln[data-key="import"]')
            runs = lambda name: pg.wait_for_function("n => window.FLOW?.live?.modeOf(n)", arg=name)
            review.get_by_role("checkbox", name=B, exact=True).uncheck(); expect(pg.locator("#flow-step-files")).to_contain_text("1 file"); expect(start).to_be_enabled()
            pg.locator("#flow-advanced").click(); expect(card).to_contain_text("1 of 2 files"); runs(A)
            assert pg.evaluate("n => FLOW.live.modeOf(n)", B) == "", "the run of Advanced reads the file left out"
            add(pg, [C]); pg.evaluate("FLOW.live.change()"); runs(C)      # opened from the canvas
            assert pg.evaluate("n => FLOW.live.modeOf(n)", B) == "", "the file left out came back with the new one"
            pg.context.close()
        step("a file left out in Files is not in the run of Advanced; one opened later is", canvas)
        step("no error in the page", lambda: (_ for _ in ()).throw(AssertionError(errs)) if errs else None)
        b.close()
finally:
    srv.terminate(); srv.wait(); shutil.rmtree(tmp, ignore_errors=True)
for name, result in steps: print((name, result))
sys.exit(any(r != "ok" for _, r in steps))
