"""The site opens a file as the app does. A .wiff read through the readers module (any SCIEX model but the 3200 QTRAP) with several samples of one name: every sample ticked opens,
with the name the engine gives (the one of the app and of `file info`), and centroided when the Centroid box is ticked; the copies made while the dialog was open are let go before the samples
are read, and only those of one sample each. The first spectrum of a file is the exact scan at the apex. Synthetic files (tools/wiff_same_names.py, tools/dati_sintetici.py); needs site/ with its .wasm."""
# covers: mzlab/web/shell, mzlab/web/explore, mzlab/web/wiff-choose, mzlab/web/rust-prefetch
import os, subprocess, sys, tempfile
from pathlib import Path
import numpy as np
from playwright.sync_api import sync_playwright
from lib import ROOT, Run
sys.path.insert(0, str(ROOT / "tools"))
import dati_sintetici as ds

def step(name, fn):
    try: fn(); print("  ", (name, "ok"))
    except Exception as e: print("  ", (name, "FAIL " + str(e)[:1500]))

D = Path(tempfile.mkdtemp(prefix="as_app_e2e_"))
subprocess.run([sys.executable, str(ROOT / "tools" / "wiff_same_names.py"), str(D)], check=True, capture_output=True)
ds.hr_dda(D / "HR_DDA-t0.mzML", np.random.default_rng(7))
PAIR = [str(D / "same.wiff"), str(D / "same.wiff.scan")]
NAMES = ["Blank (same _1).mzML", "Mix 2.mzML", "Blank (same _3).mzML", "Mix 4.mzML", "Blank (same _5).mzML", "Mix 6.mzML"]
# each request to let go of the copies made ahead: what it asks and, when it has ended, how many samples were already open or being read
SPY = """async () => { const rb = await window.MZLAB_RUST_READY, f = rb.nativeUnprefetch.bind(rb); window.__un = [];
  rb.nativeUnprefetch = async (key, sids, end) => { const c = { sids, end: !!end }; window.__un.push(c); await new Promise(r => setTimeout(r, 400)); await f(key, sids, end); c.names = E.files.length + ST.files.length; }; }"""
SPECTRA = """async () => { const o = []; for (const f of E.files) { const r = await (await fetch(`api/spectrum?k=${f.k}&rt0=0&rt1=0.2&level=1`)).json(); o.push([f.file, f.scans, r.mode]); } return o; }"""

run = Run()
try:
    with sync_playwright() as p:
        b = p.chromium.launch(executable_path=os.environ.get("MZLAB_CHROMIUM") or None)
        def page():
            c = b.new_context(viewport={"width": 1300, "height": 900}, pick_dialog=True); c.set_default_timeout(120000); pg = c.new_page()
            pg.add_init_script("try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');localStorage.setItem('mzlab.panels.side_by_side.hint','1');}catch(_){}")
            pg.goto(f"http://127.0.0.1:{run.port}/"); pg.wait_for_selector("#drop"); pg.wait_for_function("window.MZLAB_LR !== undefined && !!document.getElementById('pick').onchange")
            return pg
        def samples(centroid):
            pg = page(); pg.evaluate(SPY); pg.set_input_files("#pick", PAIR); pg.wait_for_selector("dialog#wiffchoose[open]")
            if centroid: pg.check("#wiffchoose .wc-cen input")
            pg.click("#wiffchoose button.go"); pg.wait_for_function(f"E.files.length === {len(NAMES)}")
            got = pg.evaluate(SPECTRA); assert got == [[n, 6, "centroid" if centroid else "profile"] for n in NAMES], got
            un = pg.evaluate("window.__un"); assert un and all(not c["end"] and c.get("names") == 0 for c in un), un      # no `end`: it removes the .wiff the samples share
            pg.context.close()
        step("samples of one name in a .wiff of another model all open, each with its engine name", lambda: samples(False))
        step("the Centroid box holds for them too", lambda: samples(True))
        def apex():
            # the panels drawn before the index was read stay until the saved work is read: only then the first layout takes them and shows the file
            pg = page(); pg.set_input_files("#pick", str(D / "HR_DDA-t0.mzML")); pg.wait_for_function("E.files.length > 0 && !E.panels.some(q => q._pre) && E.files.some(f => f.vis) && E.panels.some(p => p.type === 'spec' && p.level === 1 && p.r0 != null)")
            got = pg.evaluate("""async () => { const c = E.panels.find(p => p.type === 'chrom'), s = E.panels.find(p => p.type === 'spec' && p.level === 1); await apexSpectrum(c, s);
              const t = (await rawSeries(c)).find(q => q.k === s.k), i = t.y.indexOf(Math.max(...t.y)), j = await nearScan(s.k, t.x[i]);
              return { half: (s.r1 - s.r0) / 2, off: Math.abs((s.r0 + s.r1) / 2 - j.rt), cur: Math.abs(c.cur - j.rt) }; }""")
            assert got["half"] < 1.5e-4 and got["off"] < 1e-9 and got["cur"] < 1e-9, got
            pg.context.close()
        step("the first spectrum is the exact scan at the apex, not a window around it", apex)
        b.close()
finally:
    run.srv.terminate(); import shutil; shutil.rmtree(D, ignore_errors=True)
