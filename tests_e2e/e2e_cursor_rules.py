"""Mouse cursor rules (UI-CURSOR-RULES, docs/agenti/ui-cursor.md): the hand on what a click runs, the arrow on what is off (also inside it), the I-beam in fields, the cross on a plot."""
# covers: mzlab/web/app.css
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *

PROBE = ("<button id=k-on>a</button><button id=k-off disabled><span id=k-off-in>b</span></button>"
         "<div role=tab id=k-tab>t</div><div role=menuitem aria-disabled=true id=k-mi><span id=k-mi-in>m</span></div>"
         "<label id=k-tick><input type=checkbox>x</label><label id=k-name>n <input id=k-field type=text></label><details><summary id=k-sum>s</summary></details>")
WANT = {"k-on": "pointer", "k-off": "default", "k-off-in": "default", "k-tab": "pointer", "k-mi": "default", "k-mi-in": "default",
        "k-tick": "pointer", "k-name": "default", "k-field": "text", "k-sum": "pointer"}
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e).split("\n")[0][:240]))
r = Run(port=8830, wd="/tmp/wd_cursor")
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.set_viewport_size({"width": 1280, "height": 800})
        def controls():
            got = pg.evaluate("""html => { const d = document.createElement('div'); d.innerHTML = html; document.body.appendChild(d);
              const o = {}; for (const e of d.querySelectorAll('[id]')) o[e.id] = getComputedStyle(e).cursor; d.remove(); return o; }""", PROBE)
            assert got == WANT, got
        step("controls: hand when a click runs, arrow when off, I-beam in a field", controls)
        def page_controls():
            assert pg.evaluate("getComputedStyle(document.querySelector('#sb-toggle')).cursor") == "pointer", "the side panel button shows no hand"
        step("the side panel button shows the hand", page_controls)
        def plot():
            pg.evaluate("(()=>{const c=document.createElement('div');c.className='pnl';c.id='k-pnl';c.innerHTML='<canvas></canvas>';document.body.appendChild(c)})()")
            assert pg.evaluate("getComputedStyle(document.querySelector('#k-pnl canvas')).cursor") == "crosshair"
            pg.evaluate("document.querySelector('#k-pnl').remove()")
        step("a plot shows the cross", plot)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300])); r.close()
for nme, st in steps: print(("OK   " if st == "ok" else "FAIL ") + nme + ("" if st == "ok" else "  " + st))
r.report()
sys.exit(0 if all(s == "ok" for _, s in steps) else 1)
