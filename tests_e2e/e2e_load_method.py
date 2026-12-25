# covers: mzlab/web/eventi.js, mzlab/web/explore.js, mzlab/web/lang/en/method.js
"""The Method window offers a generic «Load method» (no extension in the label); a method loaded there is checked against the open sample."""
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e_load_method.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + str(e).split("\n")[0][:240]))
MRM_DAM = DAM.parent / "Lab_inq_MRM_Carba.dam"
r = Run(port=8965, wd="/tmp/wd_load_method")
try:
    if not MRM_DAM.exists():
        print("SKIP no .dam file (Lab_inq_MRM_Carba.dam)"); raise SystemExit
    with sync_playwright() as p:
        pg = r.page(p)
        pg.set_input_files("#pick", [mz("B_FullMass-t0")]); pg.wait_for_selector("text=Load data", timeout=30000)
        pg.click("text=Load data"); ready(pg)
        pg.click("#np-method"); pg.wait_for_selector("#m-load", timeout=20000)
        def label():
            t = pg.inner_text("#m-load").strip()
            assert t == "Load method", t                                   # no .dam in the label: any maker's method fits
        step("the button says «Load method» without an extension", label)
        def load():
            with pg.expect_file_chooser() as fc: pg.click("#m-load")
            fc.value.set_files(str(MRM_DAM))
            pg.wait_for_function("() => document.querySelector('#bigbody') && /Type of experiment/.test(document.querySelector('#bigbody').innerText)", timeout=30000)
        step("a loaded method is checked against the sample: the check table of the Method window appears", load)
        def notice():
            assert pg.is_visible("#methwarn"), "visible notice"
            assert "does not match" in pg.inner_text("#methwarn")
        step("a method of another experiment type gives the notice", notice)
    r.close()
except SystemExit:
    try: r.close()
    except Exception: pass
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
