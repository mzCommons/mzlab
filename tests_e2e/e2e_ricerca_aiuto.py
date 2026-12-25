"""Search box, help answers: a question («how to read the S/N») finds the help note of its «?» button and Enter opens it; «cite» gives the reference to copy."""
# covers: mzlab/web/ricerca-aiuto.js, mzlab/web/ricerca.js, mzlab/web/help.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
EX = ROOT / "mzlab" / "web" / "esempi"
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e_ricerca_aiuto.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + str(e).split("\n")[0][:300]))
r = Run(port=8921, wd="/tmp/wd_ricerca_aiuto")
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.set_viewport_size({"width": 1440, "height": 950})
        pg.set_input_files("#pick", [str(EX / "FullScan-0min.mzML")])
        pg.click("#opbtn"); ready(pg)
        def opn():
            pg.evaluate("document.activeElement && document.activeElement.blur()"); pg.keyboard.press("Control+k"); pg.wait_for_selector("#paletta:not([hidden])")
        rows = lambda: pg.inner_text("#pal-l")
        def typ(q, want):
            pg.fill("#pal-in", q); wait_for_js(pg, f"document.querySelector('#pal-l').innerText.includes({want!r})")
        def question():
            opn(); typ("how to read the S/N", "Signal-to-noise")
            pg.locator("#pal-l li[role=option]", has_text="Signal-to-noise").first.click()
            wait_for_js(pg, "(() => { const p = document.querySelector('#helppop'); return !!p && !p.hidden && p.innerText.includes('Signal-to-noise'); })()")
        step("«how to read the S/N»: the help note opens", question)
        def cite():
            pg.keyboard.press("Escape"); opn(); typ("cite", "Cite mzLab")
            pg.evaluate("navigator.clipboard.writeText = async text => { window.copiedCitation = text }")
            pg.locator("#pal-l li[role=option]", has_text="Cite mzLab").first.click()
            wait_for_js(pg, "document.querySelector('#toast-container') && document.querySelector('#toast-container').innerText.includes('Copied')")
            reference = pg.evaluate("window.copiedCitation")
            version = pg.evaluate("window.MZLAB_VERSION || '?'")
            assert reference.endswith(f"https://doi.org/10.5281/zenodo.24946752\nmzLab {version}"), reference
        step("«cite»: a row copies the reference", cite)
        step("no engine miss", lambda: (lambda m: m == [] or (_ for _ in ()).throw(AssertionError(m)))(pg.evaluate("window.MZLAB_LR_MISS || []")))
finally:
    r.close()
for s in steps: print("  ", s)
print("--- BROWSER ERRORS", len(r.errs))
for e in r.errs: print(e)
bad = [e for e in r.errs if "escape its sandboxing" not in str(e)]
sys.exit(1 if any(s[1] != "ok" for s in steps) or bad else 0)
