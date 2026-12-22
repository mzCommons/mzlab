"""A dialog opened from far down the page appears in view and leaves the page where it was; the choices of Settings stay inside the drawer with the widest font and the largest text."""
# covers: mzlab/web/app-panels.css, mzlab/web/impostazioni-comp.css, mzlab/web/settings.js
import os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *

EX = ROOT / "mzlab" / "web" / "esempi"
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL: " + str(e).split("\n")[0][:400]))

r = Run(port=9088, wd="/tmp/wd_dialog_place")
try:
    with sync_playwright() as p:
        pg = r.page(p, viewport={"width": 1280, "height": 800})
        stage(pg, [EX / "FullScan-0min.mzML"]); open_first(pg); ready(pg)
        pg.evaluate("for (const t of ['chrom', 'spec', 'chrom', 'spec']) addPanel(t, { tab: E.tab, k: E.files[0].k })"); ready(pg)
        pg.evaluate("scrollTo(0, 600)"); frames(pg, 3); y0 = pg.evaluate("scrollY"); assert y0 > 300, y0

        def dialogs():
            ids = pg.evaluate("[...document.querySelectorAll('dialog[id]')].map(d => d.id)"); assert "bigdlg" in ids and "xicdlg" in ids, ids
            for i in ids:
                pg.evaluate("i => document.getElementById(i).showModal()", i); frames(pg, 3)
                y, top = pg.evaluate("i => [scrollY, document.getElementById(i).getBoundingClientRect().top]", i)
                pg.evaluate("i => document.getElementById(i).close()", i); frames(pg, 3)
                assert y == y0 and 0 <= top < 800 and pg.evaluate("scrollY") == y0, (i, y0, y, top)
        step("every dialog opens in view and the page does not move", dialogs)

        def settings():
            pg.click("#np-set"); pg.wait_for_selector("#uipset")
            one = pg.evaluate("[...document.querySelectorAll('#uipset .opts')].map(g => new Set([...g.children].map(c => c.offsetLeft)).size)")
            assert one[:4] == [3, 3, 3, 4], ("columns with the default font", one)
            for v in ("dyslexic", "xl"): pg.evaluate("v => document.querySelector(`#uipset input[value=${v}]`).click()", v)
            pg.evaluate("document.fonts.ready"); frames(pg, 6)
            out = pg.evaluate("(() => { const R = document.querySelector('#uipset').getBoundingClientRect().right; return [...document.querySelectorAll('#uipset .opt')].filter(o => o.getBoundingClientRect().right > R).map(o => o.textContent.trim()); })()")
            assert not out, ("cut off", out)
        step("settings: no choice is cut off with OpenDyslexic and Extra large", settings)
        step("no page error", lambda: (_ for _ in ()).throw(AssertionError(r.errs[:3])) if [e for e in r.errs if e[0] == "pageerror"] else None)
finally: r.close()
for n, s in steps: print(("PASS " if s == "ok" else "FAIL ") + n + ("" if s == "ok" else " - " + s))
sys.exit(any(s != "ok" for _, s in steps))
