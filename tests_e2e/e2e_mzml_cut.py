"""An mzML copied only in part (lista-file.js partialChip, lr.js partialStore): it opens with the scans it holds, its row in the file list says how much was read and to copy the file again,
with no «Donate this file» link, also after a reload; a whole file has no chip, nor the same name once the whole copy is loaded."""
# covers: mzlab/web/lista-file.js, mzlab/web/lr.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import re, tempfile
from lib import *
EX = ROOT / "mzlab" / "web" / "esempi"
tmp = Path(tempfile.mkdtemp()); steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e_mzml_cut.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + str(e).split("\n")[0][:240]))
def cut(name):
    b = (EX / name).read_bytes(); (tmp / name).write_bytes(b[:len(b) * 6 // 10])
    return int(re.search(rb'<spectrumList count="(\d+)"', b)[1])
r = Run(port=8943, wd="/tmp/wd_mzml_cut")
CHIP = "#flst [data-partial]"
def says(pg, declared):
    wait_for_js(pg, f"!!document.querySelector('{CHIP}')")
    c = pg.locator(CHIP); assert c.count() == 1, pg.inner_text("#flst")
    n = int(c.get_attribute("data-partial")); assert 0 < n < declared, n
    tag, tip, txt = c.evaluate("e => [e.tagName, e.title, e.textContent]")
    assert tag == "ABBR", "no link to donate a cut copy"
    got = float(re.search(r"[\d.]+", txt)[0]); assert txt.startswith("Read ") and abs(got - 100 * (declared - n) / declared) < .06, (txt, n, declared)
    nums = tip.replace(",", "").replace("\u202f", "").replace("\u00a0", ""); assert nums.startswith(f"{n} of {declared} scans") and "Copy the file again" in tip, tip
try:
    with sync_playwright() as p:
        for name, kind in (("FullScan-0min.mzML", "unit resolution"), ("HRMS-0min.mzML", "high resolution with MS2")):
            declared = cut(name); pg = r.page(p)
            def load(path): pg.set_input_files("#pick", [str(path)]); pg.click("#opbtn"); ready(pg); wait_for_js(pg, "E.files.length >= 1 && E.pending.length === 0")
            def opened(): load(tmp / name); says(pg, declared)
            step(f"{kind}: the row of a cut mzML says how much was read", opened)
            def reload():
                wait_for_js(pg, "!!document.querySelector('.pnl canvas')"); hold(pg, 1500); pg.reload(); wait_for_js(pg, "typeof E !== 'undefined' && E.files && E.files.length >= 1", 60000); says(pg, declared)
            step(f"{kind}: also after a reload", reload)
            r.b.close()
        pg = r.page(p)
        def whole():
            pg.set_input_files("#pick", [str(EX / "FullScan-0min.mzML")]); pg.click("#opbtn"); ready(pg); wait_for_js(pg, "E.files.length >= 1 && E.pending.length === 0")
            assert pg.locator(CHIP).count() == 0
        step("a whole file has no chip", whole)
finally:
    r.close(); r.report(); shutil.rmtree(tmp, ignore_errors=True)
print("\nSTEPS"); [print(" ", s) for s in steps]
