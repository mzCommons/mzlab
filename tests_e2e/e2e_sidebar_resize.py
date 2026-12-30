"""A docked Files sidebar takes the whole touch drag and releases a cancelled gesture."""
# covers: mzlab/web/barra.js, mzlab/web/app-touch-map.css, mzlab/web/app-sidebar.css
from lib import *

r = Run(port=9198, wd="/tmp/wd_sidebar_resize")
step = steps = Steps(show=True)
try:
    with sync_playwright() as p:
        pg = r.page(p, touch=True, is_mobile=True, viewport={"width": 1180, "height": 820})
        stage(pg, [mz(f) for f in FILES[:2]])
        pg.click("text=Load data")
        ready(pg)
        pg.evaluate("BARRA.show('file',{noFocus:true,instant:true})")
        handle = pg.locator("#sidebar-resize-handle")
        handle.wait_for()
        cdp = pg.context.new_cdp_session(pg)

        def dock(side):
            pg.evaluate("s=>{ BARRA.setSide(s,{announce:false}); BARRA.setWidth(340) }", side)
            frames(pg, 3)

        def touch(kind, x=None, y=None):
            points = [] if x is None else [{"x": x, "y": y}]
            cdp.send("Input.dispatchTouchEvent", {"type": "touch" + kind, "touchPoints": points})

        def drag(side):
            dock(side)
            box = handle.bounding_box()
            assert box["width"] >= 24
            assert handle.evaluate("""el=>{
                const r=el.getBoundingClientRect();
                return [r.left+1,r.left+r.width/2,r.right-1].every(x=>document.elementFromPoint(x,r.top+r.height/2)===el);
            }"""), "both edges and the center must accept touches"
            x, y = box["x"] + box["width"] / 2, box["y"] + box["height"] / 2
            touch("Start", x, y)
            for i in range(1, 7):
                touch("Move", x + i * (16 if side == "left" else -16), y)
            touch("End")
            frames(pg, 3)
            assert abs(pg.evaluate("BARRA.width") - 436) <= 2, "the whole drag changes the width"
            assert not pg.evaluate("document.body.classList.contains('sb-resizing')")

        for side in ("left", "right"):
            step(f"drag the full width of the {side} handle", lambda: drag(side))

        def cancel():
            dock("left")
            box = handle.bounding_box()
            touch("Start", box["x"] + 5, box["y"] + box["height"] / 2)
            assert pg.evaluate("document.body.classList.contains('sb-resizing')")
            touch("Cancel")
            frames(pg, 2)
            pg.mouse.move(510, 360)
            assert pg.evaluate("BARRA.width") == 340, "a later pointer move must not resize Files"
            assert not pg.evaluate("document.body.classList.contains('sb-resizing')")

        step("a cancelled touch releases the sidebar", cancel)

        def lose_capture():
            dock("right")
            box = handle.bounding_box()
            x, y = box["x"] + box["width"] / 2, box["y"] + box["height"] / 2
            handle.evaluate("""el=>el.addEventListener('gotpointercapture',
                e=>el.releasePointerCapture(e.pointerId), {once:true})""")
            pg.mouse.move(x, y)
            pg.mouse.down()
            try:
                assert pg.evaluate("document.body.classList.contains('sb-resizing')")
                pg.mouse.move(x - 100, y, steps=4)
                assert not pg.evaluate("document.body.classList.contains('sb-resizing')")
            finally:
                pg.mouse.up()

        step("losing pointer capture ends the drag before release", lose_capture)
finally:
    r.close()
bad = [e for e in r.errs if e[0] == "pageerror"]
if bad or any(s[1] != "ok" for s in steps): r.report()
assert len(steps) == 4 and all(s[1] == "ok" for s in steps) and not bad
