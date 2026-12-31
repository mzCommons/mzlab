"""MS2 entry of the file list (demo files): the tick opens ONLY the precursor chromatogram, with the MS2 file made visible (it was empty: «no file visible»); the double click on the name opens the product-ion spectrum."""
# covers: mzlab/web/tabs.js, mzlab/web/lista-file.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
ES = ROOT / "mzlab" / "web" / "esempi"
step = steps = Steps()
r = Run(port=8896, wd="/tmp/wd_ms2voce")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        stage(pg, [str(ES / f"FullScan-{t}min.mzML") for t in (0, 5, 10, 15, 30)] + [str(ES / f"MS2-{t}min.mzML") for t in (15, 60)])
        pg.click("text=Load data"); ready(pg)
        P = "E.panels.filter(p => p.tab === 'ms2')"
        def tick():
            assert pg.evaluate("E.files.find(f => f.label === 'MS2-15min').vis") is False
            open_ms2(pg); pg.locator("#flst input[data-pr]").first.click(); wait_for_js(pg, f"{P}.length >= 1"); ready(pg)
            t = pg.evaluate(f"{P}.map(p => p.type)"); assert t == ["chrom"], t
            assert pg.evaluate("E.files.find(f => f.label === 'MS2-15min').vis") is True, "the MS2 file of the precursor is visible"
            n = pg.evaluate(f"(async () => (await rawSeries({P}[0])).filter(s => s.y.some(v => v > 0)).length)()"); assert n >= 1, "the precursor chromatogram has data"
            assert pg.locator("#flst input[data-pr]:checked").count() == 1
        step("tick: only the precursor chromatogram, MS2 file visible, with data", tick)
        def dbl():
            pg.locator("#flst [data-pg]").first.dblclick(); wait_for_js(pg, f"{P}.length >= 2"); ready(pg)
            t = pg.evaluate(f"{P}.map(p => p.type)"); assert t == ["chrom", "spec"], t
            s = pg.evaluate(f"(() => {{ const s = {P}[1], c = {P}[0]; return [s.level, String(s.prec), s.link === c.id, s.r0 != null]; }})()"); assert s == [2, "229.1", True, True], s
        step("double click on the name: the product-ion spectrum, linked", dbl)
finally:
    r.close()
bad = [s for s in steps if s[1] != "ok"]
for s in steps: print(s)
r.report() if bad else None
sys.exit(1 if bad else 0)
