"""A window integrated on an XIC follows the file chosen in the bar (‹ ›, the chooser): the next file gets the same minutes, measured on its own trace, and
«Integrations» keeps one row per file (the file no longer shown keeps its row). Going back does not add a second window. One undo removes the carried one.
Needs the site and the .wasm (python tools/prepara_sito.py)."""
# covers: mzlab/web/integra-base, mzlab/web/integrazioni-tracce, mzlab/web/lista-file, mzlab/web/grafici
import sys, os
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
import numpy as np
sys.path.insert(0, str(ROOT / "tools")); import dati_sintetici as ds

steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e).split("\n")[0][:300]))
site = ROOT / "site"
if not (site / "index.html").exists() or not (site / "static" / "wasm" / "mzlab_wasm.js").exists():
    print("  ", ("site", "FAIL site/ or site/static/wasm not built: run python tools/prepara_sito.py")); sys.exit(1)
D = HERE / "shots" / "xic_file_carry_tmp"; D.mkdir(parents=True, exist_ok=True)      # synthetic full scans (no laboratory data in this repository)
ds.full_scan(D / "C_FullMass-t0.mzML", 0, np.random.default_rng(31)); ds.full_scan(D / "C_FullMass-t30.mzML", 30, np.random.default_rng(32))
SHOT = os.environ.get("MZLAB_SHOT_DIR", "")
r = Run(port=8873, wd="/tmp/wd_xic_file_carry")
XP = "E.panels.find(p=>p.type==='xic')"
ROWS = "(() => { const [h, ...b] = MANINT.rows(MANTR.csv()); const c = n => h.indexOf(n); return b.map(r => ({sample: r[c('sample')], a: +r[c('start_min')], b: +r[c('end_min')], area: +r[c('area')]})); })()"
try:
    with sync_playwright() as p:
        pg = r.page(p); errs = r.errs
        pg.set_viewport_size({"width": 1280, "height": 900})
        pg.wait_for_selector("#drop", timeout=120000)
        pg.set_input_files("#pick", [str(D / "C_FullMass-t0.mzML"), str(D / "C_FullMass-t30.mzML")])
        pg.wait_for_function("document.querySelectorAll('#flist input[data-k=use]').length >= 2", timeout=120000)
        pg.click("#opbtn"); pg.wait_for_selector(".pnl.chrom canvas", timeout=120000)
        pg.wait_for_function("E.files.length >= 2 && E.pending.length === 0", timeout=120000)
        # one file shown at a time, the first one: the arrows of the bar then replace it
        pg.evaluate("activeFile(E.files[0].k)")
        pg.wait_for_function("shown().length === 1 && shown()[0].k === E.files[0].k", timeout=30000)
        pg.evaluate("addPanel('xic',{traces:[{id:E.seq++,mz:364.4,w:0.5,label:'m/z 364'}]})")
        pg.wait_for_function(f"{XP} && {XP}._a && {XP}._a.sr && {XP}._a.sr.length === 1", timeout=60000)
        x = pg.evaluate(f"(()=>{{const s={XP}._a.sr[0];let k=0;s.y.forEach((v,i)=>{{if(v>s.y[k])k=i}});return s.x[k]}})()")
        pg.evaluate(f"(()=>{{const p={XP};setActive(p);p.imode=null;intTargets(p,{x},null).forEach(s=>autoInt(p,s,{x}))}})()")
        pg.wait_for_function(f"{XP}.ints.length === 1", timeout=60000)
        pg.wait_for_function("window.MANTR && MANTR.count() === 1", timeout=60000)
        first = pg.evaluate(f"(()=>{{const i={XP}.ints[0];return {{k:i.k,a:Math.min(i.a,i.b),b:Math.max(i.a,i.b)}}}})()")
        def carried():
            pg.click("#fnext")
            pg.wait_for_function(f"E.cur === E.files[1].k && {XP}.ints.length === 2", timeout=60000)
            w = pg.evaluate(f"{XP}.ints.map(i=>({{k:i.k,a:Math.min(i.a,i.b),b:Math.max(i.a,i.b)}}))")
            new = [i for i in w if i["k"] != first["k"]]
            assert len(new) == 1, w
            assert abs(new[0]["a"] - first["a"]) < 1e-9 and abs(new[0]["b"] - first["b"]) < 1e-9, (first, new)
        step("the next file gets the same window (same minutes) on its own trace", carried)
        def table():
            pg.wait_for_function("MANTR.count() === 2", timeout=60000)
            rows = pg.evaluate(ROWS)
            assert len({r["sample"] for r in rows}) == 2, rows
            assert all(abs(r["a"] - round(first["a"], 3)) < 6e-4 and abs(r["b"] - round(first["b"], 3)) < 6e-4 for r in rows), (first, rows)
            a0 = next(r["area"] for r in rows if r["sample"].endswith("t0")); a30 = next(r["area"] for r in rows if r["sample"].endswith("t30"))
            assert a0 > a30 > 0, rows      # measured on each file's own trace: the t30 sample decayed
            assert pg.locator("#manint-x tbody tr").count() == 2, pg.locator("#manint-x tbody tr").count()
            if SHOT:
                pg.locator("#manint").scroll_into_view_if_needed()
                pg.screenshot(path=os.path.join(SHOT, "xic-file-carry.png"), full_page=False)
        step("«Integrations» has one row per file, the hidden file's row kept", table)
        def back():
            pg.click("#fprev")
            pg.wait_for_function(f"E.cur === E.files[0].k && {XP}._a.sr[0].k === E.files[0].k && !{XP}._carry", timeout=30000)
            assert pg.evaluate(f"{XP}.ints.length") == 2, pg.evaluate(f"{XP}.ints.length")
            pg.wait_for_function("MANTR.count() === 2", timeout=30000)
        step("going back to the first file adds no second window", back)
        def undo_one():
            pg.click("#fnext"); pg.wait_for_function(f"E.cur === E.files[1].k && {XP}._a.sr[0].k === E.files[1].k && !{XP}._carry", timeout=30000)
            pg.evaluate(f"HISTORY.undo(e => e.p === {XP} && e.kind === 'int')")
            pg.wait_for_function(f"{XP}.ints.length === 1", timeout=30000)
        step("one undo removes the carried window", undo_one)
        bad = [e for e in errs if e[0] in ("pageerror", "console.error")]
        step("no page errors", lambda: (_ for _ in ()).throw(AssertionError(bad[:3])) if bad else None)
finally:
    r.close()
for s in steps: print("  ", s)
