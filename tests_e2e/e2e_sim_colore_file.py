"""MRM colours on the built site: with one sample open, the first ion takes the colour of the file and no other ion repeats it; with two samples
drawn every ion takes the colour of its sample and the line width tells the ions apart (owner, 23 Dec). Synthetic SIM files (tools/wiff_sim.py), no laboratory data.
Needs the site and the .wasm (python3 tools/prepara_sito.py). Run from the repo root: python3 tests_e2e/e2e_sim_colore_file.py"""
# covers: mzlab/web/sim-ui.js, tools/wiff_sim.py
import subprocess, sys, os, tempfile
from pathlib import Path
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
import numpy as np
sys.path.insert(0, str(ROOT / "tools")); import dati_sintetici as ds

steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e)[:900]))

D = Path(tempfile.mkdtemp(prefix="sim_colore_"))
subprocess.run([sys.executable, str(ROOT / "tools" / "wiff_sim.py"), str(D / "plain")], check=True, capture_output=True)
FILES = [D / "plain" / f"sim3{x}" for x in (".wiff", ".wiff.scan")]
MANY = [D / f"many_{i}.mzML" for i in range(3)]
t = np.linspace(0, 10, 400)
for i, f in enumerate(MANY):
    ds._write(f, [], [ds._chrom(j, f"SRM SIC Q1={200 + 20 * j} Q3={90 + j} sample=1 period=1 experiment=1 transition={j} ce=20 name=ion{j}", t, (i + 1) * 1e4 * np.exp(-((t - j - 1) / 0.1) ** 2),
                               '<cvParam cvRef="MS" accession="MS:1000130" name="positive scan" value=""/>') for j in range(8)])
r = Run(port=8885, wd="/tmp/wd_sim_colore_file")
COLS = "(() => { const fs = E.files.filter(f => f.sim > 0 && !f.gone); return { file: fs[0].color, cols: [0, 1, 2, 3].map(i => SIMUI.style(fs[0], i, 4, 0, fs.length).color), widths: [0, 1, 2, 3].map(i => SIMUI.style(fs[0], i, 4, 0, fs.length).w), n: fs.length }; })()"

def one_sample(pg):
    pg.evaluate("(() => { const fs = E.files.filter(f => f.sim > 0); fs.forEach((f, i) => { f.gone = i > 0; }); fs[0].color = '#7b229b'; })()")
    d = pg.evaluate(COLS)
    assert d["n"] == 1, d
    assert d["cols"][0] == d["file"], "the first ion takes the file colour: %s" % d
    assert d["file"] not in d["cols"][1:], "no other ion repeats the file colour: %s" % d
    assert len(set(d["cols"])) == 4, "four ions, four colours: %s" % d

def two_samples(pg):
    pg.evaluate("(() => { const fs = E.files.filter(f => f.sim > 0); fs[1].gone = false; })()")
    d = pg.evaluate(COLS)
    assert d["n"] == 2 and d["cols"] == [d["file"]] * 4, "with two samples every ion takes the colour of its sample: %s" % d
    assert len(set(d["widths"])) == 4, "four ions, four line widths: %s" % d

def one_of_many(pg):
    """Eight transitions, three samples: alone, a transition is drawn in the colour of each sample; with a second one the colour is the transition's again."""
    pg.set_input_files("#pick", [str(f) for f in MANY])
    wait_for_js(pg, "document.querySelectorAll('#flist input[data-k=use]').length >= 3", timeout=90000); pg.click("text=Load data"); ready(pg)
    open_kind(pg, "mrm"); P = "E.panels.find(q => q.type === 'mrm')"
    wait_for_js(pg, "E.files.length === 3 && E.pending.length === 0", timeout=60000)
    pg.evaluate("() => { fileViewDo(() => E.files.forEach(f => { f.vis = true; })); renderFileList(); redrawAll(); }")      # the first file alone is shown at the start
    wait_for_js(pg, f"!!{P} && !!{P}._a && {P}._trs?.length === 8 && {P}._a.sr.length % 3 === 0", timeout=60000)
    def drawn(n):
        pg.evaluate(f"n => {{ const p = {P}; p.tr = p._trs.slice(0, n).map(t => t.key); ctl(p); draw(p); }}", n)
        wait_for_js(pg, f"{P}._a.sr.length === {3 * n}", timeout=30000)
        return pg.evaluate(f"{P}._a.sr.map(s => s.color)")
    files = pg.evaluate("E.files.map(f => f.color)")
    assert len(set(files)) == 3 and sorted(drawn(1)) == sorted(files), (files, drawn(1))
    assert len(set(drawn(2))) == 2, drawn(2)

try:
    with sync_playwright() as p:
        pg = r.page(p, viewport={"width": 1400, "height": 900})
        pg.set_input_files("#pick", [str(f) for f in FILES])
        wait_for_js(pg, "document.querySelectorAll('#flist input[data-k=use]').length >= 1", timeout=90000); pg.click("text=Load data"); ready(pg)
        wait_for_js(pg, "E.files.length >= 1 && E.files.every(f => f.sim > 0)", timeout=120000)
        step("one sample: the first ion has the file colour, the others differ", lambda: one_sample(pg))
        step("two samples: colour = the sample, line width = the ion", lambda: two_samples(pg))
        step("one transition of many on several samples: colour = the sample", lambda: one_of_many(r.page(p, viewport={"width": 1400, "height": 900})))
        step("no page error", lambda: (lambda e: e and (_ for _ in ()).throw(AssertionError(e)))([x for x in r.errs if x[0] == "pageerror"]))
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
r.report()
