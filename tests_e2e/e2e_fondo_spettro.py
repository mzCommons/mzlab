"""Automatic background of the spectrum: «background of a stretch» with nothing typed picks a stretch from the TIC (after waste and front), shows it, lets the student choose another or type one.
Synthetic series SUB_t0/t10/t20 (see e2e_sottrazione)."""
# covers: mzlab/web/fondo-spettro.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from synth import make_subtraction
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e_fondo_spettro.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + str(e).split("\n")[0][:240]))
files = make_subtraction("/tmp/wd_fondosp_files", blank=False)
r = Run(port=8968, wd="/tmp/wd_fondosp")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        stage(pg, files); pg.click("text=Load data"); ready(pg)
        pg.evaluate("addPanel('spec',{tab:E.tab,k:E.cur,level:1,r0:5.0,r1:5.4}); "); ready(pg)
        P = "E.panels.find(q=>q.type==='spec')"
        def auto():
            pg.evaluate(f"{P}.bg='w'; ctl({P}); draw({P})"); ready(pg); wait_for_js(pg, f"!!{P}._bgauto && {P}.leg.textContent.includes('utomatic')")
            a = pg.evaluate(f"{P}._bgauto"); assert a and a["cands"] and a["lead"] >= 0.5, a
            assert all(c[0] >= a["lead"] and c[1] > c[0] for c in a["cands"]), a
            assert "utomatic" in pg.evaluate(f"{P}.leg.textContent"), pg.evaluate(f"{P}.leg.textContent")
            assert pg.locator("[data-o=bwi]").count() == 1
        step("no stretch typed: the program picks one after the front, writes it in the legend and offers the candidates", auto)
        def other():
            n = pg.locator("[data-o=bwi] option").count()
            if n > 1:
                pg.select_option("[data-o=bwi]", "1"); ready(pg); wait_for_js(pg, f"{P}.bwi == 1 && {P}.leg.textContent.includes(String({P}._bgauto.cands[1][0]))")
                a = pg.evaluate(f"{P}._bgauto"); t = pg.evaluate(f"{P}.leg.textContent")
                assert f"{a['cands'][1][0]}" in t, (a, t)
        step("a click on another candidate changes the stretch", other)
        def typed():
            pg.evaluate(f"{P}.bw0=9; {P}.bw1=9.5; ctl({P}); draw({P})"); ready(pg); wait_for_js(pg, f"!{P}.leg.textContent.includes('utomatic')")
            assert pg.locator("[data-o=bwauto]").count() == 1 and "utomatic" not in pg.evaluate(f"{P}.leg.textContent")
            pg.locator("[data-o=bwauto]").click(); ready(pg); wait_for_js(pg, f"{P}.leg.textContent.includes('utomatic')")
            assert pg.evaluate(f"{P}.bw0") is None and pg.locator("[data-o=bwi]").count() == 1
        step("a typed stretch wins; the ↺ button goes back to automatic", typed)
        def two():
            pg.evaluate(f"{P}.bw0=4.2; {P}.bw1=4.6; {P}.bw2=5.8; {P}.bw3=6.2; ctl({P}); draw({P})"); ready(pg); wait_for_js(pg, f"{P}.leg.textContent.includes('5.8')")
            assert pg.locator("[data-o=bw2]").count() == 1 and pg.locator("[data-o=bw3]").count() == 1
            t = pg.evaluate(f"{P}.leg.textContent"); assert "4.2" in t and "6.2" in t, t
        step("a second typed stretch (after the peak) is averaged with the first and named in the legend", two)
        def entry():
            C = "E.panels.find(q=>q.type==='chrom')"
            n = pg.evaluate(f"E.panels.filter(q=>q.type==='spec').length")
            pg.evaluate(f"{C}.sel=[5.0,5.4]; AZIONI.forContext({{view:'chrom',p:{C},x:5.2,k:E.cur}}).find(a=>a.id==='chrom.specMinusBg').fn()"); ready(pg)
            wait_for_js(pg, f"E.panels.filter(q=>q.type==='spec').length === {n + 1}")
            q = pg.evaluate("(()=>{const q=E.panels.filter(q=>q.type==='spec').reduce((a,b)=>b.id>a.id?b:a); return [q.bg,q.r0,q.r1,q.bw0,q.bw1,q.bw2,q.bw3]})()")
            assert q == ["w", 5.0, 5.4, 4.4, 4.8, 5.6, 6.0], q
        step("chromatogram «Spectrum minus background» on a dragged range: a new spectrum with a stretch before and one after", entry)
finally:
    r.close()
bad = [s for s in steps if s[1] != "ok"]
for n, s in steps: print(("OK  " if s == "ok" else "FAIL"), n, "" if s == "ok" else s)
sys.exit(1 if bad else 0)
