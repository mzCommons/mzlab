"""A clicked graph canvas shows no dark box, not even after keys (arrows, +/-) used on it; reached with Tab it shows a discreet ring (translucent accent, 2 px), in every panel type with a canvas."""
# covers: mzlab/web/eventi.js, mzlab/web/app.css
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e).split("\n")[0][:400]))
OUT = "(sel)=>{const c=document.querySelector(sel),s=getComputedStyle(c);return {st:s.outlineStyle,w:parseFloat(s.outlineWidth)||0,col:s.outlineColor,fv:c.matches(':focus-visible'),ptr:c.dataset.ptr||''}}"
r = Run(port=8981, wd="/tmp/wd_anello_canvas")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        stage(pg, [mz("B_FullMass-t0"), mz("B_MS2-t15")]); open_first(pg); ready(pg)      # a chromatogram and a spectrum: without files there is no canvas to click
        sel = ".pnl canvas"
        def clicked():
            n = pg.evaluate("document.querySelectorAll('.pnl canvas').length"); assert n > 0
            for i in range(min(n, 4)):
                cv = pg.locator(".pnl canvas").nth(i)
                if not cv.is_visible(): continue
                box = cv.bounding_box(); pg.mouse.click(box["x"] + box["width"] / 2, box["y"] + box["height"] / 2)
                for k in ("ArrowRight", "ArrowLeft", "Equal", "Minus"): pg.keyboard.press(k)
                res = pg.evaluate("(i)=>{const c=document.querySelectorAll('.pnl canvas')[i],s=getComputedStyle(c);return {st:s.outlineStyle,fv:c.matches(':focus-visible'),f:document.activeElement===c}}", i)
                if res["f"]: assert res["st"] == "none", (i, res)
            # focus that drops for a moment and is given back by code (a panel drawn again, a window over the graph closed) is still the focus of the click
            back = pg.evaluate("()=>{const c=document.activeElement;if(!c||c.tagName!=='CANVAS')return 'no canvas';c.blur();c.focus();return getComputedStyle(c).outlineStyle}")
            assert back == "none", back
            # the same when the focus goes to another element for a moment (a panel drawn again moves it) and code gives it back
            away = pg.evaluate("()=>{const c=document.activeElement,b=document.querySelector('header button');if(!c||c.tagName!=='CANVAS'||!b)return 'no canvas';b.focus();c.focus();return getComputedStyle(c).outlineStyle}")
            assert away == "none", away
        step("clicked canvas: no outline after arrow keys and +/-", clicked)
        def tabbed():
            pg.keyboard.press("Tab")                                                          # Tab ends the mark a click left on the canvas
            pg.evaluate("document.activeElement&&document.activeElement.blur()")
            pg.evaluate("document.querySelector('.pnl canvas').focus({focusVisible:true})")
            d = pg.evaluate(OUT, sel); assert d["st"] == "solid" and d["w"] <= 2 and "color(" in d["col"] or "rgba" in d["col"], d
        step("keyboard focus: discreet translucent ring", tabbed)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
if any(s != "ok" for _, s in steps): sys.exit(1)
