"""The header and the shared panel bar stay above every panel while the page scrolls, however many times panels were brought to the front;
the integration tools of an XIC of a high resolution file are in that bar, enabled and reachable."""
# covers: mzlab/web/app.css, mzlab/web/pbar.js, mzlab/web/pannelli.js, mzlab/web/xic-spettro.js, mzlab/web/azioni-barra.js, mzlab/web/app-pbar.css, mzlab/web/xwc.js, mzlab/web/dda-elenco.js, mzlab/web/tic-fondo-ui.js
import os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_hr import synth, load
step = steps = Steps()
D = synth("barrasopra")
# What is on top at the centre of a box: the box itself or something inside it (not a panel drawn over it).
TOP = """sel => { const e = document.querySelector(sel); if (!e) return null; const r = e.getBoundingClientRect();
 const t = document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2); return {in: !!t && (t === e || e.contains(t)), top: t ? (t.id || t.className || t.tagName) : null, y: Math.round(r.top), h: Math.round(r.height)} }"""
r = Run(port=8897, wd="/tmp/wd_barra_sopra")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        pg.set_viewport_size({"width": 1440, "height": 700})
        load(pg, [D / "HR_DDA-Exploris-t30.mzML"], 4000, 2)
        # The XIC comes from the spectrum, like the user's: the area of the peak at the scan comes with it (high resolution).
        pg.evaluate("(()=>{const p=E.panels.find(q=>q.type==='spec'); setActive(p); p.r0=8.99; p.r1=9.01; XICBTN.commit(p, 305.0702)})()")
        wait_for_js(pg, "E.panels.some(p=>p.type==='xic' && p._a && p._a.sr && p._a.sr.length && p.ints.length)"); ready(pg)
        # Enough panels for the page to scroll, then the front() counter of the panels is pushed past the old bar z-index (40).
        for mz in (412.1364, 305.0702, 412.1364): pg.evaluate("m=>xicDirect(m)", mz); ready(pg)
        def raise_panels():
            pg.evaluate("()=>{ for (let i = 0; i < 60; i++) for (const p of E.panels) front(p.el); }")
            z = pg.evaluate("Math.max(...E.panels.map(p=>+p.el.style.zIndex||0))"); assert z > 40, ("panels not raised", z)
        step("every panel raised above the old bar level (front() counter > 40)", raise_panels)
        def bar_on_top():
            for y in (120, 400, 900):
                pg.evaluate("y=>scrollTo(0,y)", y); wait_for_js(pg, f"Math.abs(scrollY-{y})<2 || scrollY>=document.documentElement.scrollHeight-innerHeight-2"); frames(pg, 2)
                h, b = pg.evaluate(TOP, "header"), pg.evaluate(TOP, "#pbar")
                assert h and h["in"], ("header covered", y, h)
                assert b and b["in"], ("panel bar covered", y, b)
                # the tools of the bar answer to a real click at their centre, not the panel under them
                t = pg.evaluate(TOP, "#pbar .pbchip"); assert t and t["in"], ("bar chip covered", y, t)
            assert pg.evaluate("scrollY") > 0
        step("header and panel bar stay on top of the panels at three scroll positions", bar_on_top)
        def tools_row_sticks():
            # the tools row (back, file, undo, + panels, Method) stays right under the header, the panel bar right under it, at desktop, tablet and 440 px
            for w, h in ((1440, 700), (1024, 768), (768, 1024), (440, 800)):
                pg.set_viewport_size({"width": w, "height": h}); frames(pg, 3)
                for y in (300, 900):
                    pg.evaluate("y=>scrollTo(0,y)", y); frames(pg, 3)
                    hh = pg.evaluate("document.querySelector('header').getBoundingClientRect().bottom")
                    t, b = pg.evaluate(TOP, "#tools"), pg.evaluate(TOP, "#pbar")
                    assert t and t["in"] and abs(t["y"] - hh) <= 3, ("tools row not under the header", w, y, t, hh)
                    assert b and b["in"] and b["y"] >= t["y"] + t["h"] - 1, ("panel bar not under the tools row", w, y, b, t)
                    m = pg.evaluate(TOP, "#np-method"); assert m and m["in"], ("Method covered", w, y, m)
            pg.set_viewport_size({"width": 1440, "height": 700})
        step("the tools row sticks under the header and the panel bar under it (1440, 1024, 768, 440 px)", tools_row_sticks)
        def int_tools():
            pg.evaluate("(()=>{const p=E.panels.find(q=>q.type==='xic'); setActive(p)})()"); frames(pg, 2)
            for a in ("iauto", "iall", "iman", "idel"):
                s = f'#pbar [data-a="{a}"]'
                st = pg.evaluate("s => { const b = document.querySelector(s); return b && {hidden: b.hidden, aria: b.getAttribute('aria-disabled'), dis: b.disabled} }", s)
                assert st and not st["hidden"] and st["aria"] != "true" and not st["dis"], (a, st)
                t = pg.evaluate(TOP, s); assert t and t["in"], ("integration tool covered", a, t)
            pg.click('#pbar [data-a="iauto"]')
            assert pg.evaluate("E.panels.find(q=>q.type==='xic').imode") == "auto"
        step("XIC of a high resolution file: the integration tools are in the bar, enabled and clickable", int_tools)
        def popups_clear_of_the_bar():
            # the shared helper of the four bar popups (xwcs, ddaw, ticbg, the XIC ion): with the header scrolled under the bar the popup starts below the bar
            pg.evaluate("(()=>{const p=E.panels.find(q=>q.type==='xic'); setActive(p); const bar=document.getElementById('pbar').getBoundingClientRect(), hd=p.el.querySelector('.hd').getBoundingClientRect(); scrollBy(0, hd.bottom - (bar.top + bar.height / 2))})()"); frames(pg, 2)
            r = pg.evaluate("(()=>{const p=E.panels.find(q=>q.type==='xic'), bar=document.getElementById('pbar').getBoundingClientRect(), hd=p.el.querySelector('.hd').getBoundingClientRect(); const top=AZIONI.popTop(p, hd.bottom); return {hd: hd.bottom, barTop: bar.top, barBottom: bar.bottom, popTop: p.el.getBoundingClientRect().top + top}})()")
            assert r["hd"] < r["barBottom"], ("header not under the bar", r)
            assert r["popTop"] >= r["barBottom"], ("popup behind the bar", r)
        step("a popup of a panel whose header is under the bar starts below the bar", popups_clear_of_the_bar)
        def hr_area():
            n = pg.evaluate("E.panels.find(q=>q.type==='xic' && q.ints.length).ints.length"); assert n >= 1, n
        step("the XIC extracted from a spectrum peak brings its automatic integration", hr_area)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
sys.exit(1 if any(s != "ok" for _, s in steps) else 0)
