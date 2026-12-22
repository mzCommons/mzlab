"""Libraries tab, known contaminant (CONT-MS2-TAG, #5927): a library hit whose InChIKey skeleton is in the contaminant set carries the badge «Common contaminant · class» and,
in identity mode, one of two levels read from its scores: «Spectrum matches» or «Spectrum differs» (scores, no verdict). The hit stays in the list at its place; a skeleton
outside the set has no badge. The set is the page's `static/contaminanti/chiavi.json` (built in CI), served here by a route with invented keys. Synthetic data."""

import sys, os, json; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_hr import synth, load
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e_ident_contaminant.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + str(e).replace("\n", " | ")[:400]))
D = synth("identcont")
r = Run(port=8991, wd="/tmp/wd_identcont")
PEAKS = [(80.0, 30.0), (120.0, 100.0), (150.0, 60.0), (210.0, 40.0), (250.0, 20.0)]
OTHER = [(81.0, 100.0), (133.0, 50.0), (177.0, 30.0), (230.0, 90.0), (261.0, 10.0)]   # a spectrum that shares nothing with the query
def rec(name, key, peaks, prec=300.1): return f"Name: {name}\nInChIKey: {key}\nPrecursorMZ: {prec}\nIon_mode: Positive\nPrecursor_type: [M+H]+\nNum Peaks: {len(peaks)}\n" + "\n".join(f"{m:.4f}\t{i:.1f}" for m, i in peaks) + "\n\n"
# three compounds at the same precursor: one in the set whose spectrum agrees, one in the set whose spectrum differs, one outside the set
msp = rec("Plastic agrees", "AAAAAAAAAAAAAA-UHFFFAOYSA-N", PEAKS) + rec("Plastic differs", "BBBBBBBBBBBBBB-UHFFFAOYSA-N", [(80.0, 30.0), (130.0, 100.0), (170.0, 60.0)] + OTHER[2:]) + rec("Plain compound", "CCCCCCCCCCCCCC-UHFFFAOYSA-N", PEAKS)
KEYS = {"format": "contaminants/1", "entries": [["AAAAAAAAAAAAAA", ["plasticizer_phthalate"]], ["BBBBBBBBBBBBBB", ["surfactant_ionic", "salt_cluster"]]]}
try:
    with sync_playwright() as p:
        # no service worker: Firefox and WebKit do not route its requests, so the page would read the real set
        pg = r.page(p, service_workers="block"); pg.set_viewport_size({"width": 1500, "height": 1500})
        external = []
        pg.on("request", lambda q: external.append(q.url) if not q.url.startswith(("http://127.0.0.1", "http://localhost", "data:", "blob:")) else None)
        pg.context.route("**/static/contaminanti/chiavi.json", lambda route: route.fulfill(status=200, content_type="application/json", body=json.dumps(KEYS)))
        load(pg, [D / "HR_DDA-Exploris-t30.mzML"], 4000, 2)
        def idle(): pg.wait_for_function("document.querySelector('#idn-res').getAttribute('aria-busy') === 'false'", timeout=20000)
        def rows(): return pg.locator("#idn-res tbody tr").evaluate_all("r => r.map(x => x.querySelector('th').innerText.replace(/\\s+/g, ' ').trim())")
        def setup():
            pg.evaluate("BARRA.setTab('idn')"); pg.wait_for_selector("#idn-go", timeout=15000)
            pg.evaluate("(async t => { await LIB.call('add', {file: new File([t], 'plastics.msp')}) })(%s)" % json.dumps(msp))
            pg.evaluate("LIB.queryOf = () => ({peaks: %s, prec: 300.1, pol: 1, f: {k: 0, label: 'f'}, rt: 5.25})" % json.dumps(PEAKS))
            pg.evaluate("IDP.render(document.querySelector('#hri-body'), {level: 2}, () => false)"); pg.wait_for_selector("#hri-body input[data-id]", timeout=15000)
            pg.click("#idn-go"); idle(); pg.wait_for_selector("#idn-res tbody tr", timeout=15000)
        step("a search over three compounds", setup)
        def listed():
            t = " | ".join(rows()); assert len(rows()) == 3 and all(n in t for n in ("Plastic agrees", "Plastic differs", "Plain compound")), t
            assert rows()[2].startswith("Plastic differs"), "the weak spectrum stays last: the flag does not move a hit"
        step("the flagged compounds are not hidden or moved", listed)
        def badge():
            t = {x.split(" ")[0] + " " + x.split(" ")[1]: x for x in rows()}
            a, d, c = t["Plastic agrees"], t["Plastic differs"], t["Plain compound"]
            assert "Common contaminant · plasticizer phthalate" in a and "Spectrum matches · entropy 1.00 · cosine 1.00" in a, a
            assert "Common contaminant · surfactant ionic, salt cluster" in d and "Spectrum differs · entropy" in d and "cosine" in d, d
            assert "contaminant" not in c, c
        step("the badge names the class and the level; a skeleton outside the set has none", badge)
        # «Identify all the MS2»: the Background column. The library is made of the file itself (the most frequent precursor), so the best hit agrees with its spectrum
        def table():
            info = pg.evaluate("""(async()=>{const k=E.files.find(f=>f.kind==='ms2').k, d=await J('api/dda?k='+k), cnt={};d.tgt.forEach(t=>{if(t)cnt[t]=(cnt[t]||0)+1});
              const t=+Object.keys(cnt).sort((a,b)=>cnt[b]-cnt[a])[0], i=d.tgt.indexOf(t), s=await J('api/scan?k='+k+'&sid='+d.sid[i]);
              return {t, mz:s.mz, y:s.y}})()""")
            pk = [(m, y) for m, y in zip(info["mz"], info["y"]) if m < info["t"] - 1.5 and y > 0]
            text = rec("Spectrum agrees", "AAAAAAAAAAAAAA-UHFFFAOYSA-N", pk, info["t"])
            pg.evaluate("(async t=>{await LIB.call('add',{file:new File([t],'table.msp')})})(%s)" % json.dumps(text))
            pg.evaluate("LIB.identifyAll(E.files.find(f=>f.kind==='ms2').k)"); pg.wait_for_selector("#li-list tr.row", timeout=60000)
            head = pg.inner_text("#li-list thead"); assert "Background" in head and "Known contaminant" not in head, head
            row = pg.locator("#li-list tr.row", has_text="Spectrum agrees").first.inner_text().replace("\n", " ")
            assert "Common contaminant · Spectrum matches" in row, row
            assert "plasticizer phthalate" in pg.locator("#li-list tr.row td.bg", has_text="Spectrum matches").first.get_attribute("title"), "the classes are in the tooltip"
            assert pg.evaluate("(() => { const L = document.querySelector('#li-list'); return L.scrollWidth - L.clientWidth; })()") <= 1, "no horizontal overflow"
            pg.evaluate("document.querySelector('#libwhat').close()")
        step("Identify all: the Background column carries the badge and the level of a hit in the set, and nothing is hidden", table)
        # more than 16 libraries, the most one set holds (LIB-OVER-16): the flag, the quick answer of the spectrum header, and what the window says when a flag could not be read
        def over():
            fill = [rec(f"Filler {i}", "D" * 13 + chr(65 + i) + "-UHFFFAOYSA-N", OTHER, 700.1 + i) for i in range(17)]
            ids = pg.evaluate("(async l => { const o = []; for (const [i, t] of l.entries()) o.push((await LIB.call('add', {file: new File([t], `fill${i}.msp`)})).info.id); return o; })", fill)
            assert pg.evaluate("LIB.call('list').then(r => r.libs.length)") > 17
            pg.evaluate("LIB.identifyAll(E.files.find(f=>f.kind==='ms2').k)"); pg.wait_for_selector("#li-list tr.row", timeout=60000)
            row = pg.locator("#li-list tr.row", has_text="Spectrum agrees").first.inner_text().replace("\n", " ")
            assert "Common contaminant · Spectrum matches" in row, row
            assert "not checked" not in pg.inner_text("#li-st"), pg.inner_text("#li-st")
            pg.evaluate("document.querySelector('#libwhat').close()")
            ask = "(q => LIB.call('match', {peaks: q[0], prec: q[1], pol: 1, tol: {v: 10, unit: 'ppm'}, frag: 0.01, top: 1, noCont: true}).then(r => JSON.parse(r.text).compounds.map(c => c.name)))"
            assert pg.evaluate(ask, [PEAKS, 300.1]) in (["Plain compound"], ["Plastic agrees"]), "a hit of the first group"
            assert pg.evaluate(ask, [OTHER, 716.1]) == ["Filler 16"], "a hit of the last group"
            pg.evaluate("window._call = LIB.call; LIB.call = async (c, ...a) => { const r = await _call(c, ...a); return c === 'searchAll' ? {...r, contMissed: 3} : r; }; null")
            pg.evaluate("LIB.identifyAll(E.files.find(f=>f.kind==='ms2').k)"); pg.wait_for_function("document.querySelector('#li-st').textContent.includes('known contaminants not checked for 3 MS2')", timeout=60000)
            pg.evaluate("document.querySelector('#libwhat').close(); LIB.call = _call; null")
            pg.evaluate("(async l => { for (const id of l) await LIB.call('remove', {id}); })", ids)
        step("over 16 libraries: the contaminant flag and the quick answer stay, a missing flag is said", over)
        # polymer series (CONT-POLYMER): peaks spaced by 44.0262 (PEG) make a flag line above the hits; the hits are not touched
        # the tab draws itself too, for the cell that is chosen (none here), and may do it after the drawing asked by the test: the press follows that drawing at once
        def search_now(): pg.evaluate("(async () => { await IDP.render(document.querySelector('#hri-body'), {level: 2}, () => false); document.querySelector('#idn-go').click(); })()")
        def polymer():
            peg = [(89.0597, 40.0), (133.0859, 100.0), (177.1121, 70.0), (221.1383, 30.0)]
            pg.evaluate("LIB.queryOf = () => ({peaks: %s, prec: 300.1, pol: 1, f: {k: 0, label: 'f'}, rt: 5.25})" % json.dumps(peg))
            pg.evaluate("BARRA.setTab('idn')"); pg.wait_for_selector("#idn-go", timeout=15000); search_now(); idle()
            pg.wait_for_function("document.querySelector('#idn-res').innerText.includes('Polymer series')", timeout=15000)
            t = pg.inner_text("#idn-res"); assert "Polymer series · PEG · repeat unit C2H4O (44.0262 Da) · 3 steps" in t, t
            pg.evaluate("LIB.queryOf = () => ({peaks: %s, prec: 300.1, pol: 1, f: {k: 0, label: 'f'}, rt: 5.25})" % json.dumps(PEAKS))
        step("a PEG series in the query is flagged above the hits", polymer)
        # right click on an MS2 spectrum: «Save to My lab library» keeps it in a library searched with the others; a second save of the same spectrum says so
        def mylab():
            pg.evaluate("localStorage.removeItem('mzlab.mylab.spectra')")
            run = lambda: pg.evaluate("(async () => { await AZIONI.get('spec.labSave').run({view: 'spec', p: {level: 2}}); })()")
            run(); pg.wait_for_function("document.body.innerText.includes('Saved to My lab (1 spectra)')", timeout=20000)
            libs = pg.evaluate("LIB.call('list').then(r => r.libs.map(l => l.name))"); assert "My lab" in libs, libs
            run(); pg.wait_for_function("document.body.innerText.includes('Already in My lab')", timeout=20000)
            pg.evaluate("BARRA.setTab('idn')"); pg.wait_for_selector("#idn-go", timeout=15000); search_now(); idle(); pg.wait_for_selector("#idn-res tbody tr", timeout=15000)
            assert any(x.startswith("m/z 300.1000 RT 5.25") for x in rows()), rows()
        step("Save to My lab library adds the spectrum once, and it is found", mylab)
        step("nothing left the site", lambda: external and (_ for _ in ()).throw(AssertionError(external[:3])))
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
sys.exit(0 if all(s == "ok" for _, s in steps) else 1)
