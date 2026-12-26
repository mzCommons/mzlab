"""Libraries tab: the Exact | Analog switch. Exact finds the identical precursor (entropy is the sort key); Analog finds a library spectrum whose precursor is shifted
by oxygen, adds the Δm/z column with the name of the shift («+O», from the engine), ranks by the modified cosine, and the mirror joins the shifted peaks.
A library with only the +O analogue finds nothing in Exact. Synthetic library and file; no request leaves the site."""
import sys, os, json; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_hr import synth, load
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e_ident_analog.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + str(e).replace("\n", " | ")[:400]))
D = synth("identanalog")
r = Run(port=8989, wd="/tmp/wd_identanalog")
O = 15.9949
LIB_PEAKS = [(80.0, 30.0), (120.0, 100.0), (150.0, 60.0), (210.0, 40.0)]
Q_PEAKS = [(80.0, 30.0), (120.0, 100.0), (150.0 + O, 60.0), (210.0 + O, 40.0)]     # the upper fragments carry the oxygen
msp = "Name: Parent\nPrecursorMZ: 300.1\nIon_mode: Positive\nPrecursor_type: [M+H]+\nNum Peaks: 4\n" + "\n".join(f"{m:.4f}\t{i:.1f}" for m, i in LIB_PEAKS) + "\n\n"
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.set_viewport_size({"width": 1500, "height": 1500})
        external = []
        pg.on("request", lambda q: external.append(q.url) if not q.url.startswith(("http://127.0.0.1", "http://localhost", "data:", "blob:")) else None)
        load(pg, [D / "HR_DDA-Exploris-t30.mzML"], 4000, 2)
        body = lambda: pg.inner_text("#hri-body")
        def show(prec, peaks):
            pg.evaluate("LIB.queryOf = () => ({peaks: %s, prec: %s, pol: 1, f: E.files[E.cur], rt: 5.25})" % (json.dumps(peaks), prec))
            pg.evaluate("IDP.render(document.querySelector('#hri-body'), {level: 2}, () => false)"); pg.wait_for_selector("#hri-body input[data-id]", timeout=15000)
        def setup():
            pg.evaluate("BARRA.setTab('idn')"); pg.wait_for_selector("#idn-go", timeout=15000)
            pg.evaluate("(async t => { await LIB.call('add', {file: new File([t], 'parent.msp')}) })(%s)" % json.dumps(msp))
            show(300.1 + O, Q_PEAKS)
            assert pg.locator("button[data-mode]").count() == 2 and pg.get_attribute("button[data-mode=exact]", "aria-pressed") == "true", body()
        step("the tab has the switch Exact | Analog, Exact pressed", setup)
        def exact_nothing():
            pg.click("#idn-go"); pg.wait_for_function("document.querySelector('#idn-res').getAttribute('aria-busy') === 'false'", timeout=20000)
            assert "No candidates" in pg.inner_text("#idn-res") and pg.locator("#idn-res tbody tr").count() == 0, pg.inner_text("#idn-res")
        step("Exact: the +O analogue is not an identity hit, no candidate", exact_nothing)
        def analog():
            pg.click("button[data-mode=analog]"); pg.wait_for_selector("#idn-res tbody tr", timeout=20000)
            assert pg.get_attribute("button[data-mode=analog]", "aria-pressed") == "true" and pg.get_attribute("button[data-mode=exact]", "aria-pressed") == "false"
            heads = pg.locator("#idn-res thead th").all_inner_texts(); assert heads[1] == "Δm/z" and heads[3].startswith("Cosine") and "▾" in heads[3] and "▾" not in heads[2], heads
            nums = pg.locator("#idn-res tbody tr td.num").all_inner_texts(); assert nums[0].startswith("+15.99") and "(+O)" in nums[0], nums
            assert pg.locator("#idn-res tbody tr th").first.inner_text().startswith("Parent")
            assert "Modified cosine" in pg.get_attribute("#idn-res thead th:nth-child(4)", "title") and "within 5 mDa" in pg.get_attribute("#idn-res thead th:nth-child(2)", "title")
        step("Analog: Δm/z column names the shift (+O), the modified cosine is the sort key", analog)
        def mirror():
            lines = pg.evaluate("document.querySelector('#idn-mir').dataset.lines"); assert lines and lines != "[]", "the mirror is drawn"
        step("the mirror of the analogue is drawn", mirror)
        def level():
            assert pg.input_value("#idn-lvl") == "3b", "an analogue names a class, not a compound: " + pg.input_value("#idn-lvl")
        step("Assign proposes the class level (L3b) for the best analogue, as «What is it?»", level)
        def back():
            pg.click("button[data-mode=exact]"); pg.wait_for_function("document.querySelector('#idn-res').getAttribute('aria-busy') === 'false' && !document.querySelector('#idn-res tbody tr')", timeout=20000)
            heads = pg.locator("#idn-res thead th").all_inner_texts(); assert "Δm/z" not in heads, heads
            show(300.1, LIB_PEAKS); pg.click("#idn-go"); pg.wait_for_selector("#idn-res tbody tr", timeout=20000)
            heads = pg.locator("#idn-res thead th").all_inner_texts(); assert heads[1].startswith("Entropy") and "▾" in heads[1] and "Δm/z" not in heads, heads
        step("back to Exact: no Δm/z column, an identical precursor is found and ranked by entropy", back)
        step("nothing left the site", lambda: external and (_ for _ in ()).throw(AssertionError(external[:3])))
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
sys.exit(0 if all(s == "ok" for _, s in steps) else 1)
