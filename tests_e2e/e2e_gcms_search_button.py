"""«MS² search» is in the bar whenever a GC-MS file is shown, also when it is not the first file of the list, and leaves it when that file is unticked. No reload is needed."""
# covers: mzlab/web/explore.js, mzlab/web/barra.js, mzlab/web/amdis-azione.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
EX = ROOT / "mzlab" / "web" / "esempi"
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + " ".join(str(e).split())[:400]))
BTN = "document.querySelector('#stbar [data-cmd=idn]').checkVisibility()"
TICK = "([n, on]) => setVisOf([E.files.find(f => f.file === n)], on)"
r = Run(port=9303, wd="/tmp/wd_gcms_search_button")
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.set_viewport_size({"width": 1440, "height": 900})
        pg.set_input_files("#pick", [str(EX / x) for x in ("FullScan-0min.mzML", "GC-EI.mzML")]); wait_for_js(pg, "UPBUSY === 0 && OPENNOW.busy() === 0 && E.files.length === 2", 60000); ready(pg)
        def tick(on): pg.evaluate(TICK, ["GC-EI.mzML", on]); ready(pg); wait_for_js(pg, BTN if on else f"!{BTN}", 8000)
        pg.evaluate(TICK, ["FullScan-0min.mzML", True]); ready(pg)
        step("not there with the GC-MS file unticked", lambda: tick(False))
        step("there when it is ticked", lambda: tick(True))
        step("gone when it is unticked again", lambda: tick(False))
finally: r.close()
r.report(); print("\nSTEPS"); [print(" ", s) for s in steps]
if any(s[1] != "ok" for s in steps): sys.exit(1)
