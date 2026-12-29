"""Flow «This browser», Advanced: a file that Data did not read (an mzML cut short, `<mzML><run>damaged`) is never a file of the run. Its index stays in OPFS, so the live Flow used to
list it as waiting or done with no file open. Flow now leaves it out and names it, with what Data said; a readable file chosen with it still runs. Builds the site and the .wasm of
mzFinder (needs cargo and wasm-bindgen: SKIP without). Run from the repo root: python3 tests_e2e/e2e_flow_refused.py"""
# covers: flow/lazy/flow-fix.js, flow/lazy/flow-live.js, flow/lazy/flow-inspect.js, flow/lazy/flow-button.js, flow/lazy/flow-button-dialog.js, mzlab/web/shell.js
import os, shutil, subprocess, sys, tempfile, threading, urllib.request
from pathlib import Path
from playwright.sync_api import sync_playwright
HERE = Path(__file__).resolve().parent; ROOT = HERE.parent
sys.path.insert(0, str(ROOT / "tools")); sys.path.insert(0, str(HERE)); import lib  # noqa: F401  (patches wait_for_function for the CSP)

step = steps = lib.Steps()

if not (shutil.which("cargo") and shutil.which("wasm-bindgen")):
    print("SKIP cargo and wasm-bindgen are needed to build crates/mzlab-feat-wasm"); sys.exit(0)

tmp = Path(tempfile.mkdtemp(prefix="flow_refused_"))
site = tmp / "site"; env = dict(os.environ, RUNNER_TEMP=str(tmp / "rt"))
subprocess.run([sys.executable, str(ROOT / "tools" / "build_site.py"), "--out", str(site)], check=True)
from lib_sito import add_wasm; add_wasm(site)
from lib import build_feat; build_feat(site / "static", env)
damaged = tmp / "damaged.mzML"; damaged.write_text("<mzML><run>damaged")
good = ROOT / "mzlab" / "web" / "esempi" / "FullScan-0min.mzML"

PORT = lib.free_port()
srv = subprocess.Popen([sys.executable, str(HERE / "servi.py"), str(PORT), str(site)], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
URL = f"http://127.0.0.1:{PORT}/"
for _ in range(100):               # the server answers before the page is asked for
    try: urllib.request.urlopen(URL, timeout=2); break
    except OSError: threading.Event().wait(0.2)
errs = []
# the file names of the scheduler's jobs and the state of the indexes, what Flow believes it runs on
ITEMS = """async () => (await (await fetch('api/flow/sched/jobs', { method: 'POST', body: '{}' })).json()).map(j => j.item).filter(Boolean)"""
NOTES = "[...document.querySelectorAll('.fl-insp .flow-omitted')].map(e => e.textContent)"
try:
    with sync_playwright() as p:
        b = p.chromium.launch()
        def page():
            pg = b.new_context(viewport={"width": 1280, "height": 800}, reduced_motion="reduce").new_page()
            pg.add_init_script("try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');localStorage.setItem('mzlab.admin','1');}catch(_){}")
            pg.on("pageerror", lambda e: errs.append(str(e)))
            pg.goto(URL); pg.wait_for_selector("#drop", timeout=120000); pg.wait_for_function("window.QTOOLS && window.qqReady", timeout=120000)
            return pg
        def open_advanced(pg):
            pg.click('#nav button[data-v="flow"]')
            pg.wait_for_selector("#flow-advanced", state="attached", timeout=120000)
            pg.evaluate("document.getElementById('flow-advanced').click()")
            pg.wait_for_selector(".fl-insp", timeout=120000)
            pg.wait_for_function("window.FLOW && FLOW.live && FLOW.live.state() && FLOW.live.state().sent", timeout=120000)
            pg.evaluate("FLOW.live.state().q")
            lib.frames(pg, 30)

        def alone():
            pg = page()
            pg.set_input_files("#pick", [str(damaged)])
            pg.wait_for_function("window.MZLAB_LOADFAIL && MZLAB_LOADFAIL.size === 1 && UPBUSY === 0", timeout=120000)
            open_advanced(pg)
            items = pg.evaluate(ITEMS)
            assert not [i for i in items if "damaged" in i], items
            panel = pg.evaluate("document.querySelector('.fl-insp').innerText")
            print("PANEL", panel[:400].replace(chr(10), " | "))
            assert "damaged.mzML.mzML" not in panel, panel
            pg.screenshot(path=os.environ.get("MZLAB_SHOT", str(tmp / "alone.png")))
            notes = pg.evaluate(NOTES)
            assert len(notes) == 1 and notes[0].startswith("damaged.mzML is left out: ") and "not opened" in notes[0], notes
            pg.context.close()
        step("a rejected file is no job of Advanced, and the panel names it with the reason", alone)

        def mixed():
            pg = page()
            pg.set_input_files("#pick", [str(damaged), str(good)])
            pg.wait_for_function("window.MZLAB_LOADFAIL && MZLAB_LOADFAIL.size === 1 && UPBUSY === 0 && E.files.some(f => !f.gone && !f._pre)", timeout=180000)
            open_advanced(pg)
            pg.wait_for_function("window.FLOW.live.state() && document.querySelector('.fl-insp')", timeout=60000)
            items = pg.evaluate(ITEMS)
            assert items and all(i == good.name for i in items), items
            notes = pg.evaluate(NOTES)
            assert len(notes) == 1 and notes[0].startswith("damaged.mzML is left out: "), notes
            pg.context.close()
        step("in a mixed batch the readable file runs and the rejected one is named", mixed)

        def page_of_flow():
            pg = page()
            pg.set_input_files("#pick", [str(damaged), str(good)])
            pg.wait_for_function("window.MZLAB_LOADFAIL && MZLAB_LOADFAIL.size === 1 && UPBUSY === 0 && E.files.some(f => !f.gone && !f._pre)", timeout=180000)
            pg.locator("#flow-start").click(timeout=120000)
            note = pg.locator("#flow-review .flow-omitted")
            note.first.wait_for(state="attached", timeout=120000)
            assert note.count() == 1 and note.first.inner_text().startswith("damaged.mzML is left out: "), note.all_inner_texts()
            pg.locator("#flow-review").get_by_role("button", name="Start", exact=True).click()
            pg.wait_for_selector("#flow-review .flow-complete", timeout=300000)
            note.first.wait_for(state="attached", timeout=300000)
            assert note.count() == 1 and note.first.inner_text().startswith("damaged.mzML is left out: "), note.all_inner_texts()
            pg.screenshot(path=os.environ.get("MZLAB_SHOT2", str(tmp / "page.png")))
            pg.context.close()
        step("the page of Flow names the rejected file before Start and on the results", page_of_flow)
        b.close()
finally:
    srv.kill(); shutil.rmtree(tmp, ignore_errors=True)
for s in steps: print(s)
print("page errors:", errs)
sys.exit(1 if any(s[1] != "ok" for s in steps) or errs else 0)
