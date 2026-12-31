"""Navigation of the 3D viewer (mappa3d.js): the right-click menu shared with the 2D map (extract XIC / spectrum / both from the point under the pointer,
lock, reset, preset views, copy), the bar, the sheet of the gestures, keyboard and long press. LR example files."""
# covers: mzlab/web/mappa.js, mzlab/web/mappa3d.js, mzlab/web/azioni.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_add import click_add
EX = ROOT / "mzlab" / "web" / "esempi"
step = steps = Steps()
r = Run(port=8898, wd="/tmp/wd_mappa_nav3d")
M = "E.panels.find(q=>q.type==='map')"
BTN = ".pnl.map [data-o=view][data-v='3d']"
CTX_OPEN, CTX_SHUT = "!document.getElementById('ctx').hidden", "document.getElementById('ctx').hidden"
BIG_OPEN, BIG_SHUT = "document.getElementById('bigdlg').open", "!document.getElementById('bigdlg').open"
CAM = "[window.__m3d.V.cam.az, window.__m3d.V.cam.el]"
# a point of the surface on the screen: where the picking finds a cell
SPOT = """(()=>{const c=document.querySelector('.m3d-gl').getBoundingClientRect(), m=window.__m3d;
              for (let fy=.5; fy<.9; fy+=.05) for (let fx=.3; fx<.8; fx+=.05) { const h=m.pick(c.width*fx, c.height*fy); if (h) return [c.left+c.width*fx, c.top+c.height*fy]; } return null })()"""
