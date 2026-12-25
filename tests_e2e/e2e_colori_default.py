"""Chart colours: the default is «By file» (a different colour per file, continuous lines, never grey or black); «By time» without any time falls back to the same colours; an old saved «time» default migrates."""
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e_colori_default.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + str(e).split("\n")[0][:240]))
GREY = "['#4d4d4d','#cbd5e1','#8a8a8a','#9ca3af','#000000']"
r = Run(port=8994, wd="/tmp/wd_colori_default")
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.set_viewport_size({"width": 1400, "height": 900})
        pg.set_input_files("#pick", [mz("B_FullMass-t0"), mz("B_FullMass-t15")])
        pg.click("text=Load data"); ready(pg); wait_for_js(pg, "E.files.length === 2")
        def default():
            assert pg.evaluate("UIP.palAuto") is True and pg.evaluate("UIP.pal") == "file", "files with a time in the name: automatic = by file (the soft palette), never one blue hue"
            assert pg.evaluate("localStorage.getItem('mzlab.prefs')") is None or "pal" not in pg.evaluate("JSON.parse(localStorage.getItem('mzlab.prefs'))")
            pg.evaluate("E.files.forEach(f => { f.time = null; }); paintFiles()")
            assert pg.evaluate("UIP.pal") == "file", "no time at all: by file"
        step("automatic palette: by file, with or without times", default)
        def same_for_every_tint():       # the tint colours the interface only: the colours of the files are the same for all of them
            pg.evaluate("UIP.palAuto = true; paintFiles()")
            want = pg.evaluate("PALS.file.cat.slice(0, 2)")
            for tone in ("day", "paper", "sage", "lavender", "slate", "graphite", "sky"):
                got = pg.evaluate("t => { UIP.tone = t; uipApply(); paintFiles(); return [E.files.map(f => f.color), UIP.pal, UIP.palAuto]; }", tone)
                assert got[1] == "file" and got[2] is True and got[0] == want, (tone, got, want)
        step("the file colours are the same for every tint", same_for_every_tint)
        def per_file():
            pg.evaluate("E.files.forEach(f => { f.time = null; f.colorSet = false; }); E.files[0].type = 'standard'; paintFiles()")
            cols = pg.evaluate("E.files.map(f => f.color.toLowerCase())")
            assert len(set(cols)) == len(cols) and not set(cols) & set(eval(GREY)), cols
            assert pg.evaluate("E.files.every(f => fwidth(f) === 1)"), "a TIC must be a plain line"
        step("a Full Scan standard without a time: own colour, continuous line", per_file)
        def by_time_no_time():
            pg.evaluate("UIP.palAuto = false; setPal('time'); paintFiles()")
            cols = pg.evaluate("E.files.map(f => f.color.toLowerCase())")
            assert not set(cols) & set(eval(GREY)) and pg.evaluate("E.files.every(f => fwidth(f) === 1)"), cols
        step("«by time» without times falls back to a colour per file", by_time_no_time)
        def migrate():
            pg.evaluate("localStorage.setItem('mzlab.prefs', JSON.stringify({theme: 'auto', pal: 'time', merge: true}))"); pg.reload(); wait_for_js(pg, "typeof UIP !== 'undefined' && E.files !== undefined")
            assert pg.evaluate("UIP.pal") == "file", "old saved default must become «file»"
            pg.evaluate("localStorage.setItem('mzlab.prefs', JSON.stringify({v: 2, theme: 'auto', pal: 'time', merge: true}))"); pg.reload(); wait_for_js(pg, "typeof UIP !== 'undefined' && E.files !== undefined")
            assert pg.evaluate("UIP.pal") == "time" and pg.evaluate("UIP.palAuto") is False, "an explicit choice is kept"
            for gone in ("hc", "rainbow"):
                pg.evaluate("g => localStorage.setItem('mzlab.prefs', JSON.stringify({v: 2, theme: 'auto', pal: g}))", gone); pg.reload(); wait_for_js(pg, "typeof UIP !== 'undefined' && E.files !== undefined")
                assert pg.evaluate("UIP.pal") == "file" and pg.evaluate("UIP.palAuto") is True and pg.evaluate("Object.keys(PALS).sort().join()") == "bw,cb,file,time", gone
        step("saved «time» migrates to automatic unless chosen (v2); removed palettes fall back", migrate)
finally:
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
sys.exit(1 if any(s != "ok" for _, s in steps) else 0)
