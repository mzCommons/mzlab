"""Hover box of a chromatogram: where each file has one trace it holds the time alone, and names the files only with more than two files ticked (never an intensity). With one file and one trace there is no box (the time and the intensity
are in the panel bar, never the file name); with several traces it shows the colour dash, the ion or channel label and the intensity (never the file name with one file ticked). The rules are hovTime and hovName in grafici.js."""
# covers: mzlab/web/grafici.js
import sys, os, re
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
sys.path.insert(0, str(ROOT / "tools")); import dati_sintetici as ds; import numpy as np
step = steps = Steps()
D = HERE / "shots" / "tooltip_un_file_tmp"; D.mkdir(parents=True, exist_ok=True)
ds.full_scan(D / "un_a.mzML", 5, np.random.default_rng(1)); ds.full_scan(D / "un_b.mzML", 15, np.random.default_rng(2)); ds.full_scan(D / "un_c.mzML", 10, np.random.default_rng(3))
r = Run(port=8919, wd="/tmp/wd_tooltip_un_file")
def hover(pg, kind):
    """Moves the mouse over the panel of a kind and returns the text and the number of colour dashes of its hover box."""
    xp = f"E.panels.find(p=>p.type==='{kind}')"
    wait_for_js(pg, f"!!({xp}&&{xp}._a&&{xp}._a.sr&&{xp}._a.sr.length)")
    pg.evaluate(f"{xp}.el.scrollIntoView({{block:'center'}}); setActive({xp})"); frames(pg, 3)      # the bar shows the reading of the selected panel
    x, y = pg.evaluate(f"(() => {{ const p = {xp}, a = p._a, q = p.cv.getBoundingClientRect(), s = a.sr[0], k = s.y.indexOf(Math.max(...s.y)); return [q.left + a.X(s.x[k]), q.top + M.t + (a.H - M.t - M.b) * 0.5]; }})()")
    pg.mouse.move(x - 20, y); pg.mouse.move(x, y); frames(pg, 3)
    return pg.evaluate(f"(() => {{ const t = {xp}.tip, rd = document.querySelector('#pbar .pbread'); return {{ bar: rd ? rd.textContent : '', hidden: t.hidden, text: t.innerText, dashes: t.querySelectorAll('i').length, rows: t.querySelectorAll('div').length }}; }})()")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        pg.set_input_files("#pick", [str(D / "un_a.mzML")]); pg.wait_for_selector("text=Load data"); pg.click("text=Load data"); ready(pg)
        lab = pg.evaluate("E.files.filter(f => !f.gone)[0].label")
        pg.evaluate("addPanel('xic',{traces:[{id:E.seq++,mz:364.4,w:0.5,label:'m/z 364'},{id:E.seq++,mz:500.2,w:0.5,label:'m/z 500'}]})")
        def one_file():
            h = hover(pg, "chrom"); assert h["hidden"], "one file, one trace: the pointer shows no box"
            assert "min" in h["bar"] and lab not in h["bar"], ("the time and the intensity are in the panel bar, without the file name", h["bar"])
            h = hover(pg, "xic"); assert not h["hidden"], "two traces of one file: the box stays, it tells them apart"
            assert lab not in h["text"], ("the file name is in the box of a single-file session", h["text"])
            assert "min" in h["text"] and h["dashes"] >= 1 and "min" in h["bar"], ("time or colour dash missing", h)
            xt = " ".join(hover(pg, "xic")["text"].split())
            assert "m/z 364" in xt or "m/z 500" in xt, ("the ion label of a trace must stay", xt)      # two traces of one file: the label tells them apart
        def leg_one():
            t = pg.evaluate("E.panels.filter(p=>p.leg).map(p=>p.leg.innerText).join(' ')"); assert lab not in t, ("file name in a legend with one file", t)
            ln = pg.evaluate("E.panels.filter(p=>p.type==='xic').map(p=>p.el.querySelector('.xlens')?.title||'').join(' ')"); assert lab not in ln, ln
        step("one file loaded: no file name in the XIC legend chips or lens", leg_one)
        step("one file loaded: no file name in the hover box of the TIC or the XIC, the ion label stays", one_file)
        def two_files():
            pg.set_input_files("#pick", [str(D / "un_b.mzML")]); wait_for_js(pg, "E.files.filter(f => !f.gone).length === 2", 60000); ready(pg)
            pg.evaluate("E.files.forEach(f => { if (!f.gone) f.vis = true; })"); pg.evaluate("E.panels.forEach(p => draw(p))"); frames(pg, 3)      # both ticked: the box compares them, so it names them
            h = hover(pg, "chrom"); assert re.fullmatch(r"\d+\.\d\d min", h["text"].strip()), ("two files ticked: the box holds the time alone", h)
            h = hover(pg, "xic"); assert lab in h["text"], ("two ions of two files: the rows tell them apart", h["text"])
        step("two files ticked: the box of the TIC holds the time alone, the rows of several ions stay", two_files)
        def leg_two():
            t = pg.evaluate("E.panels.filter(p=>p.type==='xic').map(p=>p.leg.innerText).join(' ')"); assert lab in t, ("file name missing in the legend with two files", t)
        step("two files loaded: the file name is in the XIC legend", leg_two)
        def unticked():
            # two files loaded, one unticked: the box follows the files the panel draws (no file name, one line, width never shrinks while the pointer moves)
            pg.evaluate("E.files.filter(f => !f.gone)[1].vis = false"); pg.evaluate("draw(E.panels.find(p=>p.type==='chrom'))"); frames(pg, 3)
            sel = pg.evaluate("E.files.filter(f => !f.gone && f.vis).length"); assert sel == 1, ("one file ticked", sel)
            h = hover(pg, "chrom"); assert not h["hidden"] and lab not in h["text"] and lab not in h["bar"] and h["rows"] == 0, ("one line, no file name, with one file drawn", h)
            pg.evaluate("E.files.filter(f => !f.gone)[1].vis = true"); pg.evaluate("draw(E.panels.find(p=>p.type==='chrom'))"); frames(pg, 3)
        step("two files loaded, one unticked: no file name in the hover of the chromatogram", unticked)
        def three_files():
            pg.set_input_files("#pick", [str(D / "un_c.mzML")]); wait_for_js(pg, "E.files.filter(f => !f.gone).length === 3", 60000); ready(pg)
            pg.evaluate("E.files.forEach(f => { if (!f.gone) f.vis = true; })"); pg.evaluate("E.panels.forEach(p => draw(p))"); frames(pg, 3)
            wait_for_js(pg, "E.panels.find(p=>p.type==='chrom')._a.sr.length === 3")
            h = hover(pg, "chrom"); lines = [t.strip() for t in h["text"].split("\n") if t.strip()]; labs = pg.evaluate("E.files.filter(f => !f.gone).map(f => f.label)")
            assert re.fullmatch(r"\d+\.\d\d min", lines[0]) and sorted(lines[1:]) == sorted(labs), ("three files ticked: the time and the names, no intensity", lines, labs)
        step("three files ticked: the box of the TIC names the files, without intensities", three_files)
        def back():
            pg.evaluate("E.files.filter(f => !f.gone).slice(1).forEach(f => { f.gone = true; })"); frames(pg, 2); pg.evaluate("draw(E.panels.find(p=>p.type==='chrom'))"); frames(pg, 3)
            h = hover(pg, "chrom"); assert h["hidden"] and lab not in h["bar"], ("the rule follows the loaded files: one left, no box, no file name", h["text"], h["bar"])
        step("back to one loaded file: the file name goes away again", back)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300])); r.close()
for nme, st in steps: print(("OK   " if st == "ok" else "FAIL ") + nme + ("" if st == "ok" else "  " + st))
r.report()
sys.exit(0 if all(s == "ok" for _, s in steps) else 1)
