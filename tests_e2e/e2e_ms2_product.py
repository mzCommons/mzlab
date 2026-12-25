"""Product ion panels (demo files): the spectrum shows the file with scans of its precursor (no file menu while one file is drawn) and offers the precursors of the active file with their scan count; no «Follows», no overlay; the pair badge on one line; the second pair (_bis), of the other file, makes it the only drawn MS2 file and obeys the same rules."""
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
ES = ROOT / "mzlab" / "web" / "esempi"
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL: " + str(e).split("\n")[0][:300]))
# what the controls of a product-ion spectrum offer
RULES = """(p => { const c = p.el.querySelector('.ctl'), o = n => { const s = c.querySelector(`select[data-o="${n}"]`); return s ? [...s.options].map(x => x.text) : null; };
  return { files: o('k'), prec: o('prec'), fol: !!p.el.querySelector('.fol'), all: !!c.querySelector('[data-o="all"]'), file: E.files[p.k].label }; })"""
def specs(pg): return "E.panels.filter(p => p.tab === 'ms2' && p.type === 'spec')"
r = Run(port=8899, wd="/tmp/wd_ms2prod")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        stage(pg, [str(ES / f"MS2-{t}min.mzML") for t in (15, 60)])
        pg.click("text=Load data"); ready(pg)
        open_ms2(pg); pg.locator('#flst [data-pg="229.1"]').dblclick(); wait_for_js(pg, f"{specs(pg)}.length >= 1"); ready(pg)
        def menu():
            q = pg.evaluate(f"({RULES})({specs(pg)}[0])")
            assert q["files"] is None and q["file"] == "MS2-15min", q      # one MS2 file drawn: no file menu (it could not act); MS2-60min has no scan of 229.1
            assert q["prec"] == ["all", "229.1", "305"], q["prec"]
            assert not q["fol"] and not q["all"], q
        step("product ion: files and precursors of the active file with counts, no Follows, no overlay", menu)
        def badge():
            ws = pg.evaluate("[...document.querySelectorAll('.ppair')].map(e => getComputedStyle(e).whiteSpace)"); assert ws and set(ws) == {"nowrap"}, ws
        step("pair badge on one line", badge)
        def bis():
            # the pair of a file not drawn makes it the only drawn MS2 file (MS2 files are never overlaid, esperimenti.js `unico`): the pair of MS2-15min closes
            pg.locator('#flst input[data-pr="237"]').click()
            wait_for_js(pg, "E.panels.some(p => p.tab === 'ms2' && p.type === 'chrom' && String(p.prec) === '237')"); ready(pg)
            vis = pg.evaluate("Object.fromEntries(E.files.map(f => [f.label, !!f.vis]))"); assert vis == {"MS2-15min": False, "MS2-60min": True}, vis
            ch = pg.evaluate("E.panels.filter(p => p.tab === 'ms2' && p.type === 'chrom').map(p => String(p.prec))"); assert ch == ["237"], ch
            open_ms2(pg); pg.locator('#flst [data-pg="237"]').dblclick(); wait_for_js(pg, f"{specs(pg)}.length >= 1"); ready(pg)
            q = pg.evaluate(f"{specs(pg)}.map(p => ({RULES})(p))")
            assert len(q) == 1 and q[0]["file"] == "MS2-60min", q
            b = q[0]
            assert b["files"] is None and b["prec"] == ["all", "237", "333"] and not b["fol"] and not b["all"], b
            n = pg.evaluate(f"{specs(pg)}.every(p => p._a && p._a.data && p._a.data.length >= 1)"); assert n, "the spectrum has data"
        step("second pair (_bis) of the other file: it alone is drawn, same rules, with data", bis)
finally:
    r.close()
bad = [s for s in steps if s[1] != "ok"]
for s in steps: print(s)
r.report() if bad else None
sys.exit(1 if bad else 0)
