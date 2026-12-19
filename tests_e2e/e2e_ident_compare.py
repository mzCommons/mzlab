"""Libraries tab: two close candidates side by side (LIB-ISOMER-COMPARE). Two synthetic isomers share three fragments; each has one fragment of its own and
one strong fragment the spectrum lacks. Ticking both lists, from the engine, the peaks that tell them apart. Nothing is scored again. Synthetic data."""
import sys, os, json; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_hr import synth, load
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e).replace("\n", " | ")[:400]))
D = synth("identcompare")
r = Run(port=8991, wd="/tmp/wd_identcompare")
QUERY = [(70.1, 30.0), (110.3, 80.0), (130.4, 50.0), (150.5, 40.0), (180.5, 60.0)]
def rec(name, ik, peaks):
    return f"Name: {name}\nInChIKey: {ik}\nPrecursorMZ: 300.2\nIon_mode: Positive\nPrecursor_type: [M+H]+\nNum Peaks: {len(peaks)}\n" + "\n".join(f"{m:.4f}\t{i:.1f}" for m, i in peaks) + "\n\n"
msp = rec("IsoA", "AAAAAAAAAAAAAA-BBBBBBBBBB-N", [(70.1, 30.0), (110.3, 80.0), (130.4, 50.0), (150.5, 40.0), (200.6, 100.0)]) + rec("IsoB", "CCCCCCCCCCCCCC-BBBBBBBBBB-N", [(70.1, 30.0), (110.3, 80.0), (130.4, 50.0), (180.5, 60.0), (240.7, 100.0)])
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.set_viewport_size({"width": 1500, "height": 1500})
        load(pg, [D / "HR_DDA-Exploris-t30.mzML"], 4000, 2)
        def search():
            pg.evaluate("BARRA.setTab('idn')"); pg.wait_for_selector("#idn-go", timeout=15000)
            pg.evaluate("(async t => { await LIB.call('add', {file: new File([t], 'lib.msp')}) })(%s)" % json.dumps(msp))
            pg.evaluate("LIB.queryOf = () => ({peaks: %s, prec: 300.2, pol: 1, f: {k: 0, label: 'f'}, rt: 5.25})" % json.dumps(QUERY))
            pg.evaluate("IDP.render(document.querySelector('#hri-body'), {level: 2}, () => false)"); pg.wait_for_selector("#hri-body input[data-id]", timeout=15000)
            pg.click("#idn-go"); pg.wait_for_selector("#idn-res tbody tr", timeout=20000)
            assert pg.locator("#idn-res input[data-cmp]").count() == 2, "one box per compound"
        step("the search finds both isomers, each with a box", search)
        def before():
            assert pg.inner_text("#idn-cmp").strip() == "", "no table before two are ticked"
        step("nothing is shown before two are ticked", before)
        def tick():
            pg.locator("#idn-res input[data-cmp]").nth(0).check(); pg.wait_for_timeout(300)
            assert pg.inner_text("#idn-cmp").strip() == ""
            pg.locator("#idn-res input[data-cmp]").nth(1).check(); pg.wait_for_selector("#idn-cmp table", timeout=20000)
            t = pg.inner_text("#idn-cmp")
            assert "150.5" in t and "180.5" in t and "200.6" in t and "240.7" in t, t
        step("two ticks list the peaks that tell them apart", tick)
        def kept():
            assert pg.locator("#idn-res input[data-cmp]:checked").count() == 2, pg.locator("#idn-res input[data-cmp]:checked").count()
            assert pg.locator("#idn-res tbody tr[data-i]").count() == 2, "rows %d" % pg.locator("#idn-res tbody tr").count()
        step("the ticks and the candidates stay", kept)
        def rowclick():
            pg.click("#idn-cmp tbody tr >> nth=0"); pg.wait_for_timeout(300)
            assert pg.locator("#idn-res tbody tr[data-i].sel").count() == 1, "the chosen candidate stays one of the two"
            if os.environ.get("SHOT"): pg.locator("#idn-res").screenshot(path=os.environ["SHOT"])
        step("a click in the table does not pick a candidate", rowclick)
        def untick():
            pg.locator("#idn-res input[data-cmp]").nth(1).uncheck(); pg.wait_for_function("() => document.querySelector('#idn-cmp table') === null", timeout=20000)
        step("one tick less clears the table", untick)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
sys.exit(0 if all(s == "ok" for _, s in steps) else 1)
