"""Disegno on a 768 px tablet: Quick draw leaves the canvas in view, the header buttons and the side-panel controls are at least 24 px, and an empty canvas exports nothing."""
# covers: mzlab/web/disegno-tablet.js, mzlab/web/app-draw.css
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
step = steps = Steps()
r = Run(port=8996, wd="/tmp/wd_disegno_tablet")
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.set_viewport_size({"width": 768, "height": 1024})
        pg.click("#nav [data-v=draw]")
        # Poll a flag: TPDraw.when() stays pending on startup failure, and lib waits for each evaluation.
        pg.wait_for_function("""() => {
            if (!window.TPDraw) return false;
            if (window.drawInitialized === undefined) {
                window.drawInitialized = false;
                TPDraw.when().then(() => { window.drawInitialized = true; });
            }
            return window.drawInitialized;
        }""", timeout=60000)
        # a narrow window hides the cards column by itself (#4467): the person shows it with the header button
        pg.evaluate("document.querySelector('#v-draw').classList.contains('noside') && document.querySelector('#side-toggle').click()")
        KJ = "document.querySelector('#kframe').contentWindow.ketcher"
        def empty_export():
            pg.evaluate("document.getElementById('ex-open').scrollIntoView()")
            downloads = []; pg.on("download", lambda d: downloads.append(d))
            export_click(pg, "png"); wait_for_js(pg, "!document.getElementById('ex-warn').hidden")
            t = pg.inner_text("#ex-warn"); assert "Nothing to export" in t, t
            assert not downloads, "a file was downloaded"
        step("PNG of an empty canvas warns and downloads nothing", empty_export)
        def quick():
            pg.evaluate("document.getElementById('ex-smi').scrollIntoView()")
            pg.fill("#ex-smi", "CCO"); pg.click("#ex-load")
            wait_for_js(pg, f"!{KJ}.editor.struct().isBlank()")
            wait_for_js(pg, "(() => { const r = document.getElementById('kframe').getBoundingClientRect(); return r.top >= 0 && r.top < innerHeight / 2 })()")
        step("Quick draw brings the canvas into view", quick)
        def sizes():
            bad = pg.evaluate("""[...document.querySelectorAll('#v-draw input[type=checkbox], #v-draw input[type=radio], #v-draw summary, header .hq')].filter(e => e.offsetParent).map(e => { const r = e.getBoundingClientRect(); return [e.id || e.tagName, Math.round(r.width), Math.round(r.height)] }).filter(x => x[1] < 24 || x[2] < 24)""")
            assert not bad, bad
        step("checkboxes, radios, summaries and the «i» button are at least 24x24", sizes)
        def header():
            right = pg.evaluate("Math.round(document.querySelector('header .hq').getBoundingClientRect().right)")
            assert right <= 768, right
        step("the «i» button of the header is inside the 768 px width", header)
finally:
    r.close()
r.report()
for s in steps: print(" ", s)
