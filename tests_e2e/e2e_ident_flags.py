"""Libraries tab, warning pills under the best candidate (LIB-RED-FLAGS): the engine's `flags` of libmatch/1 are drawn as short pills with their number in the tooltip: a close
second structure, a heavier co-eluting ion one water above the precursor, a co-eluting sodium adduct and the precursor in the blank. The survey scans are synthetic (the
page asks `api/nearest_scan` and `api/scan`, answered here), nothing is hidden or reordered, and a search without a blank file shows no blank pill. Synthetic data."""

import sys, os, json; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_hr import synth, load
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e_ident_flags.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + str(e).replace("\n", " | ")[:400]))
D = synth("identflags")
r = Run(port=8991, wd="/tmp/wd_identflags")
PEAKS = [(80.0, 30.0), (120.0, 100.0), (150.0, 60.0), (210.0, 40.0)]
PREC = 300.1
NEUTRAL = PREC - 1.007276
msp = "".join(f"Name: {n}\nPrecursorMZ: {PREC}\nIon_mode: Positive\nPrecursor_type: [M+H]+\nInChIKey: {k}\nNum Peaks: 4\n" + "\n".join(f"{m:.4f}\t{i:.1f}" for m, i in PEAKS) + "\n\n"
              for n, k in [("Parent", "AAAAAAAAAAAAAA-AAAAAAAAAA-N"), ("Isomer", "BBBBBBBBBBBBBB-BBBBBBBBBB-N")])
SAMPLE = {"mz": [PREC, NEUTRAL + 22.989218, PREC + 18.010565], "y": [1000.0, 400.0, 250.0]}
BLANK = {"mz": [PREC], "y": [100.0]}
STUB = """(() => { const real = window.fetch.bind(window), S = %s, B = %s; let sid = 0;
  window.fetch = (u, ...a) => { const s = String(u);
    if (s.includes('api/nearest_scan')) return Promise.resolve(new Response(JSON.stringify({sid: s.includes('k=99') ? 7 : 3, rt: 5.25})));
    if (s.includes('api/scan?')) return Promise.resolve(new Response(JSON.stringify(s.includes('k=99') ? B : S)));
    return real(u, ...a); }; })()"""
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.set_viewport_size({"width": 1500, "height": 1500})
        load(pg, [D / "HR_DDA-Exploris-t30.mzML"], 4000, 2)
        def idle(): pg.wait_for_function("document.querySelector('#idn-res').getAttribute('aria-busy') === 'false'", timeout=20000)
        def setup(blank):
            pg.evaluate("BARRA.setTab('idn')"); pg.wait_for_selector("#idn-go", timeout=15000)
            pg.evaluate("(async t => { await LIB.call('add', {file: new File([t], 'two.msp')}) })(%s)" % json.dumps(msp))
            pg.evaluate(STUB % (json.dumps(SAMPLE), json.dumps(BLANK)))
            pg.evaluate("E.files.forEach(f => { if (f.type === 'blank') f.type = 'sample' })")
            if blank: pg.evaluate("E.files.push({k: 99, type: 'blank', label: 'blank'})")
            pg.evaluate("LIB.queryOf = () => ({peaks: %s, prec: %s, pol: 1, prof: {hr: true, v: 10, unit: 'ppm'}, f: {k: 0, label: 'f'}, rt: 5.25})" % (json.dumps(PEAKS), PREC))
            pg.evaluate("IDP.render(document.querySelector('#hri-body'), {level: 2}, () => false)"); pg.wait_for_selector("#hri-body input[data-id]", timeout=15000)
            pg.click("#idn-go"); idle(); pg.wait_for_selector("#idn-flags", timeout=10000)
        def pills():
            kinds = pg.locator("#idn-flags .idn-flag").evaluate_all("b => b.map(x => x.dataset.flag)"); return kinds
        def with_blank():
            setup(True); k = pills()
            assert k[0] == "lead" and set(k) == {"lead", "in_source", "adduct", "blank"}, k
            tips = pg.locator("#idn-flags .idn-flag").evaluate_all("b => b.map(x => x.title)")
            assert any("one loss of H2O" in t and "25 %" in t for t in tips), tips
            assert any("[M+Na]+" in t and "40 %" in t for t in tips), tips
            assert any("10 % of its intensity" in t for t in tips), tips
            assert pg.locator("#idn-res tbody tr").count() >= 2, "both isomers are still listed"
        step("a close isomer, a water adduct, a sodium adduct and the blank each give a pill with its number", with_blank)
        def no_blank():
            pg.evaluate("E.files = E.files.filter(f => f.k !== 99)"); pg.click("#idn-go"); idle(); pg.wait_for_selector("#idn-flags", timeout=10000)
            k = pills(); assert "blank" not in k and "lead" in k, k
            assert "blank" not in pg.get_attribute("#idn-flags", "title"), pg.get_attribute("#idn-flags", "title")
        step("without a blank file there is no blank pill and the checks that ran say so", no_blank)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
sys.exit(0 if all(s == "ok" for _, s in steps) else 1)
