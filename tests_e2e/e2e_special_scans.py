# e2e_special_scans: a triple-quad run of precursor-ion and neutral-loss scans (synthetic, tools/synthetic_data_msn.special_scans). Every row of the list
# answers with the scans of its own experiment, never those of the whole run; the fixed product of a precursor-ion scan is called a product, not a
# precursor; a click on a neutral-loss row draws its trace and its spectrum.
import os, sys, tempfile; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
sys.path.insert(0, str(ROOT / "tools")); import synthetic_data_msn as ds, numpy as np
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e).split("\n")[0][:400]))
tmp = Path(tempfile.mkdtemp(prefix="special_"))
F = tmp / "special-t0.mzML"; ds.special_scans(F, np.random.default_rng(5))
TITLES = "E.panels.map(p => p.el.querySelector('.ttl').textContent)"
SPEC = "E.panels.find(p => p.type === 'spec')"
r = Run(port=8700, wd="/tmp/wd_special")
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.set_viewport_size({"width": 1280, "height": 1000})
        pg.goto(f"http://127.0.0.1:{r.port}/"); wait_for_js(pg, "!!document.querySelector('#pick')", 30000)
        pg.set_input_files("#pick", [str(F)])
        wait_for_js(pg, "E.files.filter(f => !f._pre).length === 4 && UPBUSY === 0", 60000)
        wait_for_js(pg, f"(() => {{ const s = {SPEC}; return s && s._a && s._a.data && s._a.data.length; }})()", 60000); frames(pg, 6)
        def own_scans():
            assert pg.evaluate("E.files.map(f => f.part)") == ["PREC", "NL 44", "NL 98", "NL 120"]
            for k, (n, ion, at) in enumerate([(200, 400.2, 2.0), (100, 440.2, 4.0), (100, 460.2, 5.0), (100, 480.2, 6.0)]):
                got = pg.evaluate("""async k => { const g = u => J(`api/${u}&k=${k}&level=2`), c = await g("chrom?kind=tic"), s = await g("scanlist?"), n = await g("nearest_scan?rt=5");
                    const m = await g("spectrum?rt0=0&rt1=10&precursor="), t = await getMs2Tr(k, 2), i = c.y.indexOf(Math.max(...c.y));
                    const x = (await J(`api/xic?k=${k}&mz=460.2&tol=0.5&level=2`)).traces[0];
                    return { chrom: c.rt.length, list: s.n, first: s.sid[0], near: n.sid % 5, top: c.rt[i], scans: m.scans, base: m.mz[m.y.indexOf(Math.max(...m.y))], pairs: t.length, xic: Math.max(...x.y) }; }""", k)
                assert (got["chrom"], got["list"], got["scans"]) == (n, n, n), (k, got)
                assert got["pairs"] == 0, ("a fixed loss or product listed as a precursor", got)
                if k: assert (got["first"], got["near"]) == (k + 1, k + 1) and abs(got["top"] - at) < 0.1 and abs(got["base"] - ion) < 0.6, (k, got)
                assert (got["xic"] > 1000) == (k == 2), ("the ion of another experiment", k, got)
        step("every experiment answers with its own scans", own_scans)
        def product():
            assert pg.evaluate(TITLES) == ["TIC · precursors of 150", "Precursors of 150"], pg.evaluate(TITLES)
            leg = pg.evaluate(f"{SPEC}.el.innerText"); assert "product 149.5" in leg and "isolation" not in leg, leg
            box = pg.evaluate(f"(() => {{ const s = {SPEC}, b = s._a.lbls.find(l => Math.abs(l.m - 400.2) < 0.5); return s._a.tipOf(b); }})()")
            assert "precursor of 150.00 (loss 250.20)" in box["html"], box
            ax = pg.evaluate(f"[{SPEC}._a.x0, {SPEC}._a.x1]"); assert ax[0] > 300, ("the axis reaches down to the product", ax)
        step("the fixed product is not called a precursor", product)
        def click():
            for k, ion in ((2, 460.2), (1, 440.2)):
                pg.click(f'.fl[data-k="{k}"] .nm, .nm[data-k="{k}"]')
                wait_for_js(pg, f"(() => {{ const s = {SPEC}; return s.k === {k} && s._a && s._a.data && s._a.data[0].f.k === {k}; }})()", 20000); frames(pg, 6)
                ks = pg.evaluate("E.panels.find(p => p.type === 'chrom')._a.sr.map(s => s.k)"); assert ks == [1, 2, 3], ks
                assert pg.evaluate(TITLES) == ["TIC · MS²", "MS²"], pg.evaluate(TITLES)
            pg.click('.fl[data-k="0"] .nm, .nm[data-k="0"]')
            wait_for_js(pg, "E.panels[0].prec === 150 && E.panels[0]._a.sr.length === 1 && E.panels[0]._a.sr[0].k === 0", 20000)
        step("a click on a neutral-loss row draws the losses, one on the precursor-ion row its product", click)
        pg.close()
finally:
    r.close(); r.report()
print("\nSTEPS"); [print(" ", s) for s in steps]
sys.exit(1 if any(s[1] != "ok" for s in steps) else 0)
