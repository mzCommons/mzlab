"""HR file list: only the first file (in list order) is open, groups DDA / Full Scan / MS2 / Infusion, a click opens another file, compact list folds groups."""
# covers: mzlab/web/ordine.js, mzlab/web/qqq-db
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
import re
from lib_hr import synth, load, hr_variants
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e_lista_hr.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + str(e).split("\n")[0][:240]))
D = synth("hrlista")
V = hr_variants(D / "HR_DDA-Exploris-t30.mzML", D)
r = Run(port=8923, wd="/tmp/wdhrlista")
GROUPS = "Array.from(document.querySelectorAll('#flst .fgh')).map(g=>g.querySelector('span:not(.chv)').textContent+'|'+g.querySelector('em').textContent)"
try:
    with sync_playwright() as p:
        pg = r.page(p)
        # the list keeps the order of the drop and opens its first file: the Full Scan file goes first
        load(pg, [V[0], D / "HR_DDA-Exploris-t30.mzML"] + V[1:], 6000, 5); pg.wait_for_timeout(1500)
        def first_only():
            v = pg.evaluate("E.files.map(f=>[f.file,f.vis])")
            assert [x[0] for x in v if x[1]] and all(x[0].startswith("HR_full-t5") for x in v if x[1]), v
            assert sum(1 for x in v if not x[1]) == 4, v
        step("only the first file (in list order) is open", first_only)
        def groups():
            g = pg.evaluate(GROUPS)
            assert sorted(g) == sorted(["Full Scan|1", "DDA|1", "PRM|1", "Infusion|1"]), g
        step("groups by acquisition mode: Full Scan, DDA (one row), PRM, Infusion", groups)
        def dda_name():
            assert pg.evaluate("E.files.filter(f=>f.dda).every(f=>!/Full Scan/.test(f.label))"), "a DDA file is named after the file only"
            assert "Full Scan" not in pg.inner_text("#flst .fl:has-text('HR_DDA') .nm")
        step("the DDA row has no '· Full Scan' suffix", dda_name)
        def auto_width():
            w = pg.evaluate("BARRA.width"); assert 280 <= w <= 340, w
            pg.evaluate("renderFileList()"); assert pg.evaluate("BARRA.width") == w
            assert pg.evaluate("Q('#flst .fl .nm').scrollWidth <= Q('#flst .fl .nm').clientWidth + 1"), "the names fit in the list"
        step("the side bar width follows the names (never above the default)", auto_width)
        def click_opens():
            if not pg.is_visible("#flst"): pg.click("#stbar [data-cmd=file]"); pg.wait_for_timeout(500)       # the side bar starts folded
            pg.click("#flst .fl:has-text('HR_inf')"); pg.wait_for_timeout(500)
            assert pg.evaluate("E.files.filter(f=>f.vis).map(f=>f.file.split('.')[0]).sort().join()") == "HR_full-t5,HR_inf-t15"
            pg.click("#flst .fl:has-text('HR_DDA') input[data-k]"); pg.wait_for_timeout(500)
            assert pg.evaluate("E.files.filter(f=>f.vis&&f.file.startsWith('HR_DDA')).length") == 2
        step("a click on a closed file opens it; the DDA check box opens both parts", click_opens)
        def compact():
            pg.set_viewport_size({"width": 1000, "height": 1200}); pg.wait_for_timeout(300); pg.evaluate("renderFileList()"); drawer(pg, pin=False)         # narrow window: the drawer only opens on demand
            assert pg.locator("#flst .fgh[data-gg]").count() == 4
            pg.click("#flst .fgh[data-gg='hr.dda']"); pg.wait_for_timeout(200)
            assert pg.evaluate("JSON.parse(localStorage.getItem('mzlab.flgrp'))['hr.dda']") == 1
            assert not pg.is_visible("#flst .fl:has-text('HR_DDA')")
            pg.evaluate("renderFileList()"); assert pg.get_attribute("#flst .fgh[data-gg='hr.dda'] .chv", "aria-expanded") == "false"
            pg.set_viewport_size({"width": 1500, "height": 2200}); pg.wait_for_timeout(300); pg.evaluate("renderFileList()"); drawer(pg)
            assert pg.locator("#flst .fgh[data-gg]").count() == 0 and pg.is_visible("#flst .fl:has-text('HR_DDA')")
        step("narrow list: groups fold with memory; wide window unchanged", compact)
        def own_group():
            pg.evaluate("renderFileList()")
            pg.evaluate("E.files.filter(f => f.file.startsWith('HR_DDA')).forEach(f => { f.vis = true; }); groupFiles()"); pg.wait_for_function("E.files.some(f => f.ugrp)")
            g = pg.evaluate(GROUPS); assert any(re.match(r"(Group|Gruppo) 1\|", x) for x in g) and not any(x.startswith("DDA") for x in g), g
            assert pg.evaluate("E.files.filter(f => f.ugrp).every(f => f.vis)")
            pg.evaluate("GROUPS.ungroup(E.files.find(f => f.ugrp).ugrp)"); pg.wait_for_function("!E.files.some(f => f.ugrp)")
            assert not any(re.match(r"(Group|Gruppo) 1", x) for x in pg.evaluate(GROUPS))
        step("the user groups the shown files and dissolves the group", own_group)
finally:
    r.close()
for s in steps: print(s)
print("ERRORS", [e for e in r.errs if e[0] != "console.warning"][:5])
sys.exit(1 if [s for s in steps if s[1] != "ok"] else 0)
