"""The library window and the «Libraries» tab offer the MSn tree search only for a file that has a precursor tree (synthetic MSn infusion), and not for an MS2-only file."""
# covers: mzlab/web/libreria-msn.js, mzlab/web/libreria-finestra.js, mzlab/web/ident-pannello.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_hr import synth, load
sys.path.insert(0, str(ROOT))
from TP_Mine.tests.msn_synth import write_msn, caffeine_nodes

steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e).split("\n")[0][:300]))

MSP = "Name: Synthetic\nPrecursorMZ: 195.0877\nIon_mode: Positive\nPrecursor_type: [M+H]+\nNum Peaks: 2\n138.0662\t100\n110.0713\t40\n"
OPEN = """(async () => { const f = E.files[E.cur];
  await LIB.whatIs({}, {peaks: [[138.0662, 100], [110.0713, 40]], prec: 195.0877, pol: 1, f, rt: 1, title: "t"}); })()"""

def run(files, expect, tab=False):
    r = Run(port=8979 + 2 * int(tab) + (0 if expect else 1), wd="/tmp/wd_lib_msn" + str(int(expect)) + str(int(tab)))
    try:
        with sync_playwright() as p:
            pg = r.page(p)
            load(pg, files, 6000, 2 if tab and not expect else 1)
            pg.evaluate("LIB.open()")
            pg.wait_for_function("document.querySelector('#libdlg') && document.querySelector('#libdlg').open")
            pg.set_input_files("#lib-file", {"name": "p.msp", "mimeType": "text/plain", "buffer": MSP.encode()})
            wait_for_js(pg, "document.querySelectorAll('#lib-list tr').length === 2")
            pg.keyboard.press("Escape")
            if tab:
                pg.evaluate("BARRA.setTab('idn')"); pg.wait_for_selector("#idn-go", timeout=15000)
                pg.evaluate("LIB.queryOf = () => ({peaks: [[138.0662, 100], [110.0713, 40]], prec: 195.0877, pol: 1, f: E.files[E.cur], rt: 1})")
                pg.evaluate("IDP.render(document.querySelector('#hri-body'), {level: 2}, () => false)"); pg.wait_for_selector("#hri-body input[data-id]", timeout=15000)
            else:
                pg.evaluate(OPEN)
                pg.wait_for_selector("#libwhat[open] #lw-detail")
            pg.evaluate("import('./static/libreria-msn.js').then(() => new Promise(r => setTimeout(r, 0)))")   # the block is mounted once this module has loaded
            has = pg.locator("#hri-body #lw-msn" if tab else "#lw-msn").count()
            assert (has == 1) == expect, has
            if expect:
                pg.locator("#lw-msn summary").click()
                pg.wait_for_selector("#lw-msn #ig-find-go")
    finally:
        r.close()

D = synth("libmsn")
F = write_msn(D / "MSn_synth_t01.mzML", caffeine_nodes(), n_scans=12)
step("an MSn infusion shows the tree search block, filled at the first opening", lambda: run([F], True))
step("the «Libraries» tab shows the same block for the MSn infusion", lambda: run([F], True, True))
step("an MS2-only file shows no block", lambda: run([mz("B_MS2-t15")], False))
step("an MS2-only file shows no block in the tab", lambda: run([D / "HR_DDA-Exploris-t30.mzML"], False, True))
bad = [s for s in steps if s[1] != "ok"]
for s in steps: print(s)
sys.exit(1 if bad else 0)
