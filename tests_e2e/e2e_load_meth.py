# covers: mzlab/web/eventi.js, mzlab/web/lr.js, mzlab/web/rust-worker-lab.js, mzlab/web/shell.js
"""«Load method» takes a Thermo .meth: the thermo module reads it, the engine compares it with the open sample like a .dam (METHOD-LOAD-MEMO-THERMO-SITE)."""
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "tools"))
from lib import *
import meth_sintetico
step = steps = Steps()
from pathlib import Path
Path("/tmp/wd_load_meth_files").mkdir(exist_ok=True)
METH = meth_sintetico.write(Path("/tmp/wd_load_meth_files/fusion.meth"))
r = Run(port=8966, wd="/tmp/wd_load_meth")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        pg.set_input_files("#pick", [mz("B_FullMass-t0")]); pg.wait_for_selector("text=Load data", timeout=30000)
        pg.click("text=Load data"); ready(pg)
        pg.click("#np-method"); pg.wait_for_selector("#m-load", timeout=20000)
        def load():
            with pg.expect_file_chooser() as fc: pg.click("#m-load")
            assert ".meth" in (fc.value.element.get_attribute("accept") or ""), "the picker offers .meth"
            fc.value.set_files(str(METH))
            pg.wait_for_function("() => document.querySelector('#bigbody') && /Type of experiment/.test(document.querySelector('#bigbody').innerText)", timeout=60000)
        step("a .meth loaded in the Method window is checked against the sample", load)
        def named():
            assert "fusion.meth" in pg.inner_text("#bigbody"), pg.inner_text("#bigbody")[:300]
        step("the check names the method", named)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
