"""Draw: Ketcher's clipboard textarea is not focused before the first gesture in the frame (Chromium reports that as a policy violation), and is after it. A direct #/draw address starts the frame before draw.js exists: the guard must already be there (first-paint.js)."""
# covers: mzlab/web/disegno-avvio.js, mzlab/web/disegno-barra.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
r = Run(port=8997, wd="/tmp/wd_disegno_focus")
fail = []
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.set_viewport_size({"width": 1440, "height": 900})
        # every focus() that reaches the browser inside the Ketcher frame is logged with the activation state of the frame (the guard returns before this wrapper)
        pg.context.add_init_script("(() => { if (!location.href.includes('ketcher/index.html')) return; window.__fk = []; const o = HTMLElement.prototype.focus;"
                                   " HTMLElement.prototype.focus = function (x) { __fk.push([String(this.className), navigator.userActivation.hasBeenActive]); return o.call(this, x); }; })()")
        pg.goto(f"http://127.0.0.1:{r.port}/#/draw")
        pg.wait_for_function("!!(window.TPDraw && TPDraw.ready())", timeout=60000)
        T = ("(() => { const d = document.querySelector('#kframe').contentDocument; let t = d.querySelector('textarea.cliparea');"
             " if (!t) { t = d.createElement('textarea'); t.className = 'cliparea'; d.body.appendChild(t); } t.blur(); return new Promise(res => d.defaultView.setTimeout(() => { t.focus(); res(d.activeElement === t); }, 50)); })()")
        # Playwright's evaluate counts as a user gesture; a raw CDP call does not
        cdp = pg.context.new_cdp_session(pg)
        ev = lambda x: cdp.send("Runtime.evaluate", {"expression": x, "awaitPromise": True, "returnByValue": True, "userGesture": False})["result"].get("value")
        pg.reload()        # a new document starts without user activation (the first visit's evaluate calls of the harness gave it)
        ev("new Promise(r => { const i = setInterval(() => { if (window.TPDraw && TPDraw.ready()) { clearInterval(i); r(1); } }, 100); })")       # in the page: no gesture, no pause here
        if ev(T): fail.append("the clipboard textarea took focus before any gesture")
        early = ev("JSON.stringify(document.querySelector('#kframe').contentWindow.__fk.filter(e => e[0].includes('cliparea') && !e[1]))")
        if early != "[]": fail.append(f"Ketcher focused its clipboard textarea in the frame before any gesture (the cold start of a direct #/draw address): {early}")
        box = pg.locator("#kframe").bounding_box(); pg.mouse.click(box["x"] + box["width"] / 2, box["y"] + box["height"] / 2)
        if not pg.evaluate(T): fail.append("the clipboard textarea cannot be focused after a click in the frame")
        # the calculator opened while the editor still loads keeps every letter: Ketcher does not take the focus from a field of the page
        pg.close(); pg = r.page(p); pg.click("#nav [data-v=draw]"); pg.click("#np-calc2"); pg.wait_for_selector("#calcin:focus")
        if pg.evaluate("TPDraw.ready()"): fail.append("the editor was ready before the calculator opened: nothing is tested")
        typed = 0
        for _ in range(600):
            pg.keyboard.press("C"); typed += 1
            if pg.evaluate("TPDraw.ready() && !document.querySelector('#kframe').classList.contains('kwait')"): break
            pg.evaluate("new Promise(f => setTimeout(f, 50))")
        now = pg.evaluate("[document.activeElement.id, Q('#calcin').value]")
        if now != ["calcin", "C" * typed]: fail.append(f"the editor took the focus from the calculator: {now}, {typed} letters typed")
        # the calculator closed while the editor still loads: its toolbar button keeps the focus it got back
        for how in ("Escape", "#calcx"):
            pg.close(); pg = r.page(p); pg.click("#nav [data-v=draw]"); pg.click("#np-calc2"); pg.wait_for_selector("#calcin:focus")
            pg.keyboard.press(how) if how == "Escape" else pg.click(how)
            if pg.evaluate("TPDraw.ready()"): fail.append(f"the editor was ready before the calculator closed ({how}): nothing is tested")
            pg.wait_for_function("TPDraw.ready() && !document.querySelector('#kframe').classList.contains('kwait')", timeout=60000)
            now = pg.evaluate("document.activeElement.id")
            if now != "np-calc2": fail.append(f"the editor took the focus from the calculator button ({how}): {now}")
        box = pg.locator("#kframe").bounding_box(); pg.mouse.click(box["x"] + box["width"] / 2, box["y"] + box["height"] * 0.8)
        if not pg.evaluate(T): fail.append("after the calculator the clipboard textarea cannot be focused with a click in the frame")
finally:
    r.close()
print("FAIL: " + "; ".join(fail) if fail else "OK")
sys.exit(1 if fail else 0)
