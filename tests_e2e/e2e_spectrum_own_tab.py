"""A double click in the TIC of the MS² opens a spectrum that names the MS² file, also when the page is on the Full Scan; the same the other way round. The spectrum takes the
kind of the chromatogram it comes from, not the one the page is on."""
# covers: mzlab/web/eventi.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
EX = ROOT / "mzlab" / "web" / "esempi"
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + " ".join(str(e).split())[:400]))
TIC = lambda tab: f"E.panels.find(q => q.type === 'chrom' && q.tab === '{tab}')"
def opened(pg, tab, page):
    """The spectrum a double click in the TIC of `tab` opens while the page is on `page`: [the file it names, the file of its data, level]."""
    pg.evaluate("t => { E.tab = t; }", page)
    old = pg.evaluate("E.panels.map(p => p.id)"); pg.evaluate(f"{TIC(tab)}.el.scrollIntoView({{ block: 'center' }})"); hold(pg, 200)
    b = pg.evaluate(f"(() => {{ const r = {TIC(tab)}.cv.getBoundingClientRect(); return [r.x + r.width * .45, r.y + r.height * .5]; }})()")
    pg.mouse.dblclick(*b); wait_for_js(pg, f"E.panels.some(p => p.type === 'spec' && !{old}.includes(p.id) && p._a?.data?.length)", 20000); ready(pg)
    return pg.evaluate(f"(() => {{ const p = E.panels.find(p => p.type === 'spec' && !{old}.includes(p.id)); return [E.files[p.k].file, p._a.data[0].f.file, p.level, p.tab]; }})()")
def is_of(pg, tab, page, name, level):
    got = opened(pg, tab, page); assert got[0].startswith(name) and got[1] == got[0] and got[2:] == [level, tab], got
r = Run(port=9302, wd="/tmp/wd_spectrum_own_tab")
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.set_viewport_size({"width": 1440, "height": 1400})
        pg.set_input_files("#pick", [str(EX / x) for x in ("FullScan-0min.mzML", "FullScan-30min.mzML", "MS2-15min.mzML")]); wait_for_js(pg, "UPBUSY === 0 && OPENNOW.busy() === 0 && E.files.length === 3", 60000)
        pg.evaluate("setVisOf(E.files, true)"); ready(pg); wait_for_js(pg, f"!!{TIC('ms2')}?._a && !!{TIC('full')}?._a"); ready(pg)
        step("the TIC of the MS² while the page is on the Full Scan", lambda: is_of(pg, "ms2", "full", "MS2-15min", 2))
        step("the TIC of the Full Scan while the page is on the MS²", lambda: is_of(pg, "full", "ms2", "FullScan-", 1))
finally: r.close()
r.report(); print("\nSTEPS"); [print(" ", s) for s in steps]
if any(s[1] != "ok" for s in steps): sys.exit(1)
