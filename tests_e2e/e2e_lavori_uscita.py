"""Leaving the site while a job runs (LAVORI in progresso.js): the browser's `beforeunload` prompt is armed while synthetic files load and while a sample's
.mzML is being written for «Download», and disarmed as soon as nothing runs; an idle page never asks. Needs the site and the .wasm. Run: python3 tests_e2e/e2e_lavori_uscita.py"""
# covers: mzlab/web/progresso.js, mzlab/web/conversione.js, mzlab/web/export-pezzi.js
import sys, os, tempfile; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
import synth
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e).split("\n")[0][:260]))
D = tempfile.mkdtemp(prefix="lavori_e2e_")
FILES = synth.make_series(D, [0, 5, 10], False, False)
r = Run(port=8873, wd="/tmp/wd_lavori")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        wait_for_js(pg, "!!window.LAVORI && typeof PROGRESSO !== 'undefined'")
        unload = lambda: pg.evaluate("!window.dispatchEvent(new Event('beforeunload', { cancelable: true }))")      # true = a handler asks the browser to prompt

        def idle():
            assert not unload() and pg.evaluate("LAVORI.jobs().total") == 0, "an idle page asks nothing"
        step("idle page: no prompt", idle)

        def loading():
            pg.evaluate("window.__seen = []; PROGRESSO.subscribe(() => __seen.push([LAVORI.jobs().index, LAVORI.armed()])); 0")      # «; 0»: a string that ends in a function is called by evaluate, and this one would unsubscribe      # LAVORI listens first: each entry is its state after the change
            stage(pg, FILES)
            wait_for_js(pg, "!PROGRESSO.busy()", timeout=90000)
            seen = pg.evaluate("__seen")
            assert any(i > 0 and a for i, a in seen), f"armed while files load: {seen[:6]}"
            assert not unload() and pg.evaluate("LAVORI.jobs().total") == 0, "disarmed once every file is loaded"
        step("loading files arms the prompt, the end disarms it", loading)

        def convert():
            pg.evaluate("""(() => { CONV.held = () => null; CONV.writes = () => true; CONV.make = () => new Promise(res => { window.__done = res; });
              window.__dl = CONV.download('x.raw'); })()""")
            wait_for_js(pg, "typeof window.__done === 'function'")
            assert unload() and pg.evaluate("LAVORI.jobs().convert") == 1, "armed while the .mzML is written"
            pg.evaluate("__done(null)"); pg.evaluate("window.__dl")
            assert not unload() and pg.evaluate("LAVORI.jobs().total") == 0, "disarmed when the writing ends (here: cancelled)"
        step("writing a sample's .mzML arms the prompt until it ends", convert)

        def checked():
            pg.evaluate("""(() => { LETTORI_MOD.valida = () => new Promise(res => { window.__ok = () => res(JSON.stringify({ files: [{ valid: true }] })); }); window.saveBlob = () => {}; saveBlob = window.saveBlob;
              const b = new Blob(['x']); CONV.held = () => null; CONV.make = async () => b; window.__dl = CONV.download('y.raw'); })()""")
            wait_for_js(pg, "typeof window.__ok === 'function'")
            assert unload(), "armed while the written .mzML is checked"
            pg.evaluate("__ok()"); pg.evaluate("window.__dl")
            assert not unload(), "disarmed after the download"
        step("the check of the written .mzML keeps the prompt armed", checked)

        def pieces():
            pg.evaluate("""() => { window.__dl = dl('big.csv', (async function* () { yield 'a'; await new Promise(res => { window.__more = res; }); yield 'b'; })(), 'text/plain'); return 0; }""")
            wait_for_js(pg, "typeof window.__more === 'function'")
            assert unload(), "armed while a long export is written"
            pg.evaluate("__more()"); pg.evaluate("window.__dl")
            assert not unload(), "disarmed when it is saved"
        step("a long export written in pieces arms the prompt until it is saved", pieces)
finally:
    r.close()
for s in steps: print("  ", s)
