"""Area labels on overlaid traces (synthetic SIM .wiff of tools/wiff_sim.py, no laboratory data): only the SELECTED integration is labelled (owner decision),
whichever it is, in the colour of its trace; a click on another window moves the label to it; nothing selected, no label. Shift+I integrates every channel at the
cursor time (never forced), is listed in the shortcuts panel and is one undo step.
Needs the site and the .wasm (python3 tools/prepara_sito.py). Run from the repo root: python3 tests_e2e/e2e_etichetta_sel.py"""
# covers: mzlab/web/area-etichette.js, mzlab/web/azioni-tasti.js, tools/wiff_sim.py
import json, subprocess, sys, os, tempfile
from pathlib import Path
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *

steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e)[:900]))

D = Path(tempfile.mkdtemp(prefix="etichetta_sel_"))
subprocess.run([sys.executable, str(ROOT / "tools" / "wiff_sim.py"), str(D)], check=True, capture_output=True)
TRUE = json.loads((D / "sim3.json").read_text())
PK = TRUE["picchi"]
throw = lambda m: (_ for _ in ()).throw(AssertionError(m))
need = lambda c, m: c or throw(m)
P = "E.panels.find(q => q.type === 'mrm' && q._a)"
LBLS = f"{P}._a.lbls.filter(l => l.int).map(l => l.int.id)"
INTEG = """([ion, a, b]) => { const p = E.panels.find(q => q.type === 'mrm' && q._a), s = p._a.sr.filter(x => x.k === p._a.sr[0].k)[ion]; addInt(p, s, a, b, false); return p.ints[p.ints.length - 1].id; }"""

r = Run(port=8877, wd="/tmp/wd_etichetta_sel")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        stage(pg, [D / "sim3.wiff", D / "sim3.wiff.scan"]); pg.click("text=Load data"); ready(pg); wait_for_js(pg, "E.files.length >= 4", timeout=120000)
        open_first(pg)
        pg.click("#np-mrm"); wait_for_js(pg, "E.panels.some(p => p.type === 'mrm' && p._a)", timeout=60000)
        pg.evaluate("(() => { E.browse = false; E.files.forEach(f => { f.vis = true; }); const p = E.panels.find(q => q.type === 'mrm'); p.tr = ''; draw(p); })()")
        wait_for_js(pg, f"{P}._a.sr.length >= 4", timeout=60000)
        ids = [pg.evaluate(INTEG, [i, PK[1][i][0] - 0.15, PK[1][i][0] + 0.15]) for i in range(4)]
        def selected():
            for one in ids:
                pg.evaluate(f"(async () => {{ const p = {P}; p.isel = {one}; await draw(p); }})()")
                wait_for_js(pg, f"{LBLS}.length > 0 && {LBLS}.every(i => i === {one})", timeout=30000)
            pg.evaluate(f"(async () => {{ const p = {P}; p.isel = null; await draw(p); }})()")
            wait_for_js(pg, f"{LBLS}.length === 0", timeout=30000)
        step("only the selected integration is labelled; none selected, none labelled", selected)
        def click_moves():
            pg.evaluate(f"(async () => {{ const p = {P}; p.isel = {ids[0]}; p.imode = null; await draw(p); }})()")
            b = pg.evaluate(f"(() => {{ const p = {P}, r = p.cv.getBoundingClientRect(), i = p.ints.find(x => x.id === {ids[1]}); return [r.x + p._a.X((i.a + i.b) / 2), r.y + p._a.H - M.b - 3]; }})()")
            pg.mouse.move(*b, steps=3)
            need(set(pg.evaluate(LBLS)) == {ids[0]}, ("the pointer alone labels nothing more", pg.evaluate(LBLS)))
            pg.mouse.click(*b)
            wait_for_js(pg, f"{P}.isel === {ids[1]} && {LBLS}.length > 0 && {LBLS}.every(i => i === {ids[1]})", timeout=30000)
        step("a click on another window selects it and moves the label; the pointer alone changes nothing", click_moves)
        def key():
            pg.evaluate(f"(() => {{ const p = {P}; p.ints.length = 0; p.isel = null; p.cur = {PK[1][0][0]}; draw(p); p.cv.focus(); }})()")
            wait_for_js(pg, f"{P}.ints.length === 0", timeout=30000)
            b = pg.evaluate(f"(() => {{ const r = {P}.cv.getBoundingClientRect(); return [r.x + {P}._a.X({PK[1][0][0]}), r.y + M.t + 60]; }})()"); pg.mouse.move(*b); frames(pg, 2)
            pg.keyboard.press("Shift+I")
            wait_for_js(pg, f"{P}.ints.length >= 1", timeout=60000)
            need(pg.evaluate(f"{P}.ints.every(i => !(i.click && i.click.forced))"), "never forced")
            pg.keyboard.press("Control+z"); wait_for_js(pg, f"{P}.ints.length === 0", timeout=30000)
        step("Shift+I integrates the channels at the cursor time in one undo step", key)
        def listed():
            pg.keyboard.press("?"); wait_for_js(pg, "!!document.querySelector('#scorc[open]')", timeout=30000)
            need(pg.evaluate("[...document.querySelectorAll('#scorc li')].some(l => l.textContent.includes(I18N.t('int.menu.atrt')))"), "listed in the shortcuts panel")
            pg.keyboard.press("Escape")
        step("the shortcut is in the keyboard help", listed)
        step("no page error", lambda: (lambda e: e and throw(e))([x for x in r.errs if x[0] == "pageerror"]))
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
r.report()
