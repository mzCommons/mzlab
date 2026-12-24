# covers: mzlab/web/eventi.js, mzlab/web/lr.js, mzlab/web/rust-worker-lab.js, mzlab/web/shell.js
"""A Waters MassLynx .EXP and a Shimadzu .lcm are methods like a .dam: «Load method» checks them against the open sample, they stay after a reload, a cut file says why (METHOD-LOAD-WATERS, METHOD-LOAD-SHIMADZU)."""
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "tools"))
from lib import *
import exp_sintetico, lcm_sintetico
steps, NAMES = [], ["scan.EXP", "cut.EXP", "product.lcm", "cut.lcm"]
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e_load_exp.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + str(e).split("\n")[0][:240]))
DIR = exp_sintetico.write("/tmp/wd_load_exp_files")
lcm_sintetico.write(DIR)
r = Run(port=8967, wd="/tmp/wd_load_exp")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        pg.set_input_files("#pick", [mz("B_FullMass-t0")]); pg.wait_for_selector("text=Load data", timeout=30000)
        pg.click("text=Load data"); ready(pg)
        def load(name, want):
            with pg.expect_file_chooser() as fc: pg.click("#m-load")
            accept = fc.value.element.get_attribute("accept") or ""
            assert ".exp" in accept and ".lcm" in accept, "the picker offers .exp and .lcm"
            fc.value.set_files(str(DIR / name))
            pg.wait_for_function("t => (document.querySelector('#bigbody') || {}).innerText?.includes(t)", arg=want, timeout=60000)
            return pg.inner_text("#bigbody")
        pg.click("#np-method"); pg.wait_for_selector("#m-load", timeout=20000)
        def scan():
            t = load("scan.EXP", "Type of experiment")
            # the rows every sample gives: a file without a declared scan window has no row for the m/z range
            assert "scan.EXP" in t and "Waters" in t and "Run time" in t, t[:600].replace("\n", " | ")
            assert "PDA" not in t.split("Does the method match", 1)[-1].split("Source and compound", 1)[0], "no diode-array row from a method that says nothing of it"
        step("a Waters .EXP loaded in the Method window is checked against the sample", scan)
        step("a cut file is named with the reason", lambda: load("cut.EXP", "1 of 2 functions"))
        def shown(name, want):
            """With several methods the page shows the one that differs least: choose `name` in the list."""
            pg.select_option("#m-sel", label=name)
            pg.wait_for_function("t => (document.querySelector('#bigbody') || {}).innerText?.includes(t)", arg=want, timeout=60000)
            return pg.inner_text("#bigbody")
        def shimadzu():
            load("product.lcm", "product.lcm")
            t = shown("product.lcm", "Shimadzu")
            assert "Run time" in t, t[:600].replace("\n", " | ")
            load("cut.lcm", "cut.lcm"); shown("cut.lcm", "600 of 1642 bytes")
        step("a Shimadzu .lcm is checked the same way and a cut one says why", shimadzu)
        def kept():
            names = "async () => (await (await fetch('api/state')).json()).methods.map(m => m.name)"
            assert pg.evaluate(names) == NAMES, pg.evaluate(names)
            pg.reload(); pg.wait_for_function("async n => (await (await fetch('api/state')).json()).methods.length === n", arg=len(NAMES), timeout=60000)
            assert pg.evaluate(names) == NAMES, pg.evaluate(names)
        step("the methods are kept with the files after a reload", kept)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
