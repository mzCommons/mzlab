"""Identification tab of the information bar: no explanatory texts and no «identify all» button, «Search» enabled only with a spectrum and a library on,
libraries as switches set by polarity and level, the «Libraries ▾» menu (download links only: the CSP does not allow fetching from the sources, open file / folder),
the candidates with entropy and cosine, the mirror of the chosen one and the list folded after a search. Synthetic libraries; no request leaves the site."""
# covers: mzlab/web/ident-pannello.js, mzlab/web/ident-specchio.js, mzlab/web/ident-catalogo.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_hr import synth, load
step = steps = Steps()
D = synth("identlib")
r = Run(port=8988, wd="/tmp/wd_identlib")
PEAKS = [(80.0, 30.0), (120.0, 100.0), (150.0, 60.0), (210.0, 40.0)]
def msp(name, mode):
    return f"Name: {name}\nPrecursorMZ: 300.1\nIon_mode: {mode}\nPrecursor_type: [M+H]+\nNum Peaks: {len(PEAKS)}\n" + "\n".join(f"{m:.4f}\t{i:.1f}" for m, i in PEAKS) + "\n\n"
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.set_viewport_size({"width": 1500, "height": 1500})
        external = []
        pg.on("request", lambda q: external.append(q.url) if not q.url.startswith(("http://127.0.0.1", "http://localhost", "data:", "blob:")) else None)
        load(pg, [D / "HR_DDA-Exploris-t30.mzML"], 4000, 2)
        body = lambda: pg.inner_text("#hri-body")
        def texts():
            pg.evaluate("BARRA.setTab('idn')"); pg.wait_for_selector("#idn-go", timeout=15000); t = body()
            for gone in ("Comparing with", "Identify all", "never a certainty", "The spectrum must be"): assert gone not in t, t
            assert pg.locator("#hri-a").count() == 0 and pg.get_attribute("#idn-go", "aria-disabled") == "true" and pg.inner_text("#idn-add").startswith("Libraries")
            pg.click("#idn-add"); t = body(); assert "Open file" in t and "Open folder" in t and "Download" in t, t; pg.click("#idn-add")
        step("no introductory texts, no «identify all» button", texts)
        def empty_action():
            pg.get_by_role("button", name="Get a library", exact=True).click(timeout=5000)
            pg.wait_for_selector("#libdlg[open]", timeout=10000)
            pg.click("#lib-x")
        step("the empty panel opens Spectral libraries directly", empty_action)
        def autoselect():
            for n, m in (("Pos", "Positive"), ("Neg", "Negative")):
                pg.evaluate("(async t => { await LIB.call('add', {file: new File([t[0]], t[1])}) })(%s)" % __import__("json").dumps([msp("Entry " + n, m), n.lower() + ".msp"]))
            pg.evaluate("LIB.queryOf = () => ({peaks: %s, prec: 300.1, pol: 1, f: {k: 0, label: 'f'}, rt: 5.25})" % __import__("json").dumps(PEAKS))
            pg.evaluate("IDP.render(document.querySelector('#hri-body'), {level: 2}, () => false)"); pg.wait_for_selector("#hri-body input[data-id]", timeout=15000)
            assert "MS², RT 5.25 min, m/z 300.1000, +" in " ".join(body().split()), body()
            ck = pg.evaluate("[...document.querySelectorAll('#hri-body input[data-id]')].map(c => [c.getAttribute('aria-label'), c.checked, c.closest('tr').title])")
            d = {n: (c, t) for n, c, t in ck}; assert d["pos"][0] and not d["neg"][0], ck
            assert d["neg"][1].startswith("neg: 1 spectra · off, other polarity than the spectrum · msp") and d["pos"][1].startswith("pos: 1 spectra · searched for this spectrum · msp"), ck
            assert pg.evaluate("[...document.querySelectorAll('#hri-body input[data-id]')].every(c => c.getAttribute('role') === 'switch')")
            assert "1 of 2 on" in body() and pg.get_attribute("#idn-go", "aria-disabled") == "false", body()
        step("two libraries (positive, negative): the compatible one is ticked by itself, with the reason as tooltip", autoselect)
        def nospectrum():
            pg.evaluate("IDP.render(document.querySelector('#hri-body'), null, () => false)"); pg.wait_for_selector("#hri-body input[data-id]", timeout=15000)
            ck = pg.evaluate("[...document.querySelectorAll('#hri-body input[data-id]')].map(c => [c.checked, c.disabled, c.title])")
            assert ck and all(c and not d and "polarity checked with the spectrum" in t for c, d, t in ck), ck
            assert pg.get_attribute("#idn-go", "aria-disabled") == "true" and pg.get_attribute("#idn-go", "title") == "Choose a cell with an MS² spectrum first"
            pg.evaluate("IDP.render(document.querySelector('#hri-body'), {level: 2}, () => false)"); pg.wait_for_selector("#hri-body input[data-id]", timeout=15000)
        step("no MS2 spectrum: the switches stay usable, «Search» is off and its tooltip says why", nospectrum)
        def search():
            pg.click("#idn-go"); pg.wait_for_selector("#idn-res tbody tr", timeout=20000)
            names = [t.split("\n")[0] for t in pg.locator("#idn-res tbody tr th").all_inner_texts()]; assert names == ["Entry Pos"], names
            ent, cos = (float(x) for x in pg.locator("#idn-res tbody tr td.num").all_inner_texts()[:2]); assert ent > 0.99 and cos > 0.99, (ent, cos)
            heads = pg.locator("#idn-res thead th").all_inner_texts(); assert heads[1].startswith("Entropy") and heads[2] == "Cosine", heads
            mir = pg.evaluate("(c => c && c.dataset.lines)(document.querySelector('#idn-mir'))"); assert mir and mir != '[]', "the best candidate has its mirror"
            assert pg.locator("#hri-body input[data-id]").count() == 0 and pg.get_attribute("#idn-fold", "aria-expanded") == "false" and "pos" in pg.inner_text("#idn-fold")
            pg.click("#idn-fold"); pg.wait_for_selector("#hri-body input[data-id]", timeout=5000)
            pg.evaluate("document.querySelector('#hri-body input[data-id]:checked').click()"); pg.wait_for_function("!document.querySelector('#hri-body input[data-id]:checked')")
            assert pg.locator("#idn-res tbody tr").count() == 1, "the table stays while the switches change"
            assert pg.get_attribute("#idn-go", "aria-disabled") == "true" and pg.get_attribute("#idn-go", "title") == "Turn on at least one library"
            pg.evaluate("document.querySelector('#idn-go').click()"); pg.wait_for_function("document.querySelector('#idn-msg').innerText.includes('Turn on at least one library')", timeout=10000)
        step("search: entropy and cosine of the libraries that are on, the mirror of the best, the list folds; with every switch off «Search» says why", search)
        def mirror_tools():
            assert pg.locator("#idn-mt button").count() == 5 and pg.locator("#idn-loss").get_attribute("role") == "switch"
            assert not pg.evaluate("document.querySelector('#idn-mir').dataset.loss"), "no loss labels until the switch is on"
            pg.click("#idn-loss"); pg.wait_for_function("document.querySelector('#idn-mir').dataset.loss", timeout=5000)
            labels = pg.evaluate("JSON.parse(document.querySelector('#idn-mir').dataset.loss)")
            assert len(labels) == 4 and all(x.startswith("−") for x in labels) and any(x.startswith("−220.1") for x in labels), labels      # 300.1 minus the four peaks of the entry
            assert pg.is_checked("#idn-loss")
            for kind in ("svg", "png"):
                with pg.expect_download(timeout=15000) as dl: pg.click("#idn-" + kind)
                name = dl.value.suggested_filename; assert name.startswith("mirror-Entry-Pos-pos") and name.endswith("." + kind), name
                data = open(dl.value.path(), "rb").read()
                if kind == "svg": txt = data.decode(); assert "Precursor m/z 300.1000" in txt and "Entry Pos" in txt and "−220.1" in txt and "Entropy" in txt, txt[:600]
                else: assert data[:8] == b"\x89PNG\r\n\x1a\n" and len(data) > 3000, len(data)
            pg.evaluate("(() => { window.clipboardCopy = async o => { window.__cp = await o['text/plain']; }; })()")
            pg.click("#idn-svgc"); pg.wait_for_function("window.__cp", timeout=5000)
            svg = pg.evaluate("window.__cp"); assert svg.startswith("<svg") and "Precursor m/z 300.1000" in svg and "−220.1" in svg, svg[:300]
            pg.evaluate("window.__cp = null")
            pg.click("#idn-row"); pg.wait_for_function("window.__cp", timeout=5000)
            rows = pg.evaluate("window.__cp").strip().split("\n"); cells = rows[-1].split("\t"); heads = rows[-2].split("\t")
            assert heads[0] == "Name" and "Entropy" in heads and cells[0] == "Entry Pos" and cells[heads.index("Library")] == "pos" and (cells[heads.index("Shared peaks")], cells[heads.index("Peaks searched")]) == ("4", "4"), (heads, cells)
            pg.evaluate("(() => { window.__big = 0; LIB.whatIs = async p => { window.__big++; }; })()"); pg.click("#idn-big"); pg.wait_for_function("window.__big === 1", timeout=5000)
            pg.click("#idn-loss"); pg.wait_for_function("!document.querySelector('#idn-mir').dataset.loss", timeout=5000)
        step("mirror tools: loss labels on the matched peaks, PNG and SVG with the scores written on them, copy SVG, copy row, enlarge", mirror_tools)
        def panel_sizes():
            # Keep the synthetic search and supply the presentation field of an installed package.
            pg.evaluate("""() => {
              const call = LIB.call, paint = CanvasRenderingContext2D.prototype.fillText;
              window.__restorePanel = () => { LIB.call = call; CanvasRenderingContext2D.prototype.fillText = paint; };
              LIB.call = async (...args) => {
                const reply = await call(...args);
                if (args[0] === "list") for (const lib of reply.libs)
                  if (lib.name === "pos") lib.catalogName = "Synthetic ESI+ library";
                return reply;
              };
              CanvasRenderingContext2D.prototype.fillText = function(text,x,y,...rest) {
                if (this.canvas.id === "idn-mir") {
                  const w = this.measureText(text).width;
                  if (text === "experimental") this.canvas.__experimental = [x+w,y];
                  if (text.includes("shared peak")) this.canvas.__shared = [x-w,y];
                }
                return paint.call(this,text,x,y,...rest);
              };
            }""")
            try:
                for width, height in [(1440,900),(1280,800),(1180,820),(820,1180)]:
                    pg.set_viewport_size({"width":width, "height":height})
                    pg.evaluate("() => new Promise(done => requestAnimationFrame(() => requestAnimationFrame(() => done(true))))")
                    pg.evaluate("BARRA.setTab('idn')")
                    pg.wait_for_selector("#idn-go", timeout=5000)
                    pg.evaluate("""async () => {
                      await IDP.render(document.querySelector('#hri-body'), {level:2}, () => false);
                    }""")
                    # A resize can replace the panel after the mirror paints. Read one live render.
                    state = pg.wait_for_function("""() => {
                      const box = document.querySelector('#idn-res .idn-sc'), cell = box?.querySelector('tbody td:last-child');
                      const cv = document.querySelector('#idn-mir'), sub = box?.querySelector('.sub');
                      const header = document.querySelector('#idn-mirh');
                      if (!cell || !sub || !header || !cv?.__experimental || !cv.__shared) return false;
                      return [box.clientWidth, box.scrollWidth, cell.innerText, cell.getBoundingClientRect().right,
                        box.getBoundingClientRect().right, cv.__experimental, cv.__shared, sub.innerText, header.innerText, sub.title];
                    }""", timeout=5000)
                    client, total, count, right, edge, exp, shared, label, heading, title = state
                    assert client > 0 and total <= client + 1 and right <= edge + 1 and count == "4/4", state
                    assert abs(exp[1]-shared[1]) >= 14 or exp[0] < shared[0], state
                    for text in (label, heading):
                        assert "Synthetic ESI+ library" in text, state
                    assert "pos.msp" in title, state
            finally:
                pg.evaluate("window.__restorePanel()")
                pg.set_viewport_size({"width":1500, "height":1500})
        step("the peak count, mirror captions and catalog title fit desktop and tablet panels", panel_sizes)
        def label_room():
            # Ten matched peaks at the same x: the strongest labels keep a free row each, the rest are left out instead of overprinting.
            got = pg.evaluate("""async () => {
                const {labelsAt} = await import('/static/ident-specchio.js');
                const n = 10, mz = Array.from({length: n}, (_, i) => 100 + i * 0.001), it = mz.map((_, i) => 1 - i * 0.01);
                const m = {r: {prec: 300, pairs: mz.map((_, i) => [i, i, 0])}, q: {prec: 300, mz, it, hr: true}, lblq: new Set(), mid: 200, half: 150, X: () => 100};
                return labelsAt(m).map(r => [r.y, r.loss]);
            }""")
            ys = sorted(y for y, _ in got)
            assert 1 <= len(got) < 10 and all(y >= 12 for y in ys) and all(b - a >= 13 for a, b in zip(ys, ys[1:])), got      # no two labels closer than a row
            assert any(abs(loss - 200) < 1e-6 and y == 33 for y, loss in got), got      # the strongest peak (index 0, loss 200) keeps its own row
        step("label room: a loss label that finds no free row is left out, the strongest keep theirs", label_room)
        def folder():
            import tempfile; d = tempfile.mkdtemp(); open(d + "/c.msp", "w").write(msp("Entry C", "Positive")); open(d + "/nota.txt", "w").write("x"); open(d + "/vuota.msp", "w").write("")
            pg.set_input_files("#idn-din", d)
            pg.wait_for_function("document.querySelector('#idn-msg').innerText.includes('Loaded: 1 · ignored: 2')", timeout=20000)
            pg.click("#idn-ign"); assert pg.get_attribute("#idn-ign", "aria-expanded") == "true"
            t = pg.text_content("#idn-ignl"); assert "format not supported" in t and "nota.txt" in t and "vuota.msp" in t, t
            pg.click("#idn-ign"); assert pg.locator("#idn-ignl").count() == 0
        step("load folder: what is recognised is loaded, the rest is counted", folder)
        def grouped():
            ik = "ABCDEFGHIJKLMN-OPQRSTUVWX-N"
            two = "".join(msp("Entry G", "Positive").replace("Name: Entry G\n", f"Name: Entry G\nInChIKey: {ik}\nFormula: C10H10N2O3\nCollision_energy: {ce}\n") for ce in (20, 40))
            pg.evaluate("(async t => { await LIB.call('add', {file: new File([t], 'grp.msp')}) })(%s)" % __import__("json").dumps(two))
            other = msp("Entry G", "Positive").replace("Name: Entry G\n", "Name: entry g [M+H]+\n")       # another library: no InChIKey, other case, adduct in the name
            pg.evaluate("(async t => { await LIB.call('add', {file: new File([t], 'grp2.msp')}) })(%s)" % __import__("json").dumps(other))
            pg.evaluate("IDP.render(document.querySelector('#hri-body'), {level: 2}, () => false)"); pg.wait_for_selector("#hri-body input[data-id]", timeout=15000)
            pg.evaluate("document.querySelectorAll('#hri-body input[data-id]').forEach(c => { if (!c.checked && ['grp', 'grp2'].includes(c.getAttribute('aria-label'))) c.click(); })")
            ready = "#idn-res[aria-busy=false] .nsp:enabled"
            pg.click("#idn-go"); pg.wait_for_selector(ready, timeout=20000)
            # Keep the current rows on screen while the next real search waits for its reply.
            pg.evaluate("""() => {
                const call = LIB.call, wait = new Promise(resolve => { window.finishGroup = resolve; });
                LIB.call = async function (...args) {
                    if (args[0] === "match") await wait;
                    return call.apply(this, args);
                };
                window.resumeGroup = () => { LIB.call = call; window.finishGroup(); };
                document.querySelector("#idn-go").click();
            }""")
            try:
                assert pg.locator("#idn-res[aria-busy=true] .nsp").is_disabled(timeout=5000)
                pg.evaluate("document.querySelector('#idn-res .nsp').click()")
                assert pg.locator("#idn-res tr.alt").count() == 0
            finally:
                pg.evaluate("window.resumeGroup()")
            pg.wait_for_selector(ready, timeout=20000)
            heads = pg.locator("#idn-res tbody tr:not(.alt) th").all_inner_texts(); assert sum(h.strip().lower().startswith("entry g") for h in heads) == 1, heads
            assert pg.inner_text("#idn-res .nsp") == "×3" and "2 libraries" in pg.inner_text("#idn-res tbody"), pg.inner_text("#idn-res tbody")
            assert "[M+H]+" not in pg.locator("#idn-res tbody tr:not(.alt) th").first.inner_text().split("\n")[0], "the adduct is not part of the name"
            pg.locator(ready).press("Enter")
            assert pg.locator("#idn-res tr.alt").count() == 2
            pg.locator(ready).press("Space")
            assert pg.locator("#idn-res tr.alt").count() == 0
            pg.click("#idn-res .nsp"); pg.wait_for_selector("#idn-res tr.alt", timeout=5000); assert "CE" in pg.inner_text("#idn-res tbody") and pg.locator("#idn-res tr.alt").count() == 2
            pg.evaluate("[...document.querySelectorAll('#idn-res tbody tr')].find(tr => tr.innerText.includes('CE 40')).querySelector('td').click()"); links = pg.evaluate("[...document.querySelectorAll('#idn-mirh a')].map(a => [a.rel, a.target, a.href.includes(%s)])" % __import__("json").dumps(ik))
            assert len(links) == 2 and all(r == "noopener noreferrer" and t == "_blank" and k for r, t, k in links), links
            note = pg.inner_text("#idn-env"); assert "20 · 40" in note and "lowest to highest" in note, note       # the band of the energies of the group (LIB-CE-ENVELOPE)
            assert pg.evaluate("document.querySelector('#idn-mir').dataset.prec") == "300.1"
        step("one row per compound (first InChIKey block, or the name without adduct and case, from any library) with ×N, its spectra by energy, PubChem/CompTox links, precursor mark", grouped)
        def provenance():
            import hashlib, json
            text = msp("Entry V", "Positive"); sha = hashlib.sha256(text.encode()).hexdigest()
            pg.evaluate("(async t => { await LIB.call('add', {file: new File([t], 'ver.msp'), version: '2026.1'}) })(%s)" % json.dumps(text))
            pg.evaluate("IDP.render(document.querySelector('#hri-body'), {level: 2}, () => false)")
            if pg.locator("#idn-fold[aria-expanded=false]").count(): pg.click("#idn-fold")
            pg.wait_for_selector("#hri-body input[data-id]", timeout=15000)
            tip = pg.evaluate("document.querySelector('#hri-body input[aria-label=ver]').title")
            assert "v2026.1" in tip and ("SHA-256 " + sha[:12]) in tip, tip
            nov = pg.evaluate("document.querySelector('#hri-body input[aria-label=grp]').title"); assert "SHA-256 " in nov and not __import__("re").search(r"· v\d", nov), nov
        step("a library shows its declared version and the SHA-256 of the imported file in the tooltip; an import without version shows only the SHA-256", provenance)
        def retention():
            text = msp("Entry R", "Positive").replace("Name: Entry R\n", "Name: Entry R\nRetentionTime: 5.0\n")
            pg.evaluate("(async t => { await LIB.call('add', {file: new File([t], 'rtlib.msp'), chrom: 'C18 test 18 min'}) })(%s)" % __import__("json").dumps(text))
            pg.evaluate("IDP.render(document.querySelector('#hri-body'), {level: 2}, () => false)")
            if pg.locator("#idn-fold[aria-expanded=false]").count(): pg.click("#idn-fold")
            pg.wait_for_selector("#idn-chrom", timeout=15000)
            pg.evaluate("document.querySelectorAll('#hri-body input[data-id]').forEach(c => { if (c.checked !== (c.getAttribute('aria-label') === 'rtlib')) c.click(); })")
            pg.click("#idn-go"); pg.wait_for_selector("#idn-res tbody tr", timeout=20000)
            pg.wait_for_function("[...document.querySelectorAll('#idn-res tbody tr')].some(t => t.innerText.includes('Entry R'))", timeout=20000)
            assert "ΔRT" not in pg.inner_text("#idn-res tbody"), "no chromatography given: no retention hint"
            pg.fill("#idn-chrom", "c18 TEST 18 min"); pg.press("#idn-chrom", "Enter"); pg.evaluate("document.querySelector('#idn-chrom').dispatchEvent(new Event('change'))")
            pg.wait_for_function("[...document.querySelectorAll('#idn-res tbody tr')].some(t => t.innerText.includes('Entry R') && t.innerText.includes('ΔRT +0.25'))", timeout=20000)
            assert "ΔRT +0.25 min" in pg.inner_text("#idn-res tbody"), pg.inner_text("#idn-res tbody")
            pg.fill("#idn-chrom", "HILIC"); pg.evaluate("document.querySelector('#idn-chrom').dispatchEvent(new Event('change'))")
            pg.wait_for_function("[...document.querySelectorAll('#idn-res tbody tr')].some(t => t.innerText.includes('Entry R') && t.innerText.includes('ΔRT unavailable'))", timeout=20000)
            assert "ΔRT +" not in pg.inner_text("#idn-res tbody"), pg.inner_text("#idn-res tbody"); assert pg.locator("#idn-res tbody tr").count() >= 1
        step("retention hint: ΔRT only when the library states the chromatography given for the file; another one says «unavailable» and removes nothing", retention)
        def same_name():
            # two libraries with one display name: each switch and each result keeps the provenance and the retention hint of its own library (id, not name)
            import hashlib, json
            text = lambda rt: msp("Entry T", "Positive").replace("Name: Entry T\n", f"Name: Entry T\nRetentionTime: {rt}\n")
            a, b = text("5.0"), text("5.4")
            for t, fn, ver, chrom in ((a, "twin.msp", "7.1", "C18 twin 18 min"), (b, "twin.txt", "8.2", "HILIC twin 12 min")):     # same display name, two file names = two ids
                pg.evaluate("(async t => { await LIB.call('add', {file: new File([t[0]], t[1]), version: t[2], chrom: t[3]}) })(%s)" % json.dumps([t, fn, ver, chrom]))
            pg.evaluate("IDP.render(document.querySelector('#hri-body'), {level: 2}, () => false)")
            if pg.locator("#idn-fold[aria-expanded=false]").count(): pg.click("#idn-fold")
            pg.wait_for_selector("#idn-chrom", timeout=15000)
            ids = pg.evaluate("[...document.querySelectorAll('#hri-body input[data-id]')].filter(c => c.getAttribute('aria-label') === 'twin').map(c => c.dataset.id)")
            assert len(ids) == 2 and ids[0] != ids[1], ids
            pg.evaluate("document.querySelectorAll('#hri-body input[data-id]').forEach(c => { if (c.checked !== (c.getAttribute('aria-label') === 'twin')) c.click(); })")
            # Changing chromatography already starts a search. Commit on the same input before the panel can redraw.
            pg.evaluate("""() => {
                const ch = document.querySelector('#idn-chrom');
                ch.value = 'c18 TWIN 18 min';
                ch.dispatchEvent(new Event('change'));
            }""")
            pg.wait_for_function("document.querySelector('#idn-res[aria-busy=false] tbody')?.innerText.includes('Entry T')", timeout=20000)
            if pg.locator("#idn-fold[aria-expanded=false]").count(): pg.click("#idn-fold")
            pg.wait_for_selector("#hri-body input[data-id]", timeout=5000)
            tips = lambda: {c[0]: c[1] for c in pg.evaluate("[...document.querySelectorAll('#hri-body input[data-id]')].filter(c => c.getAttribute('aria-label') === 'twin').map(c => [c.dataset.id, c.title])")}
            t = tips(); first, second = t[ids[0]], t[ids[1]]
            assert "v7.1" in first and "v8.2" not in first and "SHA-256 " + hashlib.sha256(a.encode()).hexdigest()[:12] in first, first
            assert "v8.2" in second and "v7.1" not in second and "SHA-256 " + hashlib.sha256(b.encode()).hexdigest()[:12] in second, second
            assert "retention times comparable" in first and "ΔRT unavailable" in second, (first, second)
            rows = pg.evaluate("[...document.querySelectorAll('#idn-res tbody tr')].map(r => r.innerText)")
            assert any("ΔRT +0.25" in r for r in rows) and not any("ΔRT +0.65" in r for r in rows), rows      # the entry of the second library (5.4 min) has no hint: another chromatography
        step("two libraries with the same name: provenance and retention hint stay with each one's own id", same_name)
        def mute():
            cos = lambda: float(pg.locator("#idn-res tbody tr td.num").all_inner_texts()[1])
            before = cos(); assert before > 0.99, before
            pg.select_option("#idn-mute select", index=0); pg.click("#idn-mute button:not(.lnk)")
            pg.wait_for_function("document.querySelectorAll('#idn-mute button.lnk').length === 1", timeout=20000)
            pg.wait_for_function("parseFloat(document.querySelectorAll('#idn-res tbody tr td.num')[1].innerText) < 0.99", timeout=20000)
            assert cos() < before, "a muted shared peak lowers the score"
            pg.click("#idn-mute button.lnk"); pg.wait_for_function("parseFloat(document.querySelectorAll('#idn-res tbody tr td.num')[1].innerText) > 0.99", timeout=20000)
            assert pg.locator("#idn-mute button.lnk").count() == 0
            xy = pg.evaluate("(() => { const c = document.querySelector('#idn-mir'), g = c._mg, r = c.getBoundingClientRect(), m = g.q.mz[0]; return [r.left + g.X(m) * r.width / c.width, r.top + (g.mid - 20) * r.height / c.height]; })()")
            pg.mouse.click(xy[0], xy[1]); pg.wait_for_function("document.querySelectorAll('#idn-mute button.lnk').length === 1", timeout=20000)
            pg.click("#idn-mute button.lnk"); pg.wait_for_function("document.querySelectorAll('#idn-mute button.lnk').length === 0", timeout=20000)
        step("muting a peak (list or click on the mirror) searches again without it and lowers the score; its chip restores it", mute)
        def order():
            # the first search is answered late: its older peak list must not cover the newer one
            pg.evaluate("(() => { const c = (window.__lc = LIB.call).bind(LIB); window.__ms = []; let first = true; LIB.call = async (n, a, f) => { if (n === 'match') { window.__ms.push(a); if (first) { first = false; await new Promise(r => setTimeout(r, 1800)); const x = await c(n, a, f); window.__late = true; return x; } } return c(n, a, f); }; })()")
            pg.select_option("#idn-mute select", index=0); pg.click("#idn-mute button:not(.lnk)")
            pg.select_option("#idn-mute select", index=1); pg.click("#idn-mute button:not(.lnk)")
            pg.wait_for_function("document.querySelectorAll('#idn-mute button.lnk').length === 2", timeout=20000)
            two = pg.evaluate("document.querySelectorAll('#idn-res tbody tr td.num')[1].innerText")
            wait_for_js(pg, "window.__late === true")        # the slow first answer has come back by now
            assert pg.evaluate("document.querySelectorAll('#idn-res tbody tr td.num')[1].innerText") == two, "the late answer of the older search did not replace the newer one"
            assert pg.get_attribute("#idn-res", "aria-busy") == "false" and len(pg.evaluate("window.__ms")) == 2
            for k in (1, 0): pg.click("#idn-mute button.lnk"); wait_for_js(pg, "document.querySelectorAll('#idn-mute button.lnk').length === %d && document.querySelector('#idn-res').getAttribute('aria-busy') === 'false'" % k)
            pg.wait_for_function("document.querySelectorAll('#idn-mute button.lnk').length === 0 && document.querySelector('#idn-res').getAttribute('aria-busy') === 'false'", timeout=20000)
            pg.evaluate("(() => { LIB.call = window.__lc; })()")                    # one wrapper at a time: the next step records again
        step("two quick mutes with a slow first answer: the result of the latest peak list stays", order)
        def pending():
            # a scan picked while a search runs is searched by itself when that search ends
            pg.evaluate("(() => { const c = window.__lc; let first = true; window.__ms = []; LIB.call = async function (n, a, f) { if (n === 'match') { window.__ms.push(a); if (first) { first = false; await new Promise(r => setTimeout(r, 1500)); } } return c.call(this, n, a, f); }; })()")
            pg.evaluate("document.querySelector('#idn-go').click()")
            pg.evaluate("LIB.queryOf = () => ({peaks: %s, prec: 300.1, pol: 1, f: {k: 1, label: 'g'}, rt: 6.5})" % __import__("json").dumps(PEAKS))
            pg.evaluate("IDP.render(document.querySelector('#hri-body'), {level: 2}, () => false)")
            pg.wait_for_function("window.__ms.length >= 2", timeout=20000)
            assert pg.evaluate("window.__ms[1].rt") == 6.5, pg.evaluate("window.__ms")
            pg.wait_for_function("document.querySelector('#idn-res').getAttribute('aria-busy') === 'false'", timeout=20000)
            pg.evaluate("(() => { LIB.call = window.__lc; })()")
        step("a scan picked while a search is busy is searched when that search ends", pending)
        def catalog():
            pg.evaluate("IDP.render(document.querySelector('#hri-body'), {level: 2}, () => false)"); pg.click("#idn-add"); pg.click("#cat-b")
            try: pg.wait_for_selector("#cat-box .cat-it", timeout=10000)
            except Exception: raise AssertionError("the catalog list did not show: " + str(pg.evaluate("(() => { const b = document.querySelector('#cat-box'); return b && [b.hidden, b.getAttribute('aria-busy'), b.innerText.slice(0, 120), document.querySelector('#cat-b').getAttribute('aria-expanded')]; })()"))) from None
            assert pg.locator("#cat-box .cat-it").count() >= 20 and "GNPS (All-no propagated)" in pg.inner_text("#cat-box") and "Zenodo" in pg.inner_text("#cat-box")
            try: pg.wait_for_function("document.querySelector('#cat-b').getAttribute('aria-expanded') === 'true'", timeout=5000)      # the list can show before a render of the menu has settled
            except Exception: raise AssertionError("the catalog button is not expanded: " + str(pg.evaluate("(() => { const b = document.querySelector('#cat-b'), x = document.querySelector('#cat-box'); return [b && b.getAttribute('aria-expanded'), x && x.hidden, x && x.querySelectorAll('.cat-it').length]; })()"))) from None
            pg.evaluate("IDP.render(document.querySelector('#hri-body'), {level: 2}, () => false)")      # a redraw of the panel keeps the open list
            pg.wait_for_selector("#cat-box .cat-it", timeout=10000); assert pg.evaluate("document.querySelector('#cat-b').getAttribute('aria-expanded')") == "true"
            assert pg.locator("#cat-box").evaluate("""box => {
                const pane = document.querySelector('#sb-pane').getBoundingClientRect(), r = box.getBoundingClientRect();
                return r.left >= pane.left && r.right <= pane.right && box.scrollWidth <= box.clientWidth;
            }"""), "catalogue links must fit inside the sidebar without horizontal scrolling"
            sites = pg.evaluate("[...document.querySelectorAll('#cat-box a[target=_blank]')].map(a => [a.rel, a.href.startsWith('https://'), a.getAttribute('aria-label')])")
            assert sites and all(x[0] == "noopener noreferrer" and x[1] and x[2].startswith("Open ") and x[2].endswith(" site") for x in sites), sites[:2]
            dls = pg.evaluate("[...document.querySelectorAll('#cat-box a[download]')].map(a => [a.rel, a.href.startsWith('https://'), a.getAttribute('aria-label')])")
            assert len(dls) == len(sites) and all(x[0] == "noopener noreferrer" and x[2].startswith("Download") for x in dls)
            assert pg.evaluate("import('/static/ident-catalogo.js').then(m => [m.isSupported('mgf'), m.isSupported('parquet')])") == [True, False]
            redraw = "IDP.render(document.querySelector('#hri-body'), {level: 2}, () => false)"
            link = pg.locator("#cat-box a").nth(1)
            link.focus()
            pg.evaluate(redraw)
            assert link.evaluate("a => a === document.activeElement"), "catalog redraw lost link focus"
            pg.focus("#cat-b")
            pg.evaluate(redraw); assert pg.evaluate("document.activeElement.id") == "cat-b", "a redraw took the focus from the button"      # else Escape goes to the page and the list stays open
            pg.fill("#idn-chrom", "typed, not confirmed"); pg.evaluate(redraw)
            assert pg.evaluate("[document.activeElement.id, document.activeElement.value]") == ["idn-chrom", "typed, not confirmed"], "a redraw lost the text the user was typing"
            pg.focus("#cat-b"); pg.wait_for_function("document.querySelector('#idn-chrom').defaultValue === 'typed, not confirmed'", timeout=15000)      # leaving the field confirms it
            pg.wait_for_function("document.activeElement.id === 'cat-b'", timeout=15000)
            pg.keyboard.press("Escape"); assert pg.evaluate("document.querySelector('#cat-box').hidden") is True
        step("«Libraries ▾» → «Download…»: entries with download and site links (noopener noreferrer), Escape closes", catalog)
        def library_keys():
            pg.locator("#idn-add").press("Escape")
            for width in (820, 390, 1500):
                pg.set_viewport_size({"width": width, "height": 1000})
                # setTab replaces the old controls on the next frame. Exercise the new menu.
                previous = pg.query_selector("#idn-add")
                pg.evaluate("BARRA.setTab('idn')")
                if previous:
                    pg.wait_for_function("old => !old.isConnected", arg=previous)
                pg.locator("#idn-add").press("ArrowDown")
                for key, target in [("End", "idn-dir"), ("ArrowUp", "idn-file"), ("Home", "cat-b")]:
                    pg.keyboard.press(key)
                    assert pg.evaluate("document.activeElement.id") == target, (width, key)
                pg.keyboard.press("Enter")
                pg.locator("#cat-box a").first.focus()
                for trigger in ("cat-b", "idn-add"):
                    pg.keyboard.press("Escape")
                    assert pg.evaluate("BARRA.isOpen() && document.activeElement.id") == trigger, (width, trigger)
                    assert pg.get_attribute("#" + trigger, "aria-expanded") == "false"
            pg.set_viewport_size({"width": 1500, "height": 1500})
        step("Libraries keyboard navigation and nested Escape in sheets and docked", library_keys)
        step("nothing left the site (the catalog menu opens no connection)", lambda: external and (_ for _ in ()).throw(AssertionError(external[:3])))
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
sys.exit(0 if all(s == "ok" for _, s in steps) else 1)
