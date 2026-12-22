# e2e_mrm_windows: a scheduled MRM method measures one pair of masses in two time windows: two transitions in the list and on the chart, each with its name, its times, its integration and its own trace of the reference
import os, sys; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__))); sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "tools"))
from lib import *
import numpy as np
import dati_sintetici as ds
from pathlib import Path
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e).split("\n")[0][:300]))
WD = Path("/tmp/wd_mrm_windows_in"); WD.mkdir(exist_ok=True)
CH = [("Q3=100.1 polarity=positive name=First isomer", 1), ("Q3=77.1 polarity=positive name=First isomer", 1), ("Q3=100.1 polarity=positive name=Second isomer", 6)]
def write(name, h):
    out = []
    for i, (rest, a) in enumerate(CH):
        t = np.linspace(a, a + 2, 120)
        out.append(ds._chrom(i, f"SRM SIC Q1=300.1 {rest}", t, 10 * (i + 1) + h * (i + 1) * ds._g(t, a + 1, 0.06), yunit="number of detector counts"))
    ds._write(WD / name, [], out)
    return str(WD / name)
A, B = "300.1>100.1", "300.1>100.1 #2"
r = Run(port=8893, wd="/tmp/wd_mrm_windows")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        pg.set_input_files("#pick", [write("blank.mzML", 0), write("run_1.mzML", 5000)])
        pg.wait_for_timeout(1000); pg.click("text=Load data"); ready(pg)
        pg.evaluate("setVisOf(E.files, true)"); ready(pg); frames(pg, 3)
        P = "E.panels.find(q => q.type === 'mrm')"
        def opened():
            assert pg.evaluate(f"{P}.tr") == [A, "300.1>77.1"], "the pair a file opens with is not two ions"
            pg.evaluate(f"{P}.tr = ''; draw({P})"); ready(pg); frames(pg, 2)
        step("the file opens on two ions of one window", opened)
        def chart():
            s = pg.evaluate(f"seriesOf({P}).then(l => l.filter(x => x.k === 1).map(x => [x.ion, x.tname, x.x[0], x.color + x.w]))")
            assert [x[:3] for x in s] == [[A, "First isomer", 1], ["300.1>77.1", "First isomer", 1], [B, "Second isomer", 6]], s
            assert len({x[3] for x in s}) == 3, s                                                     # one look per transition
        step("the chart has three transitions with their own names and times", chart)
        def picker():
            pg.evaluate(f"{P}.el.querySelector('.canb').click()"); frames(pg, 2)
            rows = pg.evaluate(f"[...{P}.el.querySelectorAll('.can-row')].map(x => [x.querySelector('.can-et').textContent, x.querySelector('.can-rt')?.textContent])")
            assert [x[0] for x in rows] == [f"{A} First isomer", "300.1>77.1 First isomer", f"{B} Second isomer"], rows
            assert rows[0][1] != rows[2][1] and "6" in rows[2][1], rows
            pg.locator(".pnl.mrm .can-row").nth(2).locator(".can-et").click(); ready(pg); frames(pg, 2)
            tr = pg.evaluate(f"{P}.tr"); assert tr == [B], tr                           # a click on a name plots it alone
            pg.evaluate(f"{P}.tr = ''; draw({P})"); ready(pg); frames(pg, 2)
        step("the list ticks the two windows apart", picker)
        def subtracted():
            d = pg.evaluate(f"seriesOf({P}).then(async l => {{ const out = []; for (const s of l.filter(x => x.k === 1)) {{ const t = await diffTrace({P}, s, {{ k: 0, factor: 1, norm: 'none', rttol: 0 }}); out.push([t.name, t.rt[0], Math.min(...t.y), Math.max(...t.y)]); }} return out; }})")
            assert [x[:2] for x in d] == [["First isomer", 1], ["First isomer", 1], ["Second isomer", 6]], d
            assert all(abs(x[2]) < 1 for x in d) and d[2][3] > 14000, d                               # the background of each window is its own
        step("a reference is subtracted window by window", subtracted)
        def integrate():
            pg.evaluate(f"seriesOf({P}).then(l => {{ const p = {P}; for (const s of l.filter(x => x.k === 1 && x.ion.startsWith('{A}'))) p.ints.push(intRec(p, s, s.x[0] + 0.7, s.x[0] + 1.3)); draw(p); }})"); frames(pg, 3)
            v = pg.evaluate(f"{P}.ints.filter(i => i.k === 1).map(i => [i.ion, i.key])")
            assert [x[0] for x in v] == [A, B] and v[0][1] != v[1][1], v
            rows = pg.evaluate(f"fetch('api/mrm?k=1').then(x => x.json()).then(j => j.files[0].transitions.map(t => t.polarity))")
            assert rows == ["positive"] * 3, rows
        step("each window keeps its own integration", integrate)
finally:
    r.close(); r.report()
print("\nSTEPS"); [print(" ", s) for s in steps]
