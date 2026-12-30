"""Tour of the high-resolution bench: «Take tour» in Info in HR mode, its own chapter, try-it steps, end choice for the example file, and the low-resolution tour unchanged."""
# covers: mzlab/web/tour.js, mzlab/web/tour-hr.js, mzlab/web/settings.js, mzlab/web/tour-dopo.js
import os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *

r = Run(port=8898, wd="/tmp/wd98")
steps = []

def hd(pg):
    return pg.inner_text("#tour-dialog .tour-hd")

try:
    with sync_playwright() as p:
        pg = r.page(p)
        pg.evaluate("try { localStorage.removeItem('mzlab.tour.lr'); } catch (_) {}")
        # with a HR file loaded: Info offers the tour and it is the HR one
        stage(pg, [str(ROOT / "mzlab" / "web" / "esempi" / "HRMS-0min.mzML")])
        pg.click("text=Load data")
        ready(pg)
        assert pg.evaluate("BANCO.on()"), "HR mode"
        pg.click("button.hq[data-help=header]")
        pg.wait_for_selector("#uip-tour", timeout=3000)
        assert pg.inner_text("#uip-tour").strip() == "Replay tour"
        pg.click("#uip-tour")
        pg.wait_for_selector("#tour-dialog", timeout=10000)
        h = hd(pg)
        assert "Step 1 of" in h and "High-resolution data" in h, h
        total = int(h.split(" of ")[1].split(" ")[0])
        assert pg.inner_text("#tour-dialog h3") == "Your high-resolution file"
        assert pg.is_disabled("#tour-btn-back")
        steps.append(("HR Info button starts the HR chapter", "ok"))

        # walk the steps; the try-it ones advance by themselves when the student does the thing
        seen = ["Your high-resolution file"]
        while not pg.is_visible("#tour-btn-fine"):
            ttl = pg.inner_text("#tour-dialog h3")
            if ttl == "Spectrum at a time":
                b = pg.locator(".pnl.chrom canvas").first.bounding_box()
                pg.mouse.click(b["x"] + b["width"] * 0.3, b["y"] + b["height"] * 0.5)
            elif ttl.startswith("Extract one ion"):
                b = pg.locator(".pnl.spec canvas").first.bounding_box()
                # on the highest peak: the axis covers the scan window of the instrument, wider than the peaks of this file
                x = pg.evaluate("(() => { const a = E.panels.find(p => p.type === 'spec')._a, d = a.data[0].d; return a.X(d.mz[d.y.indexOf(Math.max(...d.y))]); })()")
                pg.mouse.click(b["x"] + x, b["y"] + b["height"] * 0.5, button="right")
                pg.click("text=/Extract XIC of m\\/z/")
            else:
                pg.click("#tour-btn-next")
            pg.wait_for_function("document.querySelector('#tour-dialog h3')?.innerText !== %r" % ttl, timeout=10000)
            seen.append(pg.inner_text("#tour-dialog h3"))
        assert seen[-1] == "Tour and help" and "Fragmentation spectra (MS²)" in seen and len(seen) == total, (seen, total)
        assert "The XIC panel" in seen and "Spectrum at a time" in seen, seen
        pg.wait_for_function("""() => {
            const spot = document.querySelector('#tour-spotlight').getBoundingClientRect();
            const info = document.querySelector('button.hq[data-help=header]').getBoundingClientRect();
            return Math.abs(spot.left + spot.width/2 - info.left - info.width/2) < 2
                && Math.abs(spot.top + spot.height/2 - info.top - info.height/2) < 7;
        }""", timeout=3000)
        assert pg.is_visible("#tour-btn-fine") and not pg.is_visible("#tour-btn-next")
        pg.click("#tour-btn-fine")
        pg.wait_for_function("!document.querySelector('#tour-dialog')", timeout=5000)
        # the HR tour does not touch the invitation state of the low-resolution tour
        assert pg.evaluate("localStorage.getItem('mzlab.tour.lr')") in (None, "null"), "HR tour leaves the Dati state alone"
        steps.append(("HR chapter walks to the last step with its try-it steps", "ok"))

        # no files: Info loads the low-resolution example (unchanged); after it, the tour is the LR one
        pg.evaluate("fetch('api/new', {method:'POST', body:JSON.stringify({fresh:true})})")
        pg.reload()
        pg.wait_for_selector("#drop", timeout=60000)
        pg.click("button.hq[data-help=header]")
        pg.wait_for_selector("#uip-tour", timeout=3000)
        assert pg.inner_text("#uip-tour").strip() == "Take tour"
        pg.click("#uip-tour")
        pg.wait_for_selector("#tour-dialog", timeout=35000)
        assert "Your data" in hd(pg), hd(pg)
        pg.click("#tour-btn-skip")
        steps.append(("without files: the LR tour is unchanged", "ok"))

        # the example loader of the HR tour (as used by the tour code) opens the HR example and starts chapter 4
        pg.evaluate("fetch('api/new', {method:'POST', body:JSON.stringify({fresh:true})})")
        pg.reload()
        pg.wait_for_selector("#drop", timeout=60000)
        pg.evaluate("TOUR.caricaEsempio(true)")
        pg.wait_for_selector("#tour-dialog", timeout=60000)
        assert "High-resolution data" in hd(pg), hd(pg)
        assert pg.evaluate("BANCO.on()")
        pg.click("#tour-btn-skip")
        pg.wait_for_selector("#tour-scelta", timeout=5000)        # the same end as the LR tour: keep or remove the example file
        pg.click("#tour-sc-via")
        pg.wait_for_function("!document.querySelector('#tour-scelta') && E.files.filter(f => !f.gone).length === 0", timeout=15000)
        steps.append(("HR example loader, end choice removes the example", "ok"))
    r.close()
except Exception as e:
    import traceback
    steps.append(("run", f"FAIL line {traceback.extract_tb(e.__traceback__)[-1].lineno}: {type(e).__name__} {e}"))
    r.close()

for s in steps:
    print(" ", s)
r.report()
