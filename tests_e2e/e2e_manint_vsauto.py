"""The «Auto» switch of «Manual integrations» (MANINT-VS-AUTO): beside every window drawn by hand the engine writes what its automatic integration
finds there (auto_area, edges, the difference in %, the state), and one summary line gives the median and largest difference, the numbers of
`manint::auto_summary` (api/mansummary), as `peak table --columns auto` prints them. Off by default; the export carries the columns only when shown.
Needs the site and the .wasm (python tools/prepara_sito.py)."""
# covers: mzlab/web/integrazioni-manuali, mzlab/web/integrazioni-tracce, mzlab/web/rust-bridge-info
import sys, os, statistics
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
D = HERE / "shots" / "manint_vsauto_tmp"; D.mkdir(parents=True, exist_ok=True)      # synthetic full scans (no laboratory data in this repository)
ds.full_scan(D / "V_FullMass-t0.mzML", 0, np.random.default_rng(41))
SHOT = os.environ.get("MZLAB_SHOT_DIR", "")
r = Run(port=8874, wd="/tmp/wd_manint_vsauto")
XP = "E.panels.find(p=>p.type==='xic')"
CSV = "MANINT.rows(MANTR.csv())"
try:
    with sync_playwright() as p:
        pg = r.page(p); errs = r.errs
        pg.set_viewport_size({"width": 1280, "height": 900})
        pg.wait_for_selector("#drop", timeout=120000)
        pg.set_input_files("#pick", [str(D / "V_FullMass-t0.mzML")])
        pg.wait_for_function("document.querySelectorAll('#flist input[data-k=use]').length >= 1", timeout=120000)
        pg.click("#opbtn"); pg.wait_for_selector(".pnl.chrom canvas", timeout=120000)
        pg.wait_for_function("E.files.length >= 1 && E.pending.length === 0", timeout=120000)
        pg.evaluate("addPanel('xic',{traces:[{id:E.seq++,mz:364.4,w:0.5,label:'m/z 364'}]})")
        pg.wait_for_function(f"{XP} && {XP}._a && {XP}._a.sr && {XP}._a.sr.length === 1", timeout=60000)
        # two windows by hand: the whole peak, and the left half of it (cut at the apex); one where there is no peak
        apex = pg.evaluate(f"(()=>{{const s={XP}._a.sr[0];let k=0;s.y.forEach((v,i)=>{{if(v>s.y[k])k=i}});return s.x[k]}})()")
        # baseline zero, a choice of the user: the default line between the edges would climb to the apex and leave no area to compare
        pg.evaluate(f"(()=>{{PK.bmode=0;const p={XP},s=p._a.sr[0];addInt(p,s,{apex}-0.3,{apex});addInt(p,s,2.0,2.4)}})()")
        pg.wait_for_function("window.MANTR && MANTR.count() === 2", timeout=60000)
        def off():
            assert "auto_area" not in pg.evaluate(CSV)[0]
            assert pg.locator("#manint input[data-opt=au]").count() == 1
            assert not pg.locator("#manint input[data-opt=au]").is_checked()
            assert pg.locator("[data-autosum]").count() == 0
        step("off by default: no automatic columns, no summary", off)
        def on():
            pg.check("#manint input[data-opt=au]")
            pg.wait_for_function(f"{CSV}[0].includes('auto_state') && document.querySelector('[data-autosum]')", timeout=60000)
            head, *body = pg.evaluate(CSV)
            c = {n: head.index(n) for n in ("start_min", "auto_area", "auto_diff_pct", "auto_state")}
            half = next(r for r in body if float(r[c["start_min"]]) > 10); none = next(r for r in body if r is not half)
            assert half[c["auto_state"]] == "detected" and float(half[c["auto_diff_pct"]]) > 50, half      # the hand kept half the peak
            assert none[c["auto_state"]] == "absent" and none[c["auto_area"]] == "", none
            heads = pg.locator("#manint-x th").all_inner_texts()
            for h in ["Auto area", "Δ auto (%)", "Auto peak"]: assert h in heads, (h, heads)
            d = sorted(abs(float(r[c["auto_diff_pct"]])) for r in body if r[c["auto_diff_pct"]] != "")
            line = pg.inner_text("[data-autosum]")
            assert line == f"Auto vs manual: median {statistics.median(d):.1f} %, max {d[-1]:.1f} % ({len(d)} of 2 rows)", line
            if SHOT:
                pg.locator("#manint").scroll_into_view_if_needed()
                pg.screenshot(path=os.path.join(SHOT, "manint-vsauto.png"))
        step("on: the automatic columns beside the manual area and the summary line", on)
        def back_off():
            pg.uncheck("#manint input[data-opt=au]")
            pg.wait_for_function(f"!{CSV}[0].includes('auto_state') && !document.querySelector('[data-autosum]')", timeout=60000)
        step("switched off again: the table has its own columns only", back_off)
        bad = [e for e in errs if e[0] in ("pageerror", "console.error")]
        step("no page errors", lambda: (_ for _ in ()).throw(AssertionError(bad[:3])) if bad else None)
finally:
    r.close()
for s in steps: print("  ", s)
