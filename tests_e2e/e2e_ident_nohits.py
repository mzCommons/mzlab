"""Libraries tab, no candidates: the next steps are offered as buttons (Analog search, doubled tolerance, other adducts), each with its parameter in the tooltip, none runs
by itself. A library that only holds [M+H]+ is found from a [M+Na]+ ion once the user reads it as that adduct; the note above the table says what was searched. A hit that only
matches the mass (one faint shared peak) is not listed: the tab and the «What is it?» window say «No valid match». Synthetic data."""
# covers: mzlab/web/ident-pannello.js, mzlab/web/libreria-revisione.js

import sys, os, json; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_hr import synth, load
step = steps = Steps()
D = synth("identnohits")
r = Run(port=8990, wd="/tmp/wd_identnohits")
PEAKS = [(80.0, 30.0), (120.0, 100.0), (150.0, 60.0), (210.0, 40.0)]
NA = 300.1 - 1.00728 + 22.98922      # the sodium ion of the compound the library holds as [M+H]+ at 300.1
msp = "Name: Parent\nPrecursorMZ: 300.1\nIon_mode: Positive\nPrecursor_type: [M+H]+\nNum Peaks: 4\n" + "\n".join(f"{m:.4f}\t{i:.1f}" for m, i in PEAKS) + "\n\n"
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.set_viewport_size({"width": 1500, "height": 1500})
        external = []
        pg.on("request", lambda q: external.append(q.url) if not q.url.startswith(("http://127.0.0.1", "http://localhost", "data:", "blob:")) else None)
        load(pg, [D / "HR_DDA-Exploris-t30.mzML"], 4000, 2)
        def idle(): pg.wait_for_function("document.querySelector('#idn-res').getAttribute('aria-busy') === 'false'", timeout=20000)
        def setup():
            pg.evaluate("BARRA.setTab('idn')"); pg.wait_for_selector("#idn-go", timeout=15000)
            pg.evaluate("(async t => { await LIB.call('add', {file: new File([t], 'parent.msp')}) })(%s)" % json.dumps(msp))
            pg.evaluate("LIB.queryOf = () => ({peaks: %s, prec: %s, pol: 1, f: {k: 0, label: 'f'}, rt: 5.25})" % (json.dumps(PEAKS), NA))
            pg.evaluate("IDP.render(document.querySelector('#hri-body'), {level: 2}, () => false)"); pg.wait_for_selector("#hri-body input[data-id]", timeout=15000)
            pg.click("#idn-go"); idle()
            assert "No valid match" in pg.inner_text("#idn-res"), pg.inner_text("#idn-res")
        step("a sodium ion finds nothing in a library of [M+H]+", setup)
        def offered():
            names = pg.locator("#idn-steps button").all_inner_texts(); assert names == ["Analog search", "Double the tolerance", "As [M+Na]+", "As [M+NH4]+", "As [M+K]+"], names
            tips = pg.locator("#idn-steps button").evaluate_all("b => b.map(x => x.title)")
            assert "modified cosine" in tips[0] and "instead of ±" in tips[1] and "[M+Na]+" in tips[2], tips
            assert pg.locator("#idn-step").count() == 0, "nothing ran by itself"
        step("the empty answer offers the next steps, each with its parameter in the tooltip", offered)
        def tol():
            pg.click("#idn-steps button[data-step=tol]"); idle()
            assert "twice the usual" in pg.inner_text("#idn-step") and "No valid match" in pg.inner_text("#idn-res")
            assert "Double the tolerance" not in pg.inner_text("#idn-steps")
        step("doubling the tolerance searches once, says so, and the step is not offered again", tol)
        def adduct():
            pg.click("#idn-steps button[data-adduct='[M+Na]+']"); pg.wait_for_selector("#idn-res tbody tr", timeout=20000)
            assert "reading the ion as [M+Na]+" in pg.inner_text("#idn-step") and pg.locator("#idn-res tbody tr th").first.inner_text().startswith("Parent")
        step("reading the ion as [M+Na]+ finds the compound and the note says what was searched", adduct)
        def weak():
            faint = f"Name: Faint\nPrecursorMZ: {NA:.4f}\nIon_mode: Positive\nPrecursor_type: [M+H]+\nNum Peaks: 4\n80.0 2\n95.5 100\n133.3 100\n177.7 100\n\n"
            pg.evaluate("(async t => { await LIB.call('add', {file: new File([t], 'faint.msp')}) })(%s)" % json.dumps(faint))
            pg.evaluate("IDP.render(document.querySelector('#hri-body'), {level: 2}, () => false)"); pg.wait_for_function("document.querySelectorAll('#idn-res tbody tr').length > 0 || document.querySelector('#idn-go')", timeout=15000)
            pg.click("#idn-go"); wait_for_js(pg, "document.querySelector('#idn-res').innerText.includes('No valid match')")
            assert "Faint" not in pg.inner_text("#idn-res")
        step("a hit with one faint shared peak is not listed: no valid match", weak)
        def window_weak():
            pg.evaluate("LIB.whatIs({}, LIB.queryOf())"); pg.wait_for_selector("#libwhat[open]", timeout=15000)
            wait_for_js(pg, "document.querySelector('#lw-tab-id').title.startsWith('1 more')"); pg.click("#lw-tab-id")
            wait_for_js(pg, "document.querySelector('#lw-list').innerText.includes('No valid match')")
            assert pg.locator("#lw-list tr.row").count() == 0
            pg.screenshot(path="/tmp/weak.png")
        step("the «What is it?» window says the same, with the count in the tooltip of the tab", window_weak)
        step("nothing left the site", lambda: external and (_ for _ in ()).throw(AssertionError(external[:3])))
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
sys.exit(0 if all(s == "ok" for _, s in steps) else 1)
