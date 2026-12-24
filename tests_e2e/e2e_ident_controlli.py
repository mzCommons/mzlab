"""Libraries tab: the precursor checks of the engine (api/rawchecks) next to the spectrum line and on the candidates. The purity chip is amber and worded «chimeric»
under 80 %, with the method in its tooltip; at high resolution each candidate with a formula and a known adduct gets an isotope badge, asked once for the whole list as
FORMULA@ADDUCT; at unit resolution nothing about isotopes is asked or shown. The route is answered by a stub here (its bytes are tested in the engine, the CLI and the
.wasm parity tests); the page only draws what it is given. Synthetic library; no request leaves the site."""
# covers: mzlab/web/ident-controlli, mzlab/web/ident-pannello
import sys, os, json; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_hr import synth, load
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e_ident_controlli.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + str(e).replace("\n", " | ")[:400]))
D = synth("identchk")
r = Run(port=8989, wd="/tmp/wd_identchk")
PEAKS = [(80.0, 30.0), (120.0, 100.0), (150.0, 60.0), (210.0, 40.0)]
LIB = "Name: Entry Pos\nFormula: C10H14N2O\nPrecursorMZ: 300.1\nIon_mode: Positive\nPrecursor_type: [M+H]+\nNum Peaks: 4\n" + "\n".join(f"{m:.4f}\t{i:.1f}" for m, i in PEAKS) + "\n\n"
STUB = """(() => { window.__asked = []; const real = window.fetch.bind(window); window.fetch = (u, ...a) => {
  if (!String(u).startsWith('api/rawchecks')) return real(u, ...a);
  window.__asked.push(String(u)); const has = String(u).includes('formula=');
  const row = {n_ms2: 3, n_read: 3, n_purity: 3, purity: 0.55, purity_min_scan: 0.5, n_chimeric: 3, ms1_rt: 5.2, isotope_status: has ? 'ok' : 'no_formula',
    isotope: has ? [{formula: 'C10H14N2O@[M+H]+', score: 0.93, n_missing: 1}] : []};
  return Promise.resolve(new Response(JSON.stringify({op: 'checks', rows: [row]}), {status: 200, headers: {'content-type': 'application/json'}})); }; })()"""
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.set_viewport_size({"width": 1500, "height": 1500})
        external = []
        pg.on("request", lambda q: external.append(q.url) if not q.url.startswith(("http://127.0.0.1", "http://localhost", "data:", "blob:")) else None)
        load(pg, [D / "HR_DDA-Exploris-t30.mzML"], 4000, 2)
        body = lambda: pg.inner_text("#hri-body")
        def show(hr):
            pg.evaluate(STUB)
            # one file object for every call, as in the page: the answers are kept per file object, and the tab draws by itself before the render below
            pg.evaluate("(() => { const f = window.__f ||= {k: 0, label: 'f'}; LIB.queryOf = () => ({peaks: %s, prec: 300.1, pol: 1, f, rt: 5.25}); })()" % json.dumps(PEAKS))
            pg.evaluate("LIB.profOf = () => ({hr: %s, v: %s, unit: '%s'})" % ("true" if hr else "false", "5" if hr else "0.5", "ppm" if hr else "Da"))
            pg.evaluate("BARRA.setTab('idn')"); pg.wait_for_selector("#idn-go", timeout=15000)
            pg.evaluate("(async t => { await LIB.call('add', {file: new File([t], 'pos.msp')}) })(%s)" % json.dumps(LIB))
            pg.evaluate("IDP.render(document.querySelector('#hri-body'), {level: 2}, () => false)"); pg.wait_for_selector("#hri-body input[data-id]", timeout=15000)
        def purity():
            show(True); pg.wait_for_selector("#idn-pur", timeout=10000)
            chip = pg.locator("#idn-pur"); assert chip.inner_text() == "Precursor share 55 % · possible co-isolation", chip.inner_text()
            assert "warn" in chip.get_attribute("class") and "Under 80 %" in chip.get_attribute("title") and "(3 scans)" in chip.get_attribute("title"), chip.get_attribute("title")
            asked = pg.evaluate("window.__asked"); assert len(asked) == 1 and "precursor=300.1" in asked[0] and "rt=5.150,5.350" in asked[0] and "ppm=5" in asked[0] and "formula" not in asked[0], asked
        step("the purity of the precursor is asked once and shown next to the spectrum line, amber and «chimeric» under 80 %", purity)
        def badge():
            pg.click("#idn-go"); pg.wait_for_selector("#idn-res tbody tr .chip.iso", timeout=20000)
            t = pg.locator("#idn-res tbody tr .chip.iso").first; assert t.inner_text() == "Iso 0.93", t.inner_text()
            assert "C10H14N2O [M+H]+" in t.get_attribute("title") and "1 expected" in t.get_attribute("title"), t.get_attribute("title")
            asked = pg.evaluate("window.__asked"); assert len(asked) == 2 and "formula=C10H14N2O%40%5BM%2BH%5D%2B" in asked[1], asked
        step("high resolution: the candidate has its isotope badge, the formulas asked once as FORMULA@ADDUCT", badge)
        def low():
            pg.reload(); pg.wait_for_selector("#hri-body", timeout=15000)
            show(False); pg.wait_for_selector("#idn-pur", timeout=10000); pg.click("#idn-go"); pg.wait_for_selector("#idn-res tbody tr", timeout=20000)
            assert pg.locator(".chip.iso").count() == 0
            asked = pg.evaluate("window.__asked"); assert len(asked) == 1 and "ppm=5" not in asked[0] and "formula" not in asked[0], asked
        step("unit resolution: the purity only, no isotope badge and no formula asked", low)
        step("nothing left the site", lambda: external and (_ for _ in ()).throw(AssertionError(external[:3])))
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
sys.exit(0 if all(s == "ok" for _, s in steps) else 1)
