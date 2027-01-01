"""A file read in part says so where the file list is off screen (tablets and phones hide the side panel, and anyone can close it): the notice names the file and the
scans that are missing. With the list on screen its row already says it, and no notice appears (SMALL-SCREEN-CUT-SILENT)."""
# covers: mzlab/web/upload-helpers.js, mzlab/web/shell.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
step = steps = Steps()
tmp = Path(tempfile.mkdtemp())
data = (ROOT / "mzlab" / "web" / "esempi" / "FullScan-0min.mzML").read_bytes()
cut = tmp / "cut.mzML"; cut.write_bytes(data[:len(data) // 2])
NOTICE = "#unopen:not([hidden]) [data-cut]"
ON_TOP = """() => ['[data-cut]', '[data-a=close]'].every(q => { const e = document.querySelector('#unopen ' + q), r = e.getBoundingClientRect();
  return r.top >= 0 && r.bottom <= innerHeight && e.contains(document.elementFromPoint(r.x + 12, r.y + r.height / 2)); })"""


def open_cut(pg):
    wait_for_js(pg, "typeof E !== 'undefined' && !!document.getElementById('pick').onchange", 60000)
    pg.set_input_files("#pick", [str(cut)])
    wait_for_js(pg, "E.files.length === 1 && !(E.pending || []).length && !UPBUSY", 60000); ready(pg)


def told(pg):
    open_cut(pg)
    pg.wait_for_selector(NOTICE)
    text = pg.inner_text(NOTICE)
    assert "cut.mzML" in text and "partial read" in text and not pg.is_visible("#flst"), text
    pg.wait_for_timeout(800)      # a phone scrolls to the charts after the loading: the notice is looked at after that
    assert pg.evaluate(ON_TOP), "the notice and its Close button are on the screen, over everything"
    pg.click("#unopen [data-a=close]")
    assert not pg.is_visible("#unopen")


r = Run(port=free_port(), wd=str(tmp / "wd"))
try:
    with sync_playwright() as p:
        pg = r.page(p)
        pg.set_viewport_size({"width": 1280, "height": 900})

        def hidden():
            wait_for_js(pg, "!!document.getElementById('pick').onchange", 60000)
            pg.keyboard.press("Control+b")
            wait_for_js(pg, "!document.getElementById('flst').offsetParent")
            told(pg)
        step("the side panel closed by hand: the notice names the file read in part", hidden)

        def small(**kw):
            page = r.b.new_context(has_touch=True, is_mobile=True, reduced_motion="reduce", **kw).new_page()
            one_load(page)
            page.add_init_script("try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1')}catch(_){}")
            page.goto(f"http://127.0.0.1:{r.port}/")
            return page

        step("a tablet held upright: the same notice", lambda: told(small(viewport={"width": 810, "height": 1080})))
        step("a phone held sideways: the same notice", lambda: told(small(viewport={"width": 844, "height": 390})))

        def wide():
            page = small(viewport={"width": 1280, "height": 900})
            open_cut(page)
            page.wait_for_selector("#flst [data-partial]")
            page.wait_for_timeout(900)      # the notice is placed half a second after the loading ends
            assert page.query_selector(NOTICE) is None, page.inner_text("#unopen")
        step("the list on screen: its row says it, no notice", wide)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300])); r.close()
for nme, st in steps: print(("OK   " if st == "ok" else "FAIL ") + nme + ("" if st == "ok" else "  " + st))
r.report()
sys.exit(0 if all(s == "ok" for _, s in steps) else 1)
