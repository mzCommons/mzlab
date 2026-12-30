"""e2e_menu_viewport: the right-click menu of the spectrum panel and the submenu of the chromatogram panel («Extract ion ›», the one native submenu of a menu under the 12-row cap) stay entirely inside the visible window, opened near the bottom and the right edges,
at 1440x900, 1024x600 and 390x844 (touch, long press). One shared helper places them all (mzlab/web/place.js)."""
# covers: mzlab/web/place.js, mzlab/web/explore.js, mzlab/web/menu-sotto.js, mzlab/web/panel-menu.js, mzlab/web/pannelli.js
import os, sys; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
step = steps = Steps()
OPEN = "!document.querySelector('#ctx').hidden"
SP = "E.panels.find(q=>q.type==='spec'&&q.el&&q.el.offsetParent)"
CP = "E.panels.find(q=>(q.type==='chrom'||q.type==='mrm')&&q.el&&q.el.offsetParent&&q.cv)"
SUB = "#ctx [aria-haspopup=menu]"
# every visible menu item of #ctx (and of an open submenu) that sticks out of the window
OUT = """(()=>{const vw=document.documentElement.clientWidth,vh=innerHeight,bad=[];
  const els=[document.querySelector('#ctx'),...document.querySelectorAll('#ctx div[role^=menuitem]'),...document.querySelectorAll('#ctx .ctxsub:not([hidden])')];
  for(const e of els){const r=e.getBoundingClientRect();if(!r.width)continue;
    if(r.left<-0.5||r.top<-0.5||r.right>vw+0.5||r.bottom>vh+0.5)bad.push([(e.dataset.azione||e.className||e.id||e.textContent).slice(0,30),Math.round(r.left),Math.round(r.top),Math.round(r.right),Math.round(r.bottom),vw,vh])}
  return bad})()"""
r = Run(port=8872, wd="/tmp/wd_menu_viewport")
try:
    with sync_playwright() as p:
        for w, h, touch in ((1440, 900, False), (1024, 600, False), (390, 844, True)):
            tag = f"{w}x{h}" + (" touch" if touch else "")
            pg = r.page(p, touch=touch, viewport={"width": w, "height": h}, **({"is_mobile": True} if touch else {}))
            if touch:      # exercise the full workspace at a forced portrait width
                pg.goto(f"http://127.0.0.1:{r.port}/?telefono=0"); pg.wait_for_function("window.qqReady===true", timeout=60000)
            stage(pg, [mz(FILES[0]), mz(FILES[4])]); pg.click("text=Load data"); ready(pg)
            open_kind(pg, "full"); ready(pg)
            if pg.is_visible("#sb-x"): close_side(pg)      # on a phone the file list is a full-width sheet over the charts
            wait_for_js(pg, SP + "&&" + SP + "._a"); wait_for_js(pg, "!!window.PANELMENU&&!!window.PLACE&&!!window.MENUSUB")
            def at_edge(corner, P=SP):
                pg.evaluate("window.__lt=0;document.addEventListener('pointerdown',e=>{if(e.pointerType!=='mouse')window.__lt=Date.now()},true)")
                pg.evaluate(f"(()=>{{const c={P}.cv;c.scrollIntoView({{block:'end'}})}})()")
                b = pg.evaluate(f"(()=>{{const r={P}.cv.getBoundingClientRect();return [r.left,r.top,r.right,r.bottom]}})()")
                x = min(b[2], w) - 6 if "r" in corner else b[0] + 40
                y = min(b[3], h) - 6
                if touch:
                    cdp = pg.context.new_cdp_session(pg)
                    cdp.send("Input.dispatchTouchEvent", {"type": "touchStart", "touchPoints": [{"x": x, "y": y, "id": 0}]}); wait_for_js(pg, OPEN)
                    cdp.send("Input.dispatchTouchEvent", {"type": "touchEnd", "touchPoints": []})
                else:
                    pg.mouse.click(x, y, button="right"); wait_for_js(pg, OPEN)
            def menu(corner):
                at_edge(corner)
                bad = pg.evaluate(OUT); assert not bad, ("menu", corner, bad)
                pg.keyboard.press("Escape"); wait_for_js(pg, "document.querySelector('#ctx').hidden")
            def menu_and_sub(corner):
                open_kind(pg, "mrm"); ready(pg)
                if pg.is_visible("#sb-x"): close_side(pg)
                wait_for_js(pg, CP)
                at_edge(corner, CP)
                bad = pg.evaluate(OUT); assert not bad, ("menu", corner, bad)
                has = pg.evaluate(f"!!document.querySelector('{SUB}')"); assert has, "the submenu entry"
                # a finger lifted over the entry has already opened it by hover; a script click (detail 0) is the keyboard and would toggle it shut
                pg.evaluate(f"(()=>{{const d=document.querySelector('{SUB}');if(!d.querySelector('.ctxsub:not([hidden])'))d.click()}})()")
                wait_for_js(pg, "!!document.querySelector('#ctx .ctxsub:not([hidden])')")
                bad = pg.evaluate(OUT); assert not bad, ("submenu", corner, bad)
                pg.keyboard.press("Escape"); pg.keyboard.press("Escape"); wait_for_js(pg, "document.querySelector('#ctx').hidden")
            step(f"{tag}: spectrum menu, bottom-right", lambda: menu("br"))
            step(f"{tag}: spectrum menu, bottom-left", lambda: menu("bl"))
            step(f"{tag}: chromatogram menu and submenu, bottom-right", lambda: menu_and_sub("br"))
            step(f"{tag}: chromatogram menu and submenu, bottom-left", lambda: menu_and_sub("bl"))
            def keyboard_zoom():
                wait_for_js(pg, CP + "._a")
                zoom = pg.evaluate(f"""()=>{{
                    const q={CP}, [lo,hi]=q._a.full, margin=(hi-lo)/4;
                    setActive(q); zoomTo(q,lo+margin,hi-margin); q.cv.focus();
                    return q.zoom;
                }}""")
                assert zoom, "expected a zoomed chart"
                pg.keyboard.press("Shift+F10"); wait_for_js(pg, OPEN)
                def endpoints(menu):
                    rows = pg.locator(menu + " > [role^=menuitem][tabindex]")
                    assert rows.count() > 1, menu
                    for key, row in (("End", rows.last), ("Home", rows.first)):
                        pg.keyboard.press(key)
                        assert row.evaluate("e=>e===document.activeElement"), (menu, key)
                endpoints("#ctx")
                entry = pg.locator(SUB).first
                entry.focus(); pg.keyboard.press("ArrowRight")
                endpoints("#ctx .ctxsub:not([hidden])")
                pg.keyboard.press("Escape")
                assert entry.evaluate("e=>e===document.activeElement && e.getAttribute('aria-expanded')==='false'")
                pg.keyboard.press("Escape"); wait_for_js(pg, "document.querySelector('#ctx').hidden")
                assert pg.evaluate(f"{CP}.cv===document.activeElement"), "chart focus"
                assert pg.evaluate(CP + ".zoom") == zoom, "chart zoom"
            step(f"{tag}: Home and End at both menu levels preserve chart context", keyboard_zoom)
            r.b.close()
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300])); r.close()
for s in steps: print(" ", s)
r.report()
