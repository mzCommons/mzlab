"""The file list groups files by acquisition mode, the engine's `info.mode`, the same for every maker: a DDA file (MS1 + the MS2 it started) is ONE row in
«DDA» with the maker's name as a suffix of the header, a plain MS1 file is «Full Scan», a triple-quadrupole product-ion file stays «MS2 (Product Ion)»
(not PRM) and an MRM file «MRM». A row carries only the file name: the group header is the one badge of the mode. Examples only (anonymous).
Needs the built site with the .wasm (python3 tools/prepara_sito.py)."""
# covers: mzlab/web/explore.js, mzlab/web/ordine.js, crates/mzlab-core/src/acquisition.rs
import subprocess, sys, threading, urllib.request
from pathlib import Path
from playwright.sync_api import sync_playwright
from lib import ROOT, free_port, wait_for_js

PORT = free_port()
bad = []
def step(name, fn):
    try: fn(); print("  ", (name, "ok"))
    except Exception as e: bad.append(name); print("  ", (name, "FAIL " + str(e)[:800]))

if not (ROOT / "site" / "static" / "wasm" / "mzlab_wasm.js").exists():
    print("  ", ("site", "FAIL site/ or its .wasm not built: python3 tools/prepara_sito.py")); sys.exit(1)
EX = ROOT / "mzlab" / "web" / "esempi"
HR = [EX / "HRMS-0min.mzML"]
LR = [EX / n for n in ("FullScan-0min.mzML", "MS2-15min.mzML", "MRM-Sample-0min.mzML")]      # high and low resolution never open together
srv = subprocess.Popen([sys.executable, str(Path(__file__).resolve().with_name("servi.py")), str(PORT), str(ROOT / "site")], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
for _ in range(100):
    try: urllib.request.urlopen(f"http://127.0.0.1:{PORT}/", timeout=1); break
    except Exception: srv.poll() is None or sys.exit("server did not start"); threading.Event().wait(0.1)
HEADS = "[...document.querySelectorAll('#flst .fgh')].map(g => [g.querySelector('span:not(.chv)').textContent, g.dataset.gt, g.querySelector('em').textContent])"
try:
    with sync_playwright() as p:
        b = p.chromium.launch(executable_path=__import__("os").environ.get("MZLAB_CHROMIUM") or None)
        c = b.new_context(viewport={"width": 1280, "height": 800}); c.set_default_timeout(120000); pg = c.new_page()
        pg.add_init_script("try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');localStorage.setItem('mzlab.panels.side_by_side.hint','1');}catch(_){}")
        def open_(files, groups):
            global c, pg
            c.close(); c = b.new_context(viewport={"width": 1280, "height": 800}); c.set_default_timeout(120000); pg = c.new_page()      # a fresh profile: no session of the other resolution
            pg.add_init_script("try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');localStorage.setItem('mzlab.panels.side_by_side.hint','1');}catch(_){}")
            pg.goto(f"http://127.0.0.1:{PORT}/")
            pg.wait_for_selector("#drop", timeout=120000); pg.wait_for_function("window.MZLAB_LR !== undefined && !!document.getElementById('pick').onchange", timeout=60000)
            pg.set_input_files("#pick", [str(f) for f in files])
            pg.wait_for_function(f"document.querySelectorAll('#flist input[data-k=use]').length >= {len(files)}", timeout=180000)
            pg.click("text=Load data"); pg.wait_for_function(f"E.files.length >= {len(files)} && document.querySelectorAll('#flst .fgh').length >= {groups}", timeout=120000)
            wait_for_js(pg, "() => E.pending.length === 0")
            # a click redraws the list, so one folded group is opened per poll until none is left
            wait_for_js(pg, "() => { const c = document.querySelector('#flst .fgh[data-gt] .chv:not(.on)'); if (c) c.click(); return !c; }")
        def high():
            open_(HR, 1)
            got = pg.evaluate("E.files.map(f => [f.file.replace(/#.*/, ''), f.mode])")
            assert {m for _, m in got} == {"dda"}, got                     # both parts of the DDA file, one mode
            h = pg.evaluate(HEADS); assert len(h) == 1 and h[0][0].startswith("DDA") and h[0][2] == "1", h
            assert pg.evaluate("document.querySelector('#flst .fgh .mk').textContent").startswith("\u00b7 Full ms")
            assert "Data-dependent" in pg.evaluate("document.querySelector('#flst .fgh').title")
            t = pg.evaluate("[...document.querySelectorAll('#flst .fl[data-k] .nm')].map(x => x.textContent)")
            assert len(t) == 1 and not any("\u00b7" in x or "Full Scan" in x or "DDA" in x for x in t), t
        step("a DDA file is one row under DDA, the maker's name beside the header, no part name after the file name", high)
        def low():
            open_(LR, 3)
            got = pg.evaluate("Object.fromEntries(E.files.map(f => [f.file.replace(/#.*/, ''), f.mode]))")
            assert got == {"FullScan-0min.mzML": "full", "MS2-15min.mzML": "ms2", "MRM-Sample-0min.mzML": "mrm"}, got     # a QqQ product-ion list is not PRM
            h = pg.evaluate(HEADS); assert sorted(x[1] for x in h) == ["full", "mrm", "ms2"], h
        step("low resolution: full scan, product ion (not PRM) and MRM each have their group", low)
finally:
    srv.terminate()
sys.exit(1 if bad else 0)
