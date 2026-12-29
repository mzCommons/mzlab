"""File colours with many two-part files: a DDA file (Full Scan and MS2) has one colour, eight files have eight colours, the same in the list and in the chart; a colour stays
with its file when others are removed or added and after a reload; replicates of a time share a colour; from the ninth file on the colours are shades of the eight, the plot line is thicker and only the checkbox carries the colour in the list; no two of forty files share both. Synthetic DDA files, no laboratory data."""
# covers: mzlab/web/sfumature.js, mzlab/web/file-tones.js, mzlab/web/lista-file.js, mzlab/web/app-files-panel.css
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import shutil, tempfile
from pathlib import Path
import lib
from lib import *
from lib_hr import synth, ds
step = steps = Steps()
D, src = Path(tempfile.mkdtemp(prefix="file_colors_")), synth("file_colors") / ds.HR_NAMES["fusion"]
FILES = [str(shutil.copy(src, D / f"sample-{c}.mzML")) for c in "abcdefghij"]
SHOTS = os.environ.get("SHOTS_COLORS")
ROWS = """Object.fromEntries([...document.querySelectorAll('#flst .fl > input[data-k]')].map(b => { const f = E.files[+b.dataset.k], m = b.parentElement.querySelector('.file-line');
  return [fileBase(f.file)[7], { list: b.style.getPropertyValue('--fc'), parts: [...new Set(sibsOf(f).map(x => x.color))], w: fwidth(f), mark: !!m }]; }))"""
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
        lib.AUTO_TIMES = False       # the times the harness writes at each load start again from 10: two files would be replicates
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
            assert j["list"] not in pg.evaluate("[...PAL]") and j["w"] > 1, j
            assert not any(x["mark"] for x in now.values()), now
            pg.evaluate("E.files.forEach(f => { f.vis = f.kind === 'full'; }); renderFileList(); redrawAll()")
            wait_for_js(pg, "E.panels.some(q => q._a?.sr?.length === 9)")
            plotted = pg.evaluate("Object.fromEntries(E.panels.find(q => q._a?.sr?.length === 9)._a.sr.map(s => [fileBase(E.files[s.k].file)[7], [s.color, s.w]]))")
            assert plotted == {k: [x["list"], x["w"]] for k, x in now.items()}, plotted
            seen.clear(); seen.update(now)
            if SHOTS:
                pg.evaluate("(() => { E.files.forEach(f => { f.vis = f.kind === 'full' && !f.gone; }); renderFileList(); redrawAll(); })()"); frames(pg, 30); pg.screenshot(path=f"{SHOTS}/nine.png")
                pg.evaluate("UIP.theme = 'dark'; uipApply(); paintFiles(); renderFileList(); redrawAll()"); frames(pg, 30); pg.screenshot(path=f"{SHOTS}/nine-dark.png")
                pg.evaluate("UIP.theme = 'light'; uipApply(); paintFiles(); renderFileList(); redrawAll()")
        step("the ninth file: a colour of its own, a thicker trace without a second sidebar mark", ninth)
        def many():
            for theme in ("dark", "light"):
                pairs, colours = pg.evaluate("""t => { UIP.theme = t; uipApply(); paintFiles(); const n = [...Array(40).keys()];
                  return [new Set(n.map(i => palAt(i) + fwidth({ place: i }))).size, new Set(n.map(palAt)).size]; }""", theme)
                assert (pairs, colours) == (40, 24), (theme, pairs, colours)
        step("forty files: no two share both the colour and the width", many)
        def grouped():
            pg.evaluate("E.files.forEach(f => { if (!f.gone) f.ugrp = 'Series'; }); renderFileList()")
            assert pg.locator('#flst .fgh[data-ug="Series"]').count() == 1
            first = pg.locator("#flst .fl > input[data-k]").nth(1)
            for theme in ("dark", "light"):
                pg.evaluate("t => { UIP.theme=t; uipApply(); paintFiles(); renderFileList(); redrawAll(); }", theme)
                pg.click('#nav button[data-v="flow"]')
                pg.click('#nav button[data-v="data"]')
                frames(pg, 20)
                assert first.is_checked(), theme
                first.press("Space")
                assert not first.is_checked(), theme
                assert pg.locator("#flst .file-line").count() == 0
                checks = pg.locator("#flst .fl > input[data-k]").evaluate_all("""boxes => boxes.map(b => {
                  const s = getComputedStyle(b, '::before'), probe = document.createElement('span');
                  probe.style.color = b.style.getPropertyValue('--fc'); b.parentNode.append(probe);
                  const color = getComputedStyle(probe).color; probe.remove();
                  return [b.checked, s.borderTopColor === color, s.backgroundColor === color];
                })""")
                assert len(checks) == 9 and {x[0] for x in checks} == {True, False}, checks
                assert all(border and checked == fill for checked, border, fill in checks), checks
                first.press("Space")
                assert first.is_checked(), theme
            pg.evaluate("E.files.forEach(f => { delete f.ugrp; }); renderFileList()")
        step("grouped rows keep their checkbox colours and keyboard toggle after visiting Flow in both themes", grouped)
        def flow_sheet():
            pg.click('#nav button[data-v="flow"]'); wait_for_js(pg, "document.getElementById('fl-css')", timeout=60000)      # the sheet of the canvas stays in the page
            pg.click('#nav button[data-v="data"]'); assert rows(pg, 9) == seen, ("the stylesheet of Flow changed the line of the files", pg.evaluate(ROWS))
        step("plot widths and checkbox colours survive a visit to Flow", flow_sheet)
        def reload():
            pg.evaluate("async () => { uiSave(true); await nbSave(true); }"); pg.reload(); ready(pg)
            assert rows(pg, 9) == seen, pg.evaluate(ROWS)
        step("after a reload every file has the same colour and line", reload)
        def replicates():
            cat = pg.evaluate("PALS.file.cat"); times = {"a": 10, "b": 10, "d": 0, "e": 0, "f": 5, "g": 5}
            paint = """t => { for (const f of E.files) { const c = fileBase(f.file)[7]; f.type = c === 'h' ? 'blank' : 'sample'; f.time = t[c] ?? null; } paintFiles(); renderFileList(); redrawAll(); }"""
            pg.evaluate(paint, times); now = rows(pg, 9)
            assert [now[c]["list"] for c in "deabfg"] == [cat[0], cat[0], cat[2], cat[2], cat[1], cat[1]], now      # one colour per time, in the order of the times
            assert now["i"]["list"] == cat[3] and now["j"]["list"] == cat[4] and now["h"]["list"] not in cat, now       # no time: a colour of its own; a blank is grey
            assert all(x["w"] == 1 and len(x["parts"]) == 1 for x in now.values()), now
            pg.evaluate("UIP.palAuto = false; paintFiles(); renderFileList()"); by_file = rows(pg, 9)       # «By file» chosen in the settings
            assert len({by_file[c]["list"] for c in "abdefg"}) == 6, by_file
            pg.evaluate("UIP.palAuto = true"); pg.evaluate(paint, {c: i for i, c in enumerate("abdefg")}); alone = rows(pg, 9)
            assert {c: alone[c]["list"] for c in "abdefg"} == {c: by_file[c]["list"] for c in "abdefg"}, ("no replicate: a file keeps the colour of its place", alone)
        step("replicates of a time share one colour, unless the palette by file is chosen", replicates)
finally:
    try: r.close()
    except Exception: pass
    shutil.rmtree(D, ignore_errors=True)
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
sys.exit(1 if any(s != "ok" for _, s in steps) else 0)
