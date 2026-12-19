"""Libraries tab: the mirror says how specific the matched fragments are. One library spectrum plus fillers that share only one fragment with it:
the shared fragment is common (thin), the others are rare, so the mirror carries «N specific peaks» and its tooltip says how it is read. Synthetic data."""
import sys, os, json; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_hr import synth, load
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e).replace("\n", " | ")[:400]))
D = synth("identspecific")
r = Run(port=8990, wd="/tmp/wd_identspecific")
PEAKS = [(80.0, 30.0), (120.0, 100.0), (150.0, 60.0), (210.0, 40.0)]
def rec(name, prec, peaks):
    return f"Name: {name}\nPrecursorMZ: {prec}\nIon_mode: Positive\nPrecursor_type: [M+H]+\nNum Peaks: {len(peaks)}\n" + "\n".join(f"{m:.4f}\t{i:.1f}" for m, i in peaks) + "\n\n"
msp = rec("Parent", 300.1, PEAKS) + "".join(rec(f"Filler{i}", 500.0 + i, [(80.0, 50.0), (400.0 + i, 80.0), (400.4 + i, 40.0)]) for i in range(120))
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.set_viewport_size({"width": 1500, "height": 1500})
        load(pg, [D / "HR_DDA-Exploris-t30.mzML"], 4000, 2)
        def search():
            pg.evaluate("BARRA.setTab('idn')"); pg.wait_for_selector("#idn-go", timeout=15000)
            pg.evaluate("(async t => { await LIB.call('add', {file: new File([t], 'lib.msp')}) })(%s)" % json.dumps(msp))
            pg.evaluate("LIB.queryOf = () => ({peaks: %s, prec: 300.1, pol: 1, f: {k: 0, label: 'f'}, rt: 5.25})" % json.dumps(PEAKS))
            pg.evaluate("IDP.render(document.querySelector('#hri-body'), {level: 2}, () => false)"); pg.wait_for_selector("#hri-body input[data-id]", timeout=15000)
            pg.click("#idn-go"); pg.wait_for_selector("#idn-res tbody tr", timeout=20000)
            pg.wait_for_selector("#idn-mir", timeout=10000)
        step("the exact search finds the parent", search)
        def tip():
            t = pg.get_attribute("#idn-mir", "title") or ""
            assert "Specific peaks" in t and "does not change the score" in t, t
        step("the mirror explains the specific-peak count and the line thickness", tip)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
sys.exit(0 if all(s == "ok" for _, s in steps) else 1)
