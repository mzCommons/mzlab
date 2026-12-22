"""An mzML copied only in part (a demo file cut in half) says so in the chart view: its row of the file list shows the percent read, the tooltip the counts and to copy the file
again, with no «Donate this file» link; the notice is still there after a reload, and a whole file beside it has none. A file with one broken spectrum shows «Read in part»."""
# covers: mzlab/web/lista-file, mzlab/web/lr.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
ES = ROOT / "mzlab" / "web" / "esempi"
WHOLE = ES / "FullScan-0min.mzML"
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL: " + str(e)[:400].replace("\n", " / ")))
tmp = Path(tempfile.mkdtemp())
data = WHOLE.read_bytes()
def variant(name, content):
    f = tmp / f"{name}.mzML"; f.write_bytes(content); return str(f)
cut = variant("cut", data[:len(data) // 2])
at = data.index(b"<cvParam", data.index(b"<spectrum ", len(data) // 3)) + 4      # a tag that breaks into another one
torn = variant("torn", data[:at] + b"<" + data[at + 1:])
def load(pg, path, n):
    if n == 1: stage(pg, [path]); pg.click("text=Load data")
    else:
        pg.click("#addf"); pg.set_input_files("#pick", [path]); pg.wait_for_function("document.querySelectorAll('#flist input[data-k=use]').length >= 1"); pg.click("#opbtn")
    wait_for_js(pg, f"E.files.length === {n} && !(E.pending || []).length"); ready(pg)
def chips(pg, name): return pg.locator(f'#dfiles .fl[data-tip*="{name}"] [data-partial]')
def chip(pg, name="cut"):
    c = chips(pg, name); assert c.count() == 1, pg.inner_text("#dfiles")
    return {"n": int(c.get_attribute("data-partial")), "text": c.inner_text(), "tip": c.get_attribute("title") or c.get_attribute("data-tip") or "", "tag": c.evaluate("e => e.tagName"), "focus": c.evaluate("e => e.tabIndex")}
r = Run(port=free_port(), wd=str(tmp / "wd"))
try:
    with sync_playwright() as p:
        pg = r.page(p); seen = {}
        def says():
            load(pg, cut, 1); c = seen["cut"] = chip(pg)
            assert c["n"] > 0 and "%" in c["text"], c
            assert "Check the copy" in c["tip"] and "onate" not in c["tip"] and c["tag"] == "ABBR" and c["focus"] == 0, c
        step("a file cut in half says how much was read, and to check the copy", says)
        def reload():
            pg.reload(); wait_for_js(pg, "typeof E !== 'undefined' && E.files.length === 1 && !(E.pending || []).length"); ready(pg)
            assert chip(pg) == seen["cut"], chip(pg)
        step("the notice stays after a reload", reload)
        def whole():
            load(pg, str(WHOLE), 2); assert chips(pg, WHOLE.stem).count() == 0 and chip(pg) == seen["cut"], pg.inner_text("#dfiles")
        step("a whole file beside it has no notice", whole)
        def broken():
            load(pg, torn, 3); c = chip(pg, "torn")
            assert c["n"] == 1 and "part" in c["text"] and "damaged" in c["tip"], c
        step("one broken spectrum is told as damaged, not as a cut file", broken)
finally:
    r.close(); shutil.rmtree(tmp, ignore_errors=True)
bad = [s for s in steps if s[1] != "ok"]
for s in steps: print(s)
r.report() if bad else None
sys.exit(1 if bad else 0)
