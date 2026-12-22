"""Libraries tab, the precursor across the open files (LIB-TREND-SPARK): a small curve under the spectrum line from the engine's `api/rawxic` rows. Three synthetic high-
resolution files with an invented ion that grows, and a blank without it: the marks follow the file list, the blank has its own shape, the numbers are those of the route and
stand in a data table. One file shows nothing, a file that fails is «no data» (never zero), and a late answer of a spectrum left behind is dropped. Synthetic data."""
# covers: mzlab/web/ident-trend, mzlab/web/ident-pannello
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_hr import HERE, ds, load, np
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e_ident_trend.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + str(e).replace("\n", " | ")[:400]))
PREC, RT = 310.1234, 5.0
SHOTS = os.environ.get("MZLAB_TREND_SHOTS")
D = HERE / "shots" / "identtrend_tmp"; D.mkdir(parents=True, exist_ok=True)
rng = np.random.default_rng(6)
FILES = [("TR_blank.mzML", 0.0), ("TR_S-t0.mzML", 2e5), ("TR_S-t10.mzML", 8e5)]
for name, amp in FILES: ds.hr_series(D / name, rng, [(PREC, RT, 0.05, amp), (222.2, 3.0, 0.05, 4e5)], rt_end=8.0)
r = Run(port=8968, wd="/tmp/wd_identtrend")
# slows one question down (`__slow`) or refuses one file (`__fail`); everything else is the real engine
WRAP = """(() => { const real = window.fetch.bind(window); window.__asked = [];
  window.fetch = async (u, ...a) => { const s = String(u); if (!s.startsWith('api/rawxic')) return real(u, ...a);
    window.__asked.push(s);
    if (window.__fail != null && s.includes('k=' + window.__fail + '&')) return new Response(JSON.stringify({error: 'unreadable'}));
    if (window.__slow && s.includes(window.__slow)) await new Promise(r => window.__let = r);
    return real(u, ...a); }; })()"""
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.set_viewport_size({"width": 1440, "height": 900}); errs = []
        pg.on("pageerror", lambda e: errs.append(str(e)))
        load(pg, [D / n for n, _ in FILES], 3000, 3)
        pg.evaluate(WRAP); pg.evaluate("BARRA.setTab('idn')"); pg.wait_for_selector("#idn-go", timeout=15000)
        def show(prec=PREC, k="E.files.length - 1"):
            pg.evaluate("([prec, rt]) => { LIB.queryOf = () => ({peaks: [[80, 30], [120, 100]], prec, pol: 1, prof: {hr: true, v: 10, unit: 'ppm'}, f: E.files[%s], rt}); }" % k, [prec, RT])
            pg.evaluate("IDP.render(document.querySelector('#hri-body'), {level: 2}, () => false)")
        ready = lambda: pg.wait_for_selector("#idn-trend-svg", timeout=30000)
        marks = lambda: pg.locator("#idn-trend-svg [data-mark]").evaluate_all("m => m.map(x => [x.dataset.mark, x.getBBox().y + x.getBBox().height / 2])")
        def rows():
            """The rows of the data table, opened from the keyboard and closed again."""
            pg.locator("#idn-trend button.tdbtn").focus(); pg.keyboard.press("Enter"); pg.wait_for_selector("#tdati tbody tr", timeout=5000)
            got = pg.locator("#tdati tbody tr").evaluate_all("r => r.map(x => [...x.children].map(c => c.textContent))"); pg.keyboard.press("Escape"); pg.wait_for_selector("#tdati", state="detached", timeout=5000)
            return got
        def curve():
            show(); ready(); names = pg.evaluate("E.files.map(f => f.label || f.name)"); m = marks()
            assert len(m) == 3, m
            blank = [i for i, n in enumerate(names) if "blank" in n.lower()][0]
            assert [x[0] for x in m] == ["blank" if i == blank else "sample" for i in range(3)], (names, m)
            assert m[blank][1] == max(y for _, y in m), "the blank lies on the zero line"
            assert pg.inner_text("#idn-trend-sum") == "Peak in 2 of 2 samples · blanks 0 of 1", pg.inner_text("#idn-trend-sum")
            tip = pg.get_attribute("#idn-trend-sum", "title"); assert "310.1234" in tip and "RT 4.75 to 5.25 min" in tip and "0.0031 Da" in tip, tip
            if SHOTS: os.makedirs(SHOTS, exist_ok=True); pg.screenshot(path=f"{SHOTS}/trend-1440.png")
        step("one mark per file in the order of the list, the blank as a square on the zero line, the window in the tooltip", curve)
        def table():
            want = pg.evaluate("Promise.all(E.files.map(f => fetch(window.__asked.find(u => u.includes('k=' + f.k + '&'))).then(r => r.json()).then(j => [j.rows[0].verdict, j.rows[0].area])))")
            got_rows = rows(); assert [x[3] for x in got_rows] == [w[0] for w in want], (got_rows, want)
            for row, (_, area) in zip(got_rows, want):
                got = float(row[2].replace(",", "")); assert abs(got - (area or 0)) <= max(1e-3 * (area or 0), 1e-3), (row, area)
        step("the data table opens from the keyboard and holds the verdict and the area of the engine", table)
        def failed():
            pg.evaluate("window.__fail = E.files[1].k"); show(PREC + 0.0001); ready()
            m = marks(); assert m[1][0] == "none", m
            row = rows()[1]; assert row[2] == "" and row[3] == "no data", row
            pg.evaluate("window.__fail = null"); show(PREC + 0.0001); ready(); assert marks()[1][0] != "none", "a failed file is asked again"
        step("a file without an answer is a cross with no number, and it is asked again the next time", failed)
        def late():
            pg.evaluate("window.__slow = 'mz=310.2234'"); show(PREC + 0.1); wait_for_js(pg, "!!window.__let", 15000)
            pg.evaluate("window.__slow = null"); show(222.2); ready(); before = pg.get_attribute("#idn-trend-sum", "title"); assert "222.2000" in before, before
            pg.evaluate("window.__let()"); frames(pg, 20); assert pg.get_attribute("#idn-trend-sum", "title") == before, "the late answer replaced the new curve"
        step("the late answer of a spectrum left behind is dropped", late)
        def narrow():
            pg.set_viewport_size({"width": 834, "height": 1112}); frames(pg, 3)
            if not pg.is_visible("#hri-body"): pg.evaluate("BARRA.setTab('idn')"); pg.wait_for_selector("#idn-go", timeout=15000); frames(pg, 30)      # the narrow window folded the panel
            show(); ready()
            assert pg.evaluate("(() => { const b = document.querySelector('#idn-trend'); return b.scrollWidth <= b.clientWidth + 1 })()"), "the row overflows"
            if SHOTS: pg.screenshot(path=f"{SHOTS}/trend-834.png")
        step("tablet portrait: the row wraps without overflow", narrow)
        def alone():
            pg.evaluate("window.__all = E.files; E.files = E.files.slice(0, 1); window.__asked.length = 0"); show(k="0"); frames(pg, 40)
            assert pg.evaluate("document.querySelector('#idn-trend').hidden") and not pg.evaluate("window.__asked.length"), "one file: no curve and no question"
            pg.evaluate("E.files = window.__all")
        step("with one file there is no curve and nothing is read", alone)
        step("no page errors", lambda: (_ for _ in ()).throw(AssertionError(errs)) if errs else None)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
sys.exit(0 if all(s == "ok" for _, s in steps) else 1)
