"""File colours with many two-part files: a DDA file (Full Scan and MS2) has one colour, eight files have eight colours, the same in the list and in the chart; a colour stays
with its file when others are removed or added and after a reload; from the ninth file on the line is thicker and the list shows that line. Synthetic DDA files, no laboratory data."""
# covers: mzlab/web/sfumature.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import shutil, tempfile
from pathlib import Path
from lib import *
from lib_hr import synth, ds
step = steps = Steps()
D, src = Path(tempfile.mkdtemp(prefix="file_colors_")), synth("file_colors") / ds.HR_NAMES["fusion"]
FILES = [str(shutil.copy(src, D / f"sample-{c}.mzML")) for c in "abcdefghij"]
SHOTS = os.environ.get("SHOTS_COLORS")
ROWS = """Object.fromEntries([...document.querySelectorAll('#flst .fl > input[data-k]')].map(b => { const f = E.files[+b.dataset.k], m = b.parentElement.querySelector('.file-line');
  return [fileBase(f.file)[7], { list: b.style.getPropertyValue('--fc'), parts: [...new Set(sibsOf(f).map(x => x.color))], w: fwidth(f), mark: m ? m.getBoundingClientRect().height : 0 }]; }))"""
def rows(pg, n):
    wait_for_js(pg, f"document.querySelectorAll('#flst .fl > input[data-k]').length === {n} && E.files.every(f => !f._pre)", timeout=90000)
    return pg.evaluate(ROWS)
r = Run(port=8897, wd="/tmp/wd_file_colors")
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.set_viewport_size({"width": 1440, "height": 900})
        pg.set_input_files("#pick", FILES[:8]); pg.click("text=Load data"); ready(pg); seen = {}
        def eight():
            seen.update(rows(pg, 8)); cols = [x["list"] for x in seen.values()]
            assert pg.evaluate("E.files.length") == 16, "each file has a Full Scan and an MS2 part"
            assert sorted(cols) == sorted(pg.evaluate("PALS.file.cat")), cols
            assert all(x["parts"] == [x["list"]] and x["w"] == 1 and not x["mark"] for x in seen.values()), seen
        step("eight DDA files: eight colours, one for both parts, plain lines, no mark", eight)
        def chart():
            pg.evaluate("(() => { E.files.forEach(f => { f.vis = f.kind === 'full'; }); renderFileList(); redrawAll(); })()")
            wait_for_js(pg, "E.panels.some(q => q._a && q._a.sr && q._a.sr.length === 8)")
            got = pg.evaluate("Object.fromEntries(E.panels.find(q => q._a?.sr?.length === 8)._a.sr.map(s => [fileBase(E.files[s.k].file)[7], s.color]))")
            assert got == {k: x["list"] for k, x in seen.items()}, got
            if SHOTS: pg.screenshot(path=f"{SHOTS}/eight.png")
        step("the traces have the colours of the list", chart)
        def remove_add():
            pg.locator("#flst .fl", has_text="sample-c").first.hover(); pg.locator("#flst .fl", has_text="sample-c").first.locator("[data-rm]").click()
            left = rows(pg, 7); assert left == {k: v for k, v in seen.items() if k != "c"}, left
            pg.set_input_files("#pick", FILES[8:9])
            now = rows(pg, 8); assert {k: v for k, v in now.items() if k != "i"} == left, now
            assert now["i"]["list"] == seen["c"]["list"] and now["i"]["w"] == 1, ("the new file takes the free colour", now["i"])
        step("a file removed or added changes no other colour; the new one takes the free colour", remove_add)
        def ninth():
            before = pg.evaluate(ROWS); pg.set_input_files("#pick", FILES[9:]); now = rows(pg, 9); j = now["j"]
            assert all(now[k]["list"] == before[k]["list"] and now[k]["w"] == 1 for k in before), now
            assert j["list"] == pg.evaluate("PAL[0]") and j["w"] > 1, j
            assert all(x["mark"] > 0 for x in now.values()) and j["mark"] > max(now[k]["mark"] for k in before), now
            seen.clear(); seen.update(now)
            if SHOTS:
                pg.evaluate("(() => { E.files.forEach(f => { f.vis = f.kind === 'full' && !f.gone; }); renderFileList(); redrawAll(); })()"); frames(pg, 30); pg.screenshot(path=f"{SHOTS}/nine.png")
                pg.evaluate("UIP.theme = 'dark'; uipApply(); paintFiles(); renderFileList(); redrawAll()"); frames(pg, 30); pg.screenshot(path=f"{SHOTS}/nine-dark.png")
                pg.evaluate("UIP.theme = 'light'; uipApply(); paintFiles(); renderFileList(); redrawAll()")
        step("the ninth file: the first colour again, a thicker line, shown in the list too", ninth)
        def flow_sheet():
            pg.click('#nav button[data-v="flow"]'); wait_for_js(pg, "document.getElementById('fl-css')", timeout=60000)      # the sheet of the canvas stays in the page
            pg.click('#nav button[data-v="data"]'); assert rows(pg, 9) == seen, ("the stylesheet of Flow changed the line of the files", pg.evaluate(ROWS))
        step("the line keeps its size after Flow has been open", flow_sheet)
        def reload():
            pg.evaluate("async () => { uiSave(true); await nbSave(true); }"); pg.reload(); ready(pg)
            assert rows(pg, 9) == seen, pg.evaluate(ROWS)
        step("after a reload every file has the same colour and line", reload)
finally:
    try: r.close()
    except Exception: pass
    shutil.rmtree(D, ignore_errors=True)
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
sys.exit(1 if any(s != "ok" for _, s in steps) else 0)
