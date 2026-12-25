"""Easter eggs (eggs.js): the 1 April axis title is on screen only and never in a saved panel image, the Konami code animates the chromatogram canvas."""
# covers: mzlab/web/eggs.js, mzlab/web/paletta.js, mzlab/web/carica.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
EX = ROOT / "mzlab" / "web" / "esempi"
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL: " + str(e).split("\n")[0][:300]))
r = Run(port=8941, wd="/tmp/wd_eggs")
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.set_viewport_size({"width": 1440, "height": 900})
        pg.set_input_files("#pick", [str(EX / "FullScan-0min.mzML")])
        pg.click("#opbtn"); ready(pg)
        def axis():
            wait_for_js(pg, "!!window.EGGS")
            # the spectrum of the open file, drawn on screen and then for a saved image, with every fillText recorded
            got = pg.evaluate("""async () => {
              const p = E.panels.find(q => q.type === 'spec' && q.cv && q.cv.isConnected); if (!p) return 'no spectrum panel';
              EGGS.today = new Date(2027, 3, 1);
              const seen = [], f0 = CanvasRenderingContext2D.prototype.fillText;
              CanvasRenderingContext2D.prototype.fillText = function (t, ...a) { seen.push(String(t)); return f0.call(this, t, ...a); };
              try {
                await draw(p); const screen = seen.splice(0);
                p._exp = true; EXPORTING = true;
                try { await draw(p); } finally { p._exp = false; EXPORTING = false; }
                const saved = seen.splice(0); await draw(p);
                return [screen.some(t => t.includes('approximately')), saved.some(t => t.includes('approximately')), saved.includes('m/z')];
              } finally { CanvasRenderingContext2D.prototype.fillText = f0; EGGS.today = null; }
            }""")
            assert got == [True, False, True], got
        pg.keyboard.press("ArrowUp")      # the first ↑ loads eggs.js
        step("1 April: «m/z (approximately)» on screen, the saved image keeps «m/z»", axis)
        def konami():
            pg.evaluate("document.activeElement && document.activeElement.blur()")
            for k in ["ArrowUp", "ArrowUp", "ArrowDown", "ArrowDown", "ArrowLeft", "ArrowRight", "ArrowLeft", "ArrowRight", "b", "a"]: pg.keyboard.press(k)
            wait_for_js(pg, "E.panels.some(p => p.type === 'chrom' && p.cv && p.cv.getAnimations().length > 0)")
        step("Konami code: the chromatogram canvas gets its 3 s animation", konami)
finally:
    r.close()
for n, s in steps: print(("PASS " if s == "ok" else "FAIL ") + n, "" if s == "ok" else s)
sys.exit(1 if any(s != "ok" for _, s in steps) else 0)
