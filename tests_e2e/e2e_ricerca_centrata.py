# e2e_ricerca_centrata: in the Search window the line under the field spans the whole window: its ends are those of the box, the same room left and right of the results
import os, sys; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e).split("\n")[0][:300]))
r = Run(port=8886, wd="/tmp/wd_ricerca_centrata")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        def line():
            pg.keyboard.press("Control+k"); pg.wait_for_selector("#pal-in", state="visible"); pg.fill("#pal-in", "a")
            pg.wait_for_selector("#pal-l li[role=option]")
            m = pg.evaluate("""() => { const b = document.querySelector('#paletta .pal-b').getBoundingClientRect(), i = document.querySelector('#pal-l').getBoundingClientRect(), l = document.querySelector('#pal-l li[role=option]').getBoundingClientRect();
              return {left: i.left - b.left, right: b.right - i.right, rowLeft: l.left - b.left, rowRight: b.right - l.right}; }""")
            assert abs(m["left"]) < 2 and abs(m["right"]) < 2, f"line does not span the box: {m}"
            assert abs(m["rowLeft"] - m["rowRight"]) < 2, f"results not centred in the box: {m}"
        step("the line under the field (top border of the list) spans the box and the results are centred", line)
finally:
    r.close(); r.report()
print("\nSTEPS"); [print(" ", s) for s in steps]
sys.exit(1 if any(s[1] != "ok" for s in steps) else 0)