try:
    with sync_playwright() as p:
        b = p.chromium.launch(); r.b = b
        ctx = b.new_context(locale="en-US", viewport={"width": 1440, "height": 950}, has_touch=True, permissions=["clipboard-read", "clipboard-write"])
        pg = ctx.new_page()
        pg.on("pageerror", lambda e: r.errs.append(("pageerror", str(e))))
        pg.goto(f"http://127.0.0.1:{r.port}/"); ready(pg)
        stage(pg, [EX / "FullScan-0min.mzML", EX / "FullScan-30min.mzML"])
        pg.click("#opbtn"); ready(pg)
        click_add(pg, "#np-map", "map"); ready(pg)
        npan = lambda t: pg.evaluate(f"E.panels.filter(q=>q.type==='{t}').length")
        def open3d():
            pg.evaluate(M + ".el.scrollIntoView({block:'center'})"); frames(pg, 3)
            hd_click(pg, BTN)
            pg.wait_for_function("document.querySelector('dialog.m3d[open]') && window.__m3d && window.__m3d.V.g && window.__m3d.V.Z", timeout=60000)
            wait_for_js(pg, f"({SPOT}) !== null")      # the picking grid is drawn
        items = lambda: pg.evaluate("[...document.querySelectorAll('#ctx [role^=menuitem]')].map(d=>[d.textContent.trim(),d.classList.contains('dim'),d.getAttribute('aria-checked')])")
        def pick(label, done=None):
            """Choose a menu item; wait until the menu is shut and, if given, the JavaScript condition `done` (its effect) holds."""
            pg.click(f"#ctx [role^=menuitem]:has-text('{label}')"); wait_for_js(pg, CTX_SHUT)
            if done: wait_for_js(pg, done)
        def rclick(x, y): pg.mouse.click(x, y, button="right"); wait_for_js(pg, CTX_OPEN)
        def spot(): return pg.evaluate(SPOT)
        def menu():
            open3d(); pt = spot(); assert pt
            rclick(pt[0], pt[1])
            its = items(); names = [i[0] for i in its]
            for want in ["XIC", "Spectrum", "Lock sight", "Reset zoom", "From above", "Side RT", "Side m/z", "Copy coordinates", "Gestures"]:
                assert any(want in n for n in names), (want, names)
            assert not any("axis" in n or "selection" in n or "both" in n for n in names), names                 # a short menu
            assert pg.evaluate("document.getElementById('ctx').closest('dialog.m3d') !== null"), "the menu is inside the modal dialog"
            assert pg.evaluate("(()=>{const r=document.getElementById('ctx').getBoundingClientRect();const e=document.elementFromPoint(r.left+10,r.top+10);return !!e.closest('#ctx')})()"), "the menu is on top"
            pg.keyboard.press("Escape"); wait_for_js(pg, CTX_SHUT)
            assert pg.evaluate("document.getElementById('ctx').hidden") and pg.evaluate("!!document.querySelector('dialog.m3d[open]')"), "Esc closes only the menu"
        step("3D: right click opens the menu (inside the dialog), Esc closes only the menu", menu)
        def views():
            for label, (az, el) in {"From above": (0, 89), "Side RT": (0, 0), "Side m/z": (90, 0)}.items():
                pt = spot(); rclick(pt[0], pt[1]); pick(label, f"JSON.stringify({CAM}) === '[{az},{el}]'")
                c = pg.evaluate("[window.__m3d.V.cam.az, window.__m3d.V.cam.el]"); assert c == [az, el], (label, c)
            az0 = pg.evaluate("window.__m3d.V.cam.az"); box = pg.locator(".m3d-gl").bounding_box(); cx, cy = box["x"] + box["width"] * .4, box["y"] + box["height"] * .5
            pg.mouse.move(cx, cy); pg.mouse.down(); pg.mouse.move(cx + 80, cy + 10, steps=5); pg.mouse.up(); wait_for_js(pg, f"window.__m3d.V.cam.az !== {az0}"); assert pg.evaluate("window.__m3d.V.cam.az") != az0
            pt = spot(); rclick(pt[0], pt[1]); pick("Reset zoom", f"JSON.stringify({CAM}) === '[35,32]'")
            assert pg.evaluate("[window.__m3d.V.cam.az, window.__m3d.V.cam.el]") == [35, 32]
        step("3D: preset views and reset of the camera", views)
        def pan_right_drag():
            box = pg.locator(".m3d-gl").bounding_box(); cx, cy = box["x"] + box["width"] * .4, box["y"] + box["height"] * .5
            t0 = pg.evaluate("[...window.__m3d.V.cam.t]"); pg.mouse.move(cx, cy); pg.mouse.down(button="right"); pg.mouse.move(cx + 60, cy + 20, steps=5); pg.mouse.up(button="right")
            pg.wait_for_function("function (t0) { return JSON.stringify([...window.__m3d.V.cam.t]) !== JSON.stringify(t0); }", arg=t0); frames(pg, 6)       # the menu must not open: a few frames are the whole wait
            assert pg.evaluate("[...window.__m3d.V.cam.t]") != t0 and pg.evaluate("document.getElementById('ctx').hidden"), "a right-button drag moves the view and does not open the menu"
        step("3D: dragging with the right button still pans", pan_right_drag)
        def copy():
            pt = spot(); rclick(pt[0], pt[1]); pick("Copy coordinates")
            wait_for_js(pg, "navigator.clipboard.readText().then(t => t.startsWith('RT '))"); t = pg.evaluate("navigator.clipboard.readText()"); assert t.startswith("RT ") and "m/z" in t and "intensity" in t, t
        step("3D: copy the coordinates", copy)
        def still():
            # the pointer moves the cursor on the overlay; the scene is drawn again only when the time plane follows it
            pg.evaluate("""(()=>{const g=document.querySelector('.m3d-gl').getContext('webgl2'),f=g.clear;window.__draws=0;g.clear=function(m){window.__draws++;return f.call(this,m)}})()""")
            pt = spot(); pg.mouse.move(pt[0], pt[1]); frames(pg, 6); pg.evaluate("window.__draws = 0"); a = pg.evaluate("window.__m3d.V.cur"); ink = "document.querySelector('.m3d-ov').toDataURL()"; before = pg.evaluate(ink)
            pg.mouse.move(pt[0] + 60, pt[1] + 25); pg.wait_for_function("a => window.__m3d.V.cur.i !== a.i || window.__m3d.V.cur.j !== a.j", arg=a); frames(pg, 6)
            assert pg.evaluate("window.__draws") == 0 and pg.evaluate(ink) != before
            pg.evaluate("(()=>{const x=document.querySelector('.m3d [data-m=pl]');x.checked=true;x.dispatchEvent(new Event('change'))})()"); wait_for_js(pg, "window.__draws > 0"); frames(pg, 3); pg.evaluate("window.__draws = 0")
            pg.mouse.move(pt[0], pt[1]); wait_for_js(pg, "window.__draws > 0"); pg.evaluate("(()=>{const x=document.querySelector('.m3d [data-m=pl]');x.checked=false;x.dispatchEvent(new Event('change'))})()")
        step("3D: moving the cursor leaves the scene as it is, unless the time plane is on", still)
        def lock():
            pt = spot(); pg.mouse.move(pt[0], pt[1]); wait_for_js(pg, "window.__m3d.V.cur")
            cur = pg.evaluate("window.__m3d.V.cur"); assert cur
            pg.click(".m3d-side [data-nav=maplock]"); wait_for_js(pg, "window.__m3d.V.lock && document.querySelector('.m3d-side [data-nav=maplock]').getAttribute('aria-pressed') === 'true'")
            assert pg.get_attribute(".m3d-side [data-nav=maplock]", "aria-pressed") == "true" and pg.evaluate("window.__m3d.V.lock")
            pt2 = spot(); pg.mouse.move(pt2[0] + 40, pt2[1] + 20); frames(pg, 6); assert pg.evaluate("window.__m3d.V.cur") == cur, "locked: the cursor stays"
            rclick(pt2[0] + 40, pt2[1] + 20)
            its = items(); assert any("Unlock sight" in i[0] and i[2] == "true" for i in its), its
            pg.keyboard.press("Escape"); pg.keyboard.press("l"); wait_for_js(pg, "!window.__m3d.V.lock && document.querySelector('.m3d-side [data-nav=maplock]').getAttribute('aria-pressed') === 'false'"); assert not pg.evaluate("window.__m3d.V.lock")
            assert pg.get_attribute(".m3d-side [data-nav=maplock]", "aria-pressed") == "false"
        step("3D: lock freezes the cursor, state on the bar and in the menu, L toggles", lock)
        def bar():
            btns = pg.evaluate("[...document.querySelectorAll('.m3d-side .mznav button')].map(b=>[b.dataset.nav,b.getAttribute('aria-label')])"); assert [x[0] for x in btns] == ["mapreset", "mapzin", "mapzout", "maplock", "maphelp"] and all(x[1] for x in btns), btns
            d0 = pg.evaluate("window.__m3d.V.cam.d"); pg.click(".m3d-side [data-nav=mapzin]"); wait_for_js(pg, f"window.__m3d.V.cam.d < {d0}"); d1 = pg.evaluate("window.__m3d.V.cam.d"); assert d1 < d0
            pg.click(".m3d-side [data-nav=mapzout]"); wait_for_js(pg, f"window.__m3d.V.cam.d > {d1}"); assert pg.evaluate("window.__m3d.V.cam.d") > d1
            pg.click(".m3d-side [data-nav=mapreset]"); wait_for_js(pg, "window.__m3d.V.cam.az === 35"); assert pg.evaluate("window.__m3d.V.cam.az") == 35
            pg.click(".m3d-side [data-nav=maphelp]"); wait_for_js(pg, BIG_OPEN)
            assert pg.evaluate("document.getElementById('bigdlg').open && document.querySelectorAll('#bigdlg table.mzhelp tbody tr').length >= 8")
            assert "3D" in pg.inner_text("#bigtt"); pg.keyboard.press("Escape"); wait_for_js(pg, BIG_SHUT)
            assert pg.evaluate("!!document.querySelector('dialog.m3d[open]')"), "Esc closes the sheet and not the viewer"
        step("3D: bar (reset, +, −, padlock, gestures), the sheet over the viewer", bar)
        def keyboard_controls():
            more = pg.locator(".m3d-side [data-m=more] summary")
            more.click()
            cursor = "[window.__m3d.V.cur.i, window.__m3d.V.cur.j]"
            cell = pg.evaluate(cursor)
            for name in ("ex", "asp", "sig"):
                slider = pg.locator(f".m3d-side input[data-m={name}]")
                before = float(slider.input_value())
                slider.press("ArrowRight")
                assert float(slider.input_value()) > before and pg.evaluate(cursor) == cell, name
                slider.press("ArrowLeft")
                assert float(slider.input_value()) == before and pg.evaluate(cursor) == cell, name
            more.click()
            canvas = pg.locator(".m3d-gl")
            canvas.focus()
            distance = "window.__m3d.V.cam.d"
            d = pg.evaluate(distance)
            for modifier in ("Control", "Meta"):
                pg.keyboard.down(modifier)
                try:
                    for key in ("=", "-"):
                        pg.evaluate("window.zoomPrevented = null; window.addEventListener('keydown', e => window.zoomPrevented = e.defaultPrevented, {once:true})")
                        pg.keyboard.press(key)
                        assert pg.evaluate("window.zoomPrevented") is False and pg.evaluate(distance) == d, (modifier, key)
                finally:
                    pg.keyboard.up(modifier)
            pg.keyboard.press("=")
            assert pg.evaluate(distance) < d
            pg.keyboard.press("-")
            assert abs(pg.evaluate(distance) - d) < 1e-9
        step("3D: sliders keep arrow keys, browser zoom stays available, plain keys zoom the map", keyboard_controls)
        def longpress():
            cdp = ctx.new_cdp_session(pg); pt = spot()
            cdp.send("Input.dispatchTouchEvent", {"type": "touchStart", "touchPoints": [{"x": pt[0], "y": pt[1], "id": 0}]}); pg.wait_for_function("!document.getElementById('ctx').hidden", timeout=4000)            # polling keeps the page awake; the menu opens while the finger is down
            cdp.send("Input.dispatchTouchEvent", {"type": "touchEnd", "touchPoints": []}); frames(pg, 10)       # the menu must stay open after the lift: a few frames are the whole wait
            assert any(i[0] == "XIC" for i in items()), items()
            assert not pg.evaluate("document.getElementById('ctx').hidden"), "the menu stays open after the finger is lifted"
            pg.keyboard.press("Escape"); wait_for_js(pg, CTX_SHUT); assert pg.evaluate("!!document.querySelector('dialog.m3d[open]')")
        step("3D: long press opens the menu", longpress)
        def keymenu():
            pg.locator(".m3d-gl").focus(); pg.keyboard.press("ContextMenu"); wait_for_js(pg, CTX_OPEN)
            assert not pg.evaluate("document.getElementById('ctx').hidden"); pg.keyboard.press("Escape"); wait_for_js(pg, CTX_SHUT)
            pg.keyboard.press("?"); wait_for_js(pg, BIG_OPEN); assert pg.evaluate("document.getElementById('bigdlg').open"); pg.keyboard.press("Escape"); wait_for_js(pg, BIG_SHUT)
        step("3D: Menu key and ? from the keyboard", keymenu)
        def extract():
            n = (npan("xic"), npan("spec")); pt = spot(); pg.mouse.move(pt[0], pt[1]); wait_for_js(pg, "window.__m3d.V.cur")
            want = pg.evaluate("(()=>{const m=window.__m3d, c=m.V.cur; return [m.rtAt(c.i), m.mzAt(c.j)]})()")
            rclick(pt[0], pt[1]); pick("Spectrum")
            pg.wait_for_function("!document.querySelector('dialog.m3d[open]')", timeout=5000); wait_for_js(pg, f"E.panels.filter(q=>q.type==='spec').length === {n[1] + 1}")
            assert (npan("xic"), npan("spec")) == (n[0], n[1] + 1), (n, npan("xic"), npan("spec"))
            open3d(); pt = spot(); pg.mouse.move(pt[0], pt[1]); wait_for_js(pg, "window.__m3d.V.cur")
            want = pg.evaluate("(()=>{const m=window.__m3d, c=m.V.cur; return [m.rtAt(c.i), m.mzAt(c.j)]})()")
            rclick(pt[0], pt[1]); pick("XIC")
            pg.wait_for_function("!document.querySelector('dialog.m3d[open]')", timeout=5000); wait_for_js(pg, f"E.panels.filter(q=>q.type==='xic').length === {n[0] + 1} && document.getElementById('ctx').parentElement === document.body")
            assert (npan("xic"), npan("spec")) == (n[0] + 1, n[1] + 1), (n, npan("xic"), npan("spec"))
            mz = pg.evaluate("E.panels.filter(q=>q.type==='xic').sort((a,b)=>b.id-a.id)[0].traces[0].mz"); assert abs(mz - want[1]) <= 1.0, (mz, want)
            assert pg.evaluate("document.getElementById('ctx').parentElement === document.body"), "the menu goes back to the page when the viewer closes"
        step("3D: Spectrum and XIC from the point under the pointer: the panels appear, the viewer closes", extract)
        b.close()
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300])); r.close()
for s in steps: print(" ", s)
r.report()
