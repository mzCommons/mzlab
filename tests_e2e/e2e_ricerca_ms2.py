"""«Identify in libraries»: the voice of the menu exists only for high-resolution MS2 spectra; identity and analogs together, level and evidence, stereoisomer groups,
the decision of the chemist (2b only there), the lines of the mirror (pairs of the golden file of Attributio), the thresholds; the master/detail window (layout at
1280 px, sorting, Options, download, 2D structure, hover, keyboard, axe)."""
# covers: mzlab/web/libreria, mzlab/web/mol-svg.js, mzlab/web/livelli
import sys, os, json; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_hr import synth, load
from pathlib import Path


def export_matrix(pg):
    """Reuse the synthetic search, limiting each family independently at the worker boundary."""
    from zipfile import ZipFile
    from xml.etree import ElementTree as ET

    pg.evaluate("""() => {
      const call = LIB.call, copy = window.clipboardCopy;
      window.restoreLibraryExport = () => { LIB.call = call; window.clipboardCopy = copy; };
      LIB.call = async (op, ...args) => {
        const answer = await call(op, ...args);
        if (!['search','analogs'].includes(op)) return answer;
        const rows = answer.results.slice(0, window.libraryTestLimits[op]);
        if (op === 'analogs' && rows.length)
          rows[0] = {...rows[0], name:'Analog sample', delta:-12.1234, shifted:2};
        return {...answer, results: rows};
      };
      window.clipboardCopy = async parts => { window.libraryExportText = await parts['text/plain']; };
    }""")
    try:
        for identities, analogs in [(1, 0), (0, 0), (1, 1), (0, 1)]:
            pg.evaluate("limits => { window.libraryTestLimits = limits; window.libraryExportText = null; }",
                        {"search": identities, "analogs": analogs})
            pg.click("#lw-go")
            pg.wait_for_function("""n => document.querySelector('#lw-list').childElementCount > 0 &&
              document.querySelector('#lw-msg').textContent === '' && document.querySelector('#lw-tab-an').textContent.includes('(' + n + ')')""", analogs)
            assert pg.inner_text("#lw-msg") == "", pg.inner_text("#lw-msg")   # the counts are on the tabs, once
            assert f"({analogs})" in pg.inner_text("#lw-tab-an"), pg.inner_text("#lw-tab-an")
            if not identities and not analogs:
                pg.click("#lw-dl summary")
                pg.click("#lw-xlsx")
                assert pg.inner_text("#lw-msg") == pg.evaluate("I18N.t('lib.nothingSave')")
                continue
            if identities and analogs:
                pg.click("#lw-tab-an")
            tab = "an" if analogs else "id"
            assert pg.get_attribute("#lw-tab-" + tab, "aria-selected") == "true"
            pg.click("#lw-dl summary")
            with pg.expect_download(timeout=5000) as dl:
                pg.click("#lw-xlsx")
            with ZipFile(dl.value.path()) as book:
                sheets = ET.fromstring(book.read("xl/workbook.xml")).findall(".//{*}sheet")
                assert [s.get("name") for s in sheets[:2]] == ["Results", "Analogs"]
                for i, count in enumerate([identities, analogs], 1):
                    rows = ET.fromstring(book.read(f"xl/worksheets/sheet{i}.xml")).findall(".//{*}row")
                    assert len(rows) == count + 1
                if analogs:
                    cells = {c.get("r"): c for c in rows[1]}
                    assert cells["B2"].findtext(".//{*}t") == "Analog sample"
                    assert float(cells["C2"].findtext("{*}v")) == -12.1234
                    assert cells["G2"].findtext("{*}v") == "2"
            pg.click("#lw-dl summary")
            pg.click("#lw-copy")
            pg.wait_for_function("() => typeof window.libraryExportText === 'string'", timeout=5000)
            copied = pg.evaluate("window.libraryExportText")
            assert ("Analog sample" in copied) == bool(analogs), (identities, analogs)
            if analogs:
                assert "\t-12.1234\t" in copied
            assert ("Voce di prova" in copied or "Gemella di prova" in copied) == (not analogs)
    finally:
        pg.evaluate("() => { restoreLibraryExport(); delete window.restoreLibraryExport; delete window.libraryExportText; delete window.libraryTestLimits; }")
        pg.click("#lw-go")
        pg.wait_for_selector("#lw-list tr.row[data-k=id]")


steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e_ricerca_ms2.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + str(e).split("\n")[0][:240]))
GOLD = json.loads((Path(__file__).resolve().parent.parent / "tests" / "golden" / "librerie" / "parita_attributio_ms2.json").read_text())
D = synth("ricms2")
r = Run(port=8981, wd="/tmp/wd_ricms2")
TRIO = "(()=>{const s1=E.panels.find(p=>p.type==='spec'&&p.duo!=null),s2=E.panels.find(p=>p.dda!=null);return {s1,s2}})()"
try:
    with sync_playwright() as p:
        pg = r.page(p); pg.set_viewport_size({"width": 1500, "height": 1500})
        load(pg, [D / "HR_DDA-Exploris-t30.mzML"], 6000, 2); wait_for_js(pg, "E.files.some(f=>f.kind==='ms2')")
        info = pg.evaluate("""(async()=>{const k=E.files.find(f=>f.kind==='ms2').k, d=await J('api/dda?k='+k), cnt={};d.tgt.forEach(t=>{if(t)cnt[t]=(cnt[t]||0)+1});
          const t=+Object.keys(cnt).sort((a,b)=>cnt[b]-cnt[a])[0], i=d.tgt.indexOf(t), s=await J('api/scan?k='+k+'&sid='+d.sid[i]);
          return {k, t, n:cnt[t], sid:d.sid[i], mz:s.mz, y:s.y}})()""")
        pk = [(m, y) for m, y in zip(info["mz"], info["y"]) if m < info["t"] - 1.5 and y > 0]
        def msp(name, prec, peaks, ik):
            return f"Name: {name}\nPrecursorMZ: {prec}\nPrecursor_type: [M+H]+\nIon_mode: Positive\nFormula: C10H10\nInChIKey: {ik}\nLicense: CC BY 4.0\nAuthors: Autore di prova\nAccession: ACC001\nSMILES: CC(C)(C)NCC(O)COc1nsnc1N1CCOCC1\nNum Peaks: {len(peaks)}\n" + "\n".join(f"{m:.5f} {y:.1f}" for m, y in peaks) + "\n\n"
        text = (msp("Voce di prova", info["t"], pk, "AAAAAAAAAAAAAA-AAAAAAAAAA-N") + msp("Gemella di prova", info["t"], pk, "AAAAAAAAAAAAAA-BBBBBBBBBB-N")
                + msp("Analogo di prova", info["t"] - 15.9949, [(m if i < len(pk) // 2 else m - 15.9949, y) for i, (m, y) in enumerate(pk)], "CCCCCCCCCCCCCC-AAAAAAAAAA-N"))
        pg.evaluate("(async t=>{await LIB.call('add',{file:new File([t],'prova.msp')})})(%s)" % json.dumps(text))
        def open_menu():
            pg.evaluate("(async()=>{const t=" + TRIO + ";await DDA.selectMs2(t.s2," + str(info["sid"]) + ")})()"); wait_for_js(pg, "(()=>{const t=" + TRIO + ";return !!(t.s2&&t.s2._a)})()"); frames(pg, 3)
            pos = pg.evaluate("(()=>{const t=" + TRIO + ";t.s2.el.scrollIntoView({block:'center'});const r=t.s2.cv.getBoundingClientRect();return {x:r.left+r.width*0.5,y:r.top+r.height*0.3}})()")
            pg.mouse.click(pos["x"], pos["y"], button="right"); wait_for_js(pg, "!document.querySelector('#ctx').hidden && document.querySelector('#ctx').innerText.includes(\"Identify in libraries\")")
            assert "Identify in libraries" in pg.inner_text("#ctx"), pg.inner_text("#ctx")
        step("the MS2 panel of the DDA trio has the voice «Identify in libraries»", open_menu)
        def result():
            pg.click("#ctx >> text=Identify in libraries"); pg.wait_for_selector("#libwhat[open] #lw-list table", timeout=60000); pg.set_viewport_size({"width": 1280, "height": 800}); wait_for_js(pg, "/Analogs \\([1-9]/.test(document.querySelector('#lw-tab-an').textContent)")
            t = pg.inner_text("#libwhat")
            assert "Candidates (" in t and "Analogs (" in t, t[:300]
            names = pg.locator("#libwhat tr.row[data-k=id]:not([hidden]) td:nth-child(1)").all_inner_texts()
            assert names and (names[0].startswith("Voce di prova") or names[0].startswith("Gemella")), names
            head = pg.inner_text("#lw-list thead")
            for col in ("Name", "Entropy", "Cosine", "Shared peaks", "Δ ppm", "Adduct", "Library"):
                assert col in head, (col, head)
            assert "Cosine" not in pg.inner_text("#lw-detail .lw-meta")   # entropy, cosine, shared peaks and Δ ppm are columns of the row, once
            pg.click("#lw-more summary"); m = pg.inner_text("#lw-more")
            for col in ("Reverse", "Explained intensity", "Polarity", "License", "CC BY", "InChIKey"):
                assert col in m, (col, m)
        step("identity and analogs as two tabs; seven columns in the table, the rare fields behind «Details»", result)
        def layout():
            g = pg.evaluate("""(() => { const d = document.querySelector('#libwhat').getBoundingClientRect(), L = document.querySelector('#lw-list'), ths = [...L.querySelectorAll('thead th')].map(h => h.getBoundingClientRect());
              const tw = c => { const r = document.createRange(); r.selectNodeContents(c); return r.getBoundingClientRect().width; }, inner = c => { const k = getComputedStyle(c); return c.getBoundingClientRect().width - parseFloat(k.paddingLeft) - parseFloat(k.paddingRight); };
              const cut = [...L.querySelectorAll('tr.row:not([hidden]) td.num')].filter(c => tw(c) > inner(c) + 0.5 || getComputedStyle(c).whiteSpace !== 'nowrap').length;
              return {ws: [...L.querySelectorAll('tr.row:not([hidden]) td.num')].slice(0, 6).map(c => [c.textContent, tw(c), inner(c)]), dw: d.width, vw: innerWidth, over: L.scrollWidth - L.clientWidth, lr: L.getBoundingClientRect().right, ths: ths.map(h => [h.left, h.right, h.width]), cut,
                page: document.querySelector('#libwhat').scrollWidth - document.querySelector('#libwhat').clientWidth}; })()""")
            assert g["dw"] >= 0.9 * g["vw"], g                      # near full-screen
            assert g["over"] <= 1 and g["page"] <= 1, g             # no horizontal overflow
            assert g["ths"][0][2] >= 160, g["ths"]                  # the name is not squeezed
            assert all(h[1] <= g["lr"] + 1 for h in g["ths"][:4]), g   # Name, Entropy, Cosine, Shared peaks visible at 1280 px
            assert g["cut"] == 0, (g["cut"], g["ws"])                # numbers on one line, never cut
        step("1280 px: near full-screen window, table without horizontal overflow, the first four columns visible, numbers on one line", layout)
        def groups():
            b = pg.locator("#libwhat [data-grp]"); assert b.count() == 1, b.count()          # the twin shares the first InChIKey block
            assert "same compound" in b.first.get_attribute("title")
            assert pg.locator("#libwhat tr.mem[hidden]").count() == 1
            b.first.click(); wait_for_js(pg, "document.querySelectorAll('#libwhat tr.mem:not([hidden])').length === 1")
        step("entries of the same compound (first InChIKey block: stereoisomers) are grouped, expandable", groups)
        def copy_candidate():
            pg.evaluate("""() => { window.savedCopy = window.clipboardCopy; window.copiedFields = [];
              window.clipboardCopy = async parts => { copiedFields.push(parts); }; }""")
            try:
                def copy(field, expected, key):
                    b = pg.locator(f"#lw-detail [data-lw-copy={field}]")
                    b.press(key)
                    assert pg.evaluate("copiedFields.at(-1)") == {"text/plain": expected}
                    assert b.evaluate("e => e === document.activeElement")
                copy("formula", "C10H10", "Enter")
                copy("smiles", "CC(C)(C)NCC(O)COc1nsnc1N1CCOCC1", "Space")
                for row in ("tr.mem", "tr.row:not(.mem)"):
                    entry = pg.locator("#lw-list " + row).first
                    suffix = "B" if "Gemella" in entry.inner_text() else "A"
                    entry.press("Enter")
                    copy("ik", "A" * 14 + "-" + suffix * 10 + "-N", "Enter")
                assert pg.evaluate("copiedFields.length === 4 && copiedFields[2]['text/plain'] !== copiedFields[3]['text/plain']")
                pg.evaluate("() => { window.clipboardCopy = async () => { throw Error('denied'); }; }")
                pg.locator("[data-lw-copy=formula]").press("Enter")
                assert pg.is_visible(".lw-manual") and pg.input_value(".lw-manual") == "C10H10"
                pg.locator("#lw-list tr.mem").first.click()
                assert not pg.is_visible(".lw-manual")
                pg.evaluate("() => { window.clipboardCopy = () => new Promise(resolve => window.finishCopy = resolve); }")
                pg.locator("[data-lw-copy=ik]").press("Enter")
                pg.locator("#lw-list tr.row:not(.mem)").first.press("Enter")
                pg.evaluate("finishCopy()")
                assert not pg.inner_text("#lw-detail .lw-meta [role=status]")
            finally:
                pg.evaluate("() => { window.clipboardCopy = window.savedCopy; }")
        step("candidate copy uses the selected stereoisomer and offers manual copy on denial", copy_candidate)
        def sorting():
            pg.click("#lw-list [data-sort=name]"); wait_for_js(pg, "document.querySelector('#lw-list th[aria-sort=ascending] [data-sort=name]') !== null")
            n = pg.locator("#libwhat tr.row[data-k=id]:not(.mem) td:nth-child(1)").all_inner_texts(); assert n == sorted(n), n
            pg.click("#lw-list [data-sort=ent]"); wait_for_js(pg, "document.querySelector('#lw-list th[aria-sort=descending] [data-sort=ent]') !== null")
        step("sortable columns (aria-sort), groups kept together", sorting)
        def level():
            v = pg.inner_text("#lw-verdict")
            assert "Best candidate" in v and pg.locator("#lw-verdict .lvb").count() == 1, v
            assert "is " not in pg.inner_text("#lw-verdict .lvb"), "never «it is X»"
            pg.click("#lw-verdict summary"); v = pg.inner_text("#lw-verdict")
            assert "Evidence" in v and "Proposed level" in v and "Decided level" in v, v
            assert "entropy" in v and "vs" in v and ("✓" in v or "✗" in v), v
            n = pg.evaluate("[LIB.assess([{name:'x',ent:.9,shared:8,dprec:1}],{nScans:1}).proposed, LIB.assess([{name:'x',ent:.9,shared:8,dprec:1}],{nScans:0}).proposed]"); assert n == ["2a", "3a"], n      # one DDA scan is enough
            paths = pg.evaluate("""() => {
                const a = {name:'one',ent:.45,cos:.4,dprec:1,shared:2,nlib:4,explained:.8};
                const b = {...a,ent:.9,shared:8,nlib:10};
                return [[a],[{...a,nlib:10}],[{...b,ent:.65}],[b,{...b,name:'two'}]].map(rows => {
                    const lv = LIB.assess(rows,{nScans:1});
                    return [lv.proposed,lv.why];
                });
            }""")
            assert paths == [["3a","few_peaks"],["5","none"],["3a","provvisorio"],["3a","confirm"]], paths
        step("one headline (badge + best candidate); evidence, proposed and decided level behind «Details»", level)
        def decision():
            lv = pg.evaluate("document.querySelector('#lw-verdict .lvb').textContent.replace('L','')")
            assert lv in ("2a", "3a"), lv
            pg.select_option("#libwhat #lv-dec", "2b"); wait_for_js(pg, "document.querySelector('#lw-verdict .lvb').textContent === 'L2b'")
            assert "Proposed level: L" + lv in pg.inner_text("#lw-verdict").replace("\n", " "), "the proposal stays"
            pg.select_option("#libwhat #lv-dec", "1"); wait_for_js(pg, "document.querySelector('#libwhat #lv-msg').innerText.includes('standard')")
            assert pg.input_value("#libwhat #lv-dec") == "2b"
            pg.select_option("#libwhat #lv-dec", ""); frames(pg, 3)
        step("2b only by the decision of the chemist; 1 refused without a standard", decision)
        def options():
            assert not pg.is_visible("#libwhat [data-thr=entropy_min]")
            pg.click("#lw-opt summary"); assert pg.is_visible("#libwhat [data-thr=entropy_min]") and pg.is_visible("#lw-tol") and pg.is_visible("#lw-libs")
            pg.fill("#libwhat [data-thr=entropy_min]", "0,999"); pg.dispatch_event("#libwhat [data-thr=entropy_min]", "change"); wait_for_js(pg, "(() => { try { return JSON.parse(localStorage.getItem('mzlab.lib.thresholds')).mzlab.entropy_min === 0.999; } catch (e) { return false; } })()")
            wf = pg.evaluate("LIVELLI.exportState()"); assert wf["thresholds"]["entropy_min"] == 0.999 and wf["format"] == "levels/1"
            pg.click("#lw-thr-reset"); wait_for_js(pg, "LIVELLI.thresholds().entropy_min === 0.75")
            pg.keyboard.press("Escape"); frames(pg, 2)
            assert pg.evaluate("document.querySelector('#libwhat').open && !document.querySelector('#lw-opt').open"), "Esc closes the popup, not the window"
        step("«Options…»: tolerances, thresholds (saved, exported, reset) and libraries in one popup; Esc closes it", options)
        def download():
            pg.click("#lw-dl summary")
            with pg.expect_download() as dl: pg.click("#lw-xlsx")
            assert dl.value.suggested_filename.endswith(".xlsx")
            assert not pg.evaluate("document.querySelector('#lw-dl').open")
        step("the download button holds copy and Excel", download)
        def structure():
            pg.locator("#libwhat tr.row[data-k=id]").first.click()
            pg.wait_for_selector("#lw-mol svg", timeout=20000)
            assert pg.locator("#lw-mol svg line, #lw-mol svg path").count() > 5 and pg.get_attribute("#lw-mol", "role") == "img"
        step("the 2D structure of the selected candidate (SMILES of the library entry)", structure)
        def mirror_lines():
            lines = json.loads(pg.get_attribute("#lw-cv", "data-lines")); assert len(lines) >= 4 and all(l[2] == 0 for l in lines), lines
            pg.click("#lw-tab-an"); pg.locator("#libwhat tr.row[data-k=an]").first.click(); wait_for_js(pg, "(() => { const c = document.querySelector('#lw-cv'); if (!c) return false; try { return JSON.parse(c.getAttribute('data-lines')).some(l => l[2] === 1); } catch (e) { return false; } })()")
            assert "Analogo di prova" in pg.inner_text("#libwhat tr.row[data-k=an]")
            ln = json.loads(pg.get_attribute("#lw-cv", "data-lines")); assert any(l[2] == 1 for l in ln), ln
            if not pg.evaluate("document.querySelector('#lw-more').open"): pg.click("#lw-more summary")
            assert "Shared neutral losses" in pg.inner_text("#lw-more")
            n = pg.locator("#lw-more table.lib-pairs tr").count() - 1   # the table lists the pairs behind the score, shifted ones flagged
            assert n >= len(ln) and pg.locator("#lw-more table.lib-pairs th[scope=col]").count() == 6, n
        step("the mirror joins the paired peaks (shifted ones too for an analog) and lists the shared neutral losses", mirror_lines)
        def hovering():
            x = pg.evaluate("""(() => { const c = document.querySelector('#lw-cv'), g = c._mg, b = c.getBoundingClientRect(), p = g.r.pairs[0];
              return {x: b.left + g.X(g.q.mz[p[0]]), y: b.top + g.mid - g.q.it[p[0]] * g.half / 2}; })()""")
            pg.mouse.move(x["x"], x["y"]); wait_for_js(pg, "!document.querySelector('.lw-tip').hidden")
            tip = pg.inner_text(".lw-tip"); assert "m/z" in tip and "paired" in tip, tip
        step("hover on a peak of the mirror: m/z, intensity and its partner with Δ", hovering)
        def strip():
            pg.mouse.move(5, 5); pg.click("#lw-tab-id"); pg.locator("#libwhat tr.row[data-k=id]").first.click()
            wait_for_js(pg, "document.querySelector('#lw-cv')?._mg")
            x = pg.evaluate("""(() => { const c = document.querySelector('#lw-cv'), g = c._mg, b = c.getBoundingClientRect();
              return {x: b.left + g.X(g.q.mz[0]), y: b.top + g.mid - 10}; })()""")
            pg.mouse.move(x["x"], x["y"]); wait_for_js(pg, "document.querySelector('#lw-strip').innerText.includes('exp. m/z')")
            assert pg.locator("#lw-pinbox[hidden]").count() == 1   # hovering reads under the plot and pins nothing
            pg.mouse.click(x["x"], x["y"]); pg.mouse.move(5, 5)
            label = pg.inner_text("#lw-pinbox")
            assert "m/z" in label and pg.locator(".lw-pin:not([hidden])").count() == 1, label   # a pin survives the pointer leaving
            pg.keyboard.press("ArrowRight"); pg.keyboard.press("Escape")
            wait_for_js(pg, "document.querySelector('.lw-pin').hidden && document.querySelector('#lw-pinbox').hidden")
        step("stable strip under the mirror: hover, click pins, arrows step, Escape clears", strip)
        def zoom():
            pg.locator("#libwhat tr.row[data-k=id]").first.click()
            wait_for_js(pg, "document.querySelector('#lw-cv')?._mg")
            box = pg.locator("#lw-cv").bounding_box()
            y = box["y"] + box["height"] * 0.6
            pg.mouse.move(box["x"] + box["width"] * 0.3, y); pg.mouse.down()
            pg.mouse.move(box["x"] + box["width"] * 0.55, y, steps=8); pg.mouse.up()
            wait_for_js(pg, "document.querySelector('#lw-cv')._zoomMz")
            view = pg.evaluate("() => { const g = document.querySelector('#lw-cv')._mg; return [g.lo, g.hi, g.full[0], g.full[1]]; }")
            assert view[0] > view[2] and view[1] < view[3], view   # the drag shows a part of the spectrum
            assert pg.is_visible("#lw-zreset")
            pg.locator("#lw-cv").focus(); pg.keyboard.press("0")
            wait_for_js(pg, "!document.querySelector('#lw-cv')._zoomMz")
            assert not pg.is_visible("#lw-zreset")
        step("zoom of the mirror: drag a band, «Whole spectrum» appears, 0 goes back", zoom)
        def other_row():
            pg.click("#lw-tab-id"); rows = pg.locator("#libwhat tr.row[data-k=id]:not([hidden])"); n = rows.count(); absent = 0
            for i in range(n):
                rows.nth(i).click(); wait_for_js(pg, "!!document.querySelector('#lw-cv')")
                absent += pg.locator(".lw-other").count() == 0
            assert absent <= 1, (absent, n)   # only the best match carries the level without the note
        step("a selected row that is not the best match says the level belongs to the best match", other_row)
        def keyboard():
            pg.click("#lw-tab-id"); pg.locator("#libwhat tr.row[data-k=id]:not([hidden])").first.focus(); pg.keyboard.press("ArrowDown")
            wait_for_js(pg, "document.activeElement.matches('tr.row.sel') && document.activeElement !== document.querySelector('#libwhat tr.row[data-k=id]:not([hidden])')")
            pg.focus("#lw-tab-id"); pg.keyboard.press("ArrowRight"); wait_for_js(pg, "document.querySelector('#lw-tab-an').getAttribute('aria-selected') === 'true'")
            pg.keyboard.press("ArrowLeft")
        step("keyboard: arrows move along the rows and between the tabs", keyboard)
        def attribution():
            pg.locator("#libwhat tr.row[data-k=id]").first.click(); wait_for_js(pg, "document.querySelector('#lw-more').innerText.includes('ACC001')")
            assert "Autore di prova" in pg.inner_text("#lw-more"), pg.inner_text("#lw-more")
        step("authors, accession and license behind «Details»", attribution)
        def axe():
            a = axe_path()
            if not a: print("   axe-core not available: skipped"); return
            pg.add_script_tag(path=a)
            v = pg.evaluate("""() => axe.run(document.querySelector('#libwhat'), {runOnly: {type: 'tag', values: ['wcag2a','wcag2aa','wcag21a','wcag21aa','wcag22aa']}})
              .then(r => r.violations.filter(v => ['serious','critical'].includes(v.impact)).map(v => [v.id, v.nodes.slice(0, 3).map(n => n.target.join(' ')).join(' | ')]))""")
            assert not v, v
        step("axe-core: no serious or critical violation in the window", axe)
        def review():
            pg.evaluate("document.querySelectorAll('#libwhat details[open]').forEach(d => d.open = false)")
            pg.wait_for_selector("#lw-mol svg")
            assert "logP" in pg.inner_text(".lw-properties")
            assert "Scan proposal" in pg.inner_text(".lw-reason") and "∞" not in pg.inner_text(".lw-reason")
            pg.wait_for_selector(".lw-quality canvas", timeout=10000)
            assert pg.locator(".lw-quality canvas").count() == 2
            if os.environ.get("MZLAB_SHOT"):
                pg.screenshot(path="/tmp/match-integrated.png")
            proposal = pg.inner_text("#lw-verdict")
            pg.locator(".lw-tools input[type=search]").fill("not-in-this-library")
            assert not pg.locator("#lw-list tr.row:visible").count()
            assert pg.inner_text("#lw-verdict") == proposal
            pg.get_by_role("button", name="Reset view").click()
            assert pg.locator("#lw-list tr.row:visible").count()
            for note in ["first", "second"]:
                pg.locator("#lw-detail [data-review=open]").click()
                pg.locator("dialog.exdlg[open] textarea").fill(note)
                pg.locator("dialog.exdlg[open]").get_by_role("button", name="Save", exact=True).click()
                pg.wait_for_selector("dialog.exdlg[open]", state="detached")
            pg.get_by_role("button", name="Review history").click()
            try:
                assert pg.locator(".lw-ledger tbody tr").count() == 1
                pg.locator(".lw-ledger select").select_option("all")
                assert pg.locator(".lw-ledger tbody tr").count() == 2
                with pg.expect_download() as download:
                    pg.locator(".lw-ledger").get_by_role("button", name="JSON").click()
                rows = json.loads(download.value.path().read_text())["rows"]
                assert [r["note"] for r in rows] == ["first", "second"] and rows[1]["previous"] == rows[0]["id"]
                assert rows[0]["name"] and rows[0]["proposalSubject"] and rows[0]["entropy"] is not None
            finally:
                pg.locator(".lw-ledger").get_by_role("button", name="Close", exact=True).last.click()
        step("review filters preserve the proposal and only saved annotations enter the revision history", review)
        step("Excel exports either result family and Copy uses the active tab", lambda: export_matrix(pg))
        def shot():
            out = os.environ.get("MZLAB_SHOT")
            if out:
                pg.evaluate("document.querySelectorAll('#libwhat details[open]').forEach(d => d.open = false)"); pg.screenshot(path=out)
            errs = [e for e in r.errs if e[0] in ("pageerror", "console.error")]; assert not errs, errs[:3]
            pg.click("#lw-x"); assert not pg.evaluate("document.querySelector('#libwhat').open")
        step("no page or console error; the window closes", shot)
        def golden_pairs():
            ok = 0
            for kind in ("same", "analog", "chimeric"):
                cs = [c for c in GOLD["cases"] if c["kind"] == kind and c["match_tol0.02"]["pairs"]]
                if kind == "analog": cs = [c for c in cs if c["match_tol0.02"]["n_shifted"] > 0]
                assert cs, kind; c = cs[0]
                got = pg.evaluate("""(c) => { const cv = document.createElement('canvas'); cv.style.width = '900px'; cv.style.height = '320px'; document.body.appendChild(cv);
                  const nz = a => { const m = Math.max(...a); return a.map(v => v / m); };
                  LIB.mirror(cv, {mz: c.a.mz, it: nz(c.a.int), hr: true}, {mz: c.b.mz, it: nz(c.b.int), prec: c.b.prec, name: 'x', shared: c.match['matched'], pairs: c.match.pairs});
                  const out = JSON.parse(cv.dataset.lines); cv.remove(); return out; }""", {"a": c["a"], "b": c["b"], "match": c["match_tol0.02"]})
                assert sorted(map(tuple, got)) == sorted(tuple(x) for x in c["match_tol0.02"]["pairs"]), (c["id"], got[:5])
                ok += 1
            assert ok == 3
        step("3 cases of the golden file of Attributio: the lines of the mirror join exactly those pairs (type 0 and 1)", golden_pairs)
        def cosvis():
            q = {"it": [1, .5, .2], "mz": [100, 200, 300]}
            v = pg.evaluate("(q) => LIB.cosVis({it: q.it}, {mz: q.mz, it: [1, .5, .2], pairs: [[0,0],[1,1],[2,2]]}, 150)", q)
            assert 0 < v < 1 and abs(v - ((.5 * 1) ** 0 and (0.5 + 0.2) / ((1.7) ** .5 * (0.7) ** .5))) < 1e-9, v
            assert pg.evaluate("LIB.cosVis({it:[1]}, {mz:[100], it:[1], pairs:[[0,0]]}, 50)") is None          # nothing cut: no extra proof
        step("cosine on the visible peaks (reference peaks below the scan window are cut), a proof that does not change the level", cosvis)
    r.close()
    with sync_playwright() as p:
        r = Run(port=8982, wd="/tmp/wd_ricms2lr"); pg = r.page(p); pg.set_viewport_size({"width": 1400, "height": 1000})
        pg.set_input_files("#pick", [mz("B_MS2-t15")]); pg.wait_for_selector("text=Load data")
        pg.click("text=Load data"); ready(pg)
        pg.evaluate("setTab('ms2',true)"); wait_for_js(pg, "(() => { const p = E.panels.find(p => p.type === 'spec' && p.level === 2); return !!(p && p._a && p._a.data && p._a.data[0]); })()")
        def lr_none():
            SPEC = "E.panels.find(p => p.type === 'spec' && p.level === 2)"
            assert pg.evaluate(f"LIB.isHr({SPEC})") is False
            c = pg.evaluate(f"(() => {{ const p = {SPEC}; p.el.scrollIntoView({{block:'center'}}); const q = p.cv.getBoundingClientRect(); return {{x: q.left + q.width * 0.5, y: q.top + q.height * 0.3}}; }})()")
            pg.mouse.click(c["x"], c["y"], button="right"); wait_for_js(pg, "!document.querySelector('#ctx').hidden && document.querySelector('#ctx').innerText.trim() !== ''")
            t = pg.inner_text("#ctx"); assert "Identify in libraries" not in t, t
        step("low resolution: the voice «Identify in libraries» does not exist (the program gives no answers)", lr_none)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
sys.exit(1 if any(s != "ok" for _, s in steps) else 0)
