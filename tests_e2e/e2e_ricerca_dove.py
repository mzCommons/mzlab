"""Search box, «In the open files»: a typed m/z gives one row per open file with the apex of its MS1 trace (the engine's api/rawms2?op=where, the numbers
`mzlab-cli raw where` prints); a click opens the XIC of that file alone with the cursor on the apex; a mass nobody has gives no group."""
# covers: mzlab/web/ricerca-dove.js, mzlab/web/ricerca.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
EX = ROOT / "mzlab" / "web" / "esempi"
step = steps = Steps()
r = Run(port=8903, wd="/tmp/wd_ricerca_dove")
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.set_viewport_size({"width": 1440, "height": 950})
        pg.set_input_files("#pick", [str(EX / "FullScan-0min.mzML"), str(EX / "FullScan-30min.mzML")])
        pg.click("#opbtn"); ready(pg)
        def opn():
            pg.evaluate("document.activeElement && document.activeElement.blur()"); pg.keyboard.press("Control+k"); pg.wait_for_selector("#paletta:not([hidden])")
        def typ(q, want=None):
            pg.fill("#pal-in", q)
            if want: wait_for_js(pg, f"document.querySelector('#pal-l').innerText.includes({want!r})")
        def rows():
            opn(); typ("m/z 305", "apex"); t = pg.inner_text("#pal-l")
            assert "in the open files" in t.lower(), t        # the group title is set in capitals by the style
            assert t.count("apex") == 2, t
            assert "FullScan-0min" in t and "FullScan-30min" in t, t
            assert "apex 14.56" in t and "apex 14.67" in t, t
        step("m/z 305: one row per open file with its apex", rows)
        def click():
            pg.locator("#pal-l li[role=option]", has_text="apex 14.56").first.click()
            wait_for_js(pg, "E.panels.some(p => p.type === 'xic' && p._a && p.cur != null)")  # the cursor is set by a poll after the first draw
            info = pg.evaluate("(() => { const p = E.panels.find(q => q.type === 'xic'); return {cur: p.cur, hid: Object.keys(p.hid || {}).length, n: E.files.length}; })()")
            assert info["cur"] is not None and abs(info["cur"] - 14.56) < 0.1, info
            assert info["hid"] > 0, info          # the other file is hidden: the XIC of that file alone
        step("a click opens the XIC of that file with the cursor on the apex", click)
        def nothing():
            opn(); typ("m/z 9999", "not found"); t = pg.inner_text("#pal-l")
            assert t.count("not found") == 2 and "apex" not in t, t      # both files are listed, none hidden
        step("a mass nobody has: every file listed as «not found»", nothing)
finally:
    r.close()
for s in steps: print("  ", s)
print("--- BROWSER ERRORS", len(r.errs))
for e in r.errs: print(e)
bad = [e for e in r.errs if "escape its sandboxing" not in str(e)]
sys.exit(1 if any(s[1] != "ok" for s in steps) or bad else 0)
