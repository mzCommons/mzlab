"""UV spectrum of the DAD: a double click on the PDA map or on the PDA trace of a SCIEX .wiff opens the UV spectrum (nm, mAU) of that time under the graph, with its
table of the data; a file with only the PDA trace (no optical matrix) answers with a clear message and opens nothing. Synthetic pair (tools/wiff_riferimento.py); the demo FullScan-10min.mzML carries its matrix in the TWC chromatogram."""
# covers: mzlab/web/uv-spettro.js, mzlab/web/uv-azioni.js, mzlab/web/lr-method.js
import base64, re, sys, os, math, tempfile; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from pathlib import Path
import numpy as np
sys.path.insert(0, str(ROOT / "tools")); import wiff_riferimento as wr, dati_sintetici as ds
AXE = axe_path()
RUN = "axe.run(%s, {runOnly: {type: 'tag', values: ['wcag2a','wcag2aa','wcag21a','wcag21aa','wcag22aa']}}).then(r => r.violations.filter(v => ['serious','critical'].includes(v.impact)).map(v => [v.id, v.impact, v.nodes.length]))"
step = steps = Steps()
D = Path(tempfile.mkdtemp(prefix="uv_spettro_"))
w = wr.Writer(); blocks = [("scan", [(100 + k, 50 + k)], 1000.0 * k, 50.0 + k) for k in range(40)]
ts = [0.05 * k for k in range(40)]; rows = [[10 + 400 * math.exp(-((j - 60) / 12) ** 2) * math.exp(-((t - 1.0) / 0.2) ** 2) for j in range(201)] for t in ts]
w.sample(1, blocks, {"Experiment0/ExperimentHeader": wr.header(15, 30.0)}, dad=(ts, 200.0, 1.0, rows)); w.save(D, "uv")
T0 = D / "SOLOTRACCIA_t0.mzML"; ds.full_scan(T0, 0, np.random.default_rng(5))
def uv_row(i, t):
    """An optical spectrum of an mzML: 201 wavelengths from 200 nm, a band at 260 nm that is highest at 10 min."""
    arr = lambda v, term, name: f'<binaryDataArray encodedLength="{4 * ((8 * len(v) + 2) // 3)}"><cvParam cvRef="MS" accession="MS:1000523" name="64-bit float"/><cvParam cvRef="MS" accession="MS:1000576" name="no compression"/><cvParam cvRef="MS" accession="{term}" name="{name}"/><binary>{base64.b64encode(np.asarray(v, "<f8").tobytes()).decode()}</binary></binaryDataArray>'
    y = [10 + 400 * math.exp(-((j - 60) / 12) ** 2) * math.exp(-(t - 10) ** 2) for j in range(201)]
    return (f'<spectrum index="{i}" id="scan={i + 1}" defaultArrayLength="201"><cvParam cvRef="MS" accession="MS:1000804" name="electromagnetic radiation spectrum"/><scanList count="1"><scan><cvParam cvRef="MS" accession="MS:1000016" name="scan start time" value="{t}" unitCvRef="UO" unitAccession="UO:0000031" unitName="minute"/></scan></scanList>'
            f'<binaryDataArrayList count="2">{arr([200 + j for j in range(201)], "MS:1000617", "wavelength array")}{arr(y, "MS:1000515", "intensity array")}</binaryDataArrayList></spectrum>')
# the same run as msconvert writes it: the UV spectra after the scans, no total trace of them
SPECTRA = D / "SPECTRA_t0.mzML"; xml = re.sub(r'<chromatogram [^>]*id="TWC".*?</chromatogram>', "", T0.read_text(), flags=re.S)
SPECTRA.write_text(re.sub(r"<indexList.*?</indexList>|</?indexedmzML[^>]*>|<indexListOffset>.*?</indexListOffset>|<fileChecksum>.*?</fileChecksum>", "", xml, flags=re.S).replace("</spectrumList>", "".join(uv_row(9000 + k, k * 0.1) for k in range(200)) + "</spectrumList>"))
UV = "E.panels.find(q=>q.type==='spec'&&q.uv)"
def dbl(pg, sel_js, rt):
    """double click on the panel `sel_js` (a JS expression) at the time `rt` of its x axis, in the middle of the plot"""
    box = pg.evaluate(f"(()=>{{const p={sel_js},b=p.cv.getBoundingClientRect(),a=p._a;return {{x:b.x+a.X({rt}),y:b.y+M.t+(a.H-M.t-M.b)/2}}}})()")
    pg.mouse.dblclick(box["x"], box["y"])
def bar_of(page, expr, id):
    """The #pbar button `id` of the panel given by the JS expression `expr` on `page` (selects the panel first)."""
    page.evaluate(f"(() => {{ document.querySelectorAll('[data-e2e-pick]').forEach(x => x.removeAttribute('data-e2e-pick')); ({expr}).el.setAttribute('data-e2e-pick', '1'); }})()")
    return bar_loc(page, ".pnl[data-e2e-pick]", id)
r = Run(port=8868, wd="/tmp/wd_uv_spettro")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        pg.set_input_files("#pick", [str(D / "uv.wiff"), str(D / "uv.wiff.scan")])
        pg.click("text=Load data"); ready(pg)
        def map_dbl():
            pg.click("#np-map"); ready(pg); wait_for_js(pg, "E.files[0]._pdaMap === true")
            pg.select_option("body select[data-o=mapKind]", "pda"); ready(pg)
            wait_for_js(pg, "E.panels.find(q=>q.type==='map')._a && E.panels.find(q=>q.type==='map')._a.pda")
            dbl(pg, "E.panels.find(q=>q.type==='map')", 1.0)
            wait_for_js(pg, f"!!({UV} && {UV}._a && {UV}._a.uvd)")
            a = pg.evaluate(f"({{n: {UV}._a.uvd.nm.length, nm0: {UV}._a.uvd.nm[0], rt: {UV}._a.uvd.rt, mx: {UV}._a.uvd.nm[{UV}._a.uvd.y.indexOf(Math.max(...{UV}._a.uvd.y))]}})")
            assert a["n"] == 201 and a["nm0"] == 200 and abs(a["rt"] - 1.0) < 0.06 and abs(a["mx"] - 260) <= 1, a
        step("double click on the PDA map: the UV spectrum of that time, peak at 260 nm", map_dbl)
        def table():
            d = pg.evaluate(f"TDATI_P.data({UV})"); t = pg.evaluate(f"TDATI_P.text({UV})")
            assert d["head"] == ["nm", "Absorbance (mAU)"] and len(d["rows"]) > 50, d["head"]
            assert "UV" in t and "m/z" not in t, t
        step("the table of the data has nm and mAU; the description speaks of the UV spectrum", table)
        def uv_lens():
            b = pg.evaluate(f"(()=>{{const p={UV};p.el.scrollIntoView({{block:'center',behavior:'instant'}});const c=p.cv.getBoundingClientRect(),a=p._a;return {{x:c.x+a.X(260),y:c.y+M.t+(a.H-M.t-M.b)/2}}}})()")
            pg.mouse.move(b["x"] - 30, b["y"]); pg.mouse.move(b["x"], b["y"], steps=3)
            pg.wait_for_function("!!document.querySelector('.pnl .xl:not([hidden])')", timeout=5000)
            t = pg.evaluate(f"XICLENS.trace({UV})"); assert t and len(t["rt"]) == 40, t and len(t["rt"])
            assert abs(t["rt"][t["y"].index(max(t["y"]))] - 1.0) < 0.06, "the peak of the 260 nm band is at 1.0 min"
            pg.mouse.move(b["x"], b["y"] - 400); pg.wait_for_function("!document.querySelector('.pnl .xl:not([hidden])')", timeout=5000)
        step("UV spectrum: passing over 260 nm shows the lens with the chromatogram of the band, which peaks at 1.0 min; it goes away after", uv_lens)
        def uv_lens_button():
            assert pg.evaluate(f"!!{UV}.el.querySelector('.hd [data-a=xicp]')"), "the lens button is in the header of a UV spectrum"
            assert pg.evaluate(f"!{UV}.el.querySelector('.hd [data-a=xicf]')"), "no whole-run button on a UV spectrum"
            pg.evaluate(f"{UV}.el.querySelector('.hd [data-a=xicp]').click()"); wait_for_js(pg, "UIP.uvLens === false")
            assert pg.evaluate(f"{UV}.el.querySelector('.hd [data-a=xicp]').getAttribute('aria-pressed')") == "false"
            pg.evaluate(f"{UV}.el.querySelector('.hd [data-a=xicp]').click()"); wait_for_js(pg, "UIP.uvLens === true")
        step("UV spectrum: the lens button of the header switches the chromatogram lens (no whole-run button)", uv_lens_button)
        LBU = f"({UV}._a.lbls || []).filter(l => l.etpk)"
        def uv_labels():
            wait_for_js(pg, f"{LBU}.length >= 1")
            t = pg.evaluate(f"{LBU}.map(l => l.text)"); assert t == ["260 nm"], t
            b = pg.evaluate(f"{LBU}.map(l => [l.x, l.y, l.w, l.h])")[0]; cv = pg.evaluate(f"{UV}.cv.getBoundingClientRect().width")
            assert b[0] >= 0 and b[0] + b[2] <= cv and b[1] >= 0, b
        step("UV spectrum: the absorbance maximum is labelled with its wavelength (260 nm), inside the plot", uv_labels)
        def uv_labels_zoom():
            pg.evaluate(f"{UV}.zoom=[300,400]"); pg.evaluate(f"drawSoon({UV})"); frames(pg, 3)
            assert pg.evaluate(f"{LBU}.length") == 0, "the label of a maximum out of view stays"
            pg.evaluate(f"{UV}.zoom=null"); pg.evaluate(f"drawSoon({UV})"); wait_for_js(pg, f"{LBU}.length >= 1")
        step("the wavelength labels follow the zoom", uv_labels_zoom)
        def uv_labels_off():
            pg.evaluate(f"COMMANDS.run('spec.display', {UV}, () => {{ {UV}.etpk = false }}); drawSoon({UV})"); frames(pg, 3)
            assert pg.evaluate(f"{LBU}.length") == 0
            pg.evaluate(f"COMMANDS.run('spec.display', {UV}, () => {{ {UV}.etpk = true }}); drawSoon({UV})"); wait_for_js(pg, f"{LBU}.length >= 1")
        step("the wavelength labels can be hidden and shown again", uv_labels_off)
        def header_rt():
            t = pg.evaluate(f"{UV}.el.querySelector('.rtl').textContent"); assert __import__('re').fullmatch(r"(held at )?\d+\.\d\d min", t.strip()), t
        step("the header of the UV spectrum says the RT it comes from", header_rt)
        def sheet():
            s = pg.evaluate(f"plotSheets({UV})")
            assert s and s[0]["head"][0] == "nm" and s[0]["head"][1] == "Absorbance (mAU)" and len(s[0]["rows"]) == 201, s and s[0]["head"]
        step("the export has the nm and mAU columns", sheet)
        def zoom_keys():
            pg.evaluate(f"{UV}.cv.focus()"); pg.keyboard.press("+"); frames(pg, 3)
            z = pg.evaluate(f"{UV}.zoom"); assert z and z[1] - z[0] < 200, z
        step("the keyboard zoom works on the UV spectrum", zoom_keys)
        def chrom_dbl():
            n0 = pg.evaluate("E.panels.filter(q=>q.uv).length")
            pick_kind(pg, "pda")
            ready(pg); wait_for_js(pg, "E.panels.find(q=>q.type==='chrom')._a && E.panels.find(q=>q.type==='chrom').kind==='pda'")
            dbl(pg, "E.panels.find(q=>q.type==='chrom')", 0.5)
            wait_for_js(pg, f"E.panels.filter(q=>q.uv&&q._a).length === {n0 + 1}")
            rt = pg.evaluate("(()=>{const c=E.panels.find(q=>q.type==='chrom'); return E.panels.find(q=>q.uv&&q.src===c.id)._a.uvd.rt})()"); assert abs(rt - 0.5) < 0.06, rt
        step("double click on the PDA trace: the UV spectrum of that time", chrom_dbl)
        def live_uv():
            c = "E.panels.find(q=>q.type==='chrom'&&q.kind==='pda')"; u = f"E.panels.filter(q=>q.uv&&q.src==={c}.id).pop()"
            wait_for_js(pg, f"!!({u}._a && {u}.link === {c}.id)")
            assert pg.evaluate(f"{u}.link === {c}.id") and pg.evaluate(f"{c}.cur != null"), "linked and the vertical line is drawn"
            fol = pg.evaluate(f"(()=>{{const b={u}.el.querySelector('.fol'); return b && b.offsetParent ? (b.querySelector('svg.plk') ? 'link' : b.textContent) : null}})()"); assert fol == "link", fol
            lg = pg.evaluate(f"{u}.leg.textContent"); assert " \u00b7 RT " in lg, lg
            assert pg.evaluate(f"{u}.el.querySelector('.rtl').getAttribute('aria-live')") == "polite"
            assert pg.evaluate(f"{u}.el.querySelector('.rtl').textContent") == "%.2f min" % pg.evaluate(f"{u}._a.uvd.rt"), "rtl"
            pg.evaluate("(()=>{window.__n=0; if(!window.__f){window.__f=window.fetch; window.fetch=function(u,...a){ if(/api\\/(uvspec|map)/.test(String(u))) window.__n++; return window.__f.call(this,u,...a)}}})()")
            for rt in (1.0, 1.5):
                pg.evaluate(f"(()=>{{const c={c}; c.cur={rt}; pushLinked(c,{rt},{rt},0,true)}})()")
                wait_for_js(pg, f"Math.abs({u}._a.uvd.rt - {rt}) < 0.06")
                assert pg.evaluate(f"{u}.el.querySelector('.rtl').textContent") == "%.2f min" % pg.evaluate(f"{u}._a.uvd.rt")
                assert ("RT %.2f" % pg.evaluate(f"{u}._a.uvd.rt")) in pg.evaluate(f"{u}.leg.textContent")
                tx = pg.evaluate(f"TDATI_P.text({u})"); assert ("RT %.2f" % pg.evaluate(f"{u}._a.uvd.rt")) in tx, tx
            assert pg.evaluate("window.__n") == 0, "no uvspec/map request while the line moves"
            pg.evaluate(f"spLinkFreeze({u})"); frames(pg, 2)
            assert pg.evaluate(f"{u}.link") is None and pg.evaluate(f"{u}.el.querySelector('.rtl').textContent").startswith("held at ")
            pg.evaluate(f"(()=>{{const c={c}; c.cur=0.5; pushLinked(c,0.5,0.5,0,true)}})()"); frames(pg, 3)
            assert abs(pg.evaluate(f"{u}._a.uvd.rt") - 1.5) < 0.06, "frozen: the UV spectrum does not follow"
            pg.evaluate(f"spLinkFollow({u}, {c})"); wait_for_js(pg, f"{u}.link === {c}.id && Math.abs({u}._a.uvd.rt - 0.5) < 0.06")
        step("UV spectrum from the PDA trace: linked, follows the line without requests, freezes and follows again", live_uv)
        def fol_once():
            c = "E.panels.find(q=>q.type==='chrom'&&q.kind==='pda')"; u = f"E.panels.filter(q=>q.uv&&q.src==={c}.id).pop()"
            for i in range(5):
                rt = 0.4 + 0.2 * i
                pg.evaluate(f"(()=>{{const c={c}; c.cur={rt}; pushLinked(c,{rt},{rt},0,true)}})()"); wait_for_js(pg, f"Math.abs({u}._a.uvd.rt - {rt}) < 0.06")
            pg.evaluate(f"spLinkFreeze({u})"); frames(pg, 2); pg.evaluate(f"spLinkFollow({u}, {c})"); frames(pg, 3)
            pg.evaluate(f"(()=>{{ctl({u}); ctl({u}); ctl({u})}})()"); frames(pg, 3)          # every redraw of the controls (new file, tab, level)
            assert pg.evaluate(f"{u}.el.querySelectorAll('.fol').length") == 1, "one «Follows» button, the pair tag in the header"
            assert bar_of(pg, u, "xicb").is_hidden() and bar_of(pg, u, "xicl").is_hidden(), "no XIC button on a UV spectrum"
        step("UV spectrum: exactly one «Follows» button after the line moves and the source changes, and no XIC button", fol_once)
        def wl_panel():
            c = "E.panels.find(q=>q.type==='chrom')"
            assert bar_of(pg, c, "xic").text_content() == "XWC"
            bar_of(pg, c, "xic").click()
            wait_for_js(pg, "E.panels.filter(q=>q.type==='chrom').length === 2 && E.panels.filter(q=>q.type==='chrom')[1]._a")
            w = "E.panels.filter(q=>q.type==='chrom')[1]"
            assert pg.evaluate(f"[{w}.kind, {w}.mz0, {w}.mz1]") == ["pda", 258, 262]      # the band the engine proposes: λmax of the synthetic peak (260 nm), 4 nm
            assert pg.evaluate(f"{w}.el.querySelectorAll('input[data-o=mz0], input[data-o=mz1]').length") == 2
            assert pg.evaluate(f"{w}.el.querySelector('[data-o=kind] .can-bt').textContent") == "XWC 258–262 nm"      # the button names the band, not the total trace
            pg.evaluate(f"(()=>{{const i={w}.el.querySelector('input[data-o=mz0]'); i.value='256'; i.dispatchEvent(new Event('change',{{bubbles:true}}))}})()")
            wait_for_js(pg, f"{w}.mz0 === 256 && {w}._a")
            got = pg.evaluate("fetch('api/chrom?k=0&kind=pda&level=1&mz0=255&mz1=265').then(r=>r.json()).then(j=>({max: Math.max(...j.y), nm0: j.nm0, nm1: j.nm1}))")
            want = max(sum(r[j] for j in range(55, 66)) / 11 for r in rows)      # the mean of the 255-265 nm channels of the synthetic matrix at its apex
            assert (got["nm0"], got["nm1"]) == (255, 265) and abs(got["max"] - want) < 0.01 * want, (got, want)
        step("DAD trace: the button is XWC; it opens the proposed band, with an nm range that can be edited", wl_panel)
        def wl_menu():
            ids = pg.evaluate("(()=>{const c=E.panels.find(q=>q.type==='chrom'); return AZIONI.forContext({view:'chrom', p:c, k:0, x:0.5}).map(a=>a.id)})()")
            assert "chrom.wl" in ids and "chrom.xic" not in ids, ids
        step("the right-click menu of a PDA trace offers λ and not XIC", wl_menu)
        def n_wl(): return pg.evaluate("E.panels.filter(q=>q.type==='chrom'&&q.kind==='pda').length")
        def menu_click(action):
            pg.evaluate(f"(()=>{{const d=document.querySelector('#ctx [data-azione=\"{action}\"]'); if(!d) throw new Error('no menu entry {action}'); d.click()}})()")
        def wl_from_map():
            n0 = n_wl()
            m = "E.panels.find(q=>q.type==='map')"
            pg.evaluate(f"(()=>{{const p={m};p.zoom=null;p.cv.scrollIntoView({{block:'center'}})}})()"); frames(pg, 3)
            wait_still(pg, ".pnl:last-of-type")       # the panel opened by the step before slides the ones under it down
            at = lambda: pg.evaluate(f"(()=>{{const p={m},b=p.cv.getBoundingClientRect(),a=p._a;return {{x:b.x+a.X(0.5),y:b.y+a.Y(260),t:b.y}}}})()")
            box = at(); pg.mouse.move(box["x"], box["y"]); frames(pg, 3); box = at()       # the hover can move the layout: measure again
            pg.mouse.click(box["x"], box["y"], button="right")
            wait_for_js(pg, "!!document.querySelector('#ctx [data-azione=mapxic]')")
            want = pg.evaluate(f"{m}._a.mzAt({box['y'] - box['t']})")
            menu_click("mapxic")
            wait_for_js(pg, f"E.panels.filter(q=>q.type==='chrom'&&q.kind==='pda').length === {n0 + 1}")
            w = pg.evaluate("(()=>{const c=E.panels.filter(q=>q.type==='chrom'&&q.kind==='pda').pop(); return [c.mz0, c.mz1]})()")
            assert abs(w[0] - want) < 10 and w[0] == w[1] and 200 <= w[0] <= 400, (w, want)
        step("right click on the PDA map, λ: a trace at the wavelength under the pointer", wl_from_map)
        def wl_from_uv():
            n0 = n_wl()
            pg.evaluate(f"({UV}).zoom=null"); frames(pg, 2)
            box = pg.evaluate(f"(()=>{{const p={UV};p.el.scrollIntoView({{block:'center',behavior:'instant'}});const b=p.cv.getBoundingClientRect(),a=p._a;return {{x:b.x+a.X(255),y:b.y+M.t+(a.H-M.t-M.b)/2}}}})()")
            pg.mouse.click(box["x"], box["y"], button="right")
            wait_for_js(pg, "!!document.querySelector('#ctx [data-azione=\"uv.wlAt\"]')")
            ids = pg.evaluate("[...document.querySelectorAll('#ctx [data-azione]')].map(d=>d.dataset.azione)")
            # without a zoom there is no visible range to trace: «X» (uv.wlView) is not offered here, the zoomed case is the next steps; no XIC either way
            assert "uv.wlAt" in ids and "uv.wlView" not in ids and "spec.xic" not in ids, ids
            menu_click("uv.wlAt")
            wait_for_js(pg, f"E.panels.filter(q=>q.type==='chrom'&&q.kind==='pda').length === {n0 + 1}")
            w = pg.evaluate("(()=>{const c=E.panels.filter(q=>q.type==='chrom'&&q.kind==='pda').pop(); return [c.mz0, c.mz1]})()"); assert w[0] == w[1] and abs(w[0] - 255) < 3, w
        step("UV spectrum, right-click menu: λ at the pointer and no XIC", wl_from_uv)
        def wl_range():
            n0 = n_wl()
            pg.evaluate(f"({UV}).cv.focus()"); pg.keyboard.press("+"); frames(pg, 3)
            lo, hi = pg.evaluate(f"[{UV}._a.x0, {UV}._a.x1]"); assert hi - lo < 200, (lo, hi)
            pg.keyboard.press("x")
            wait_for_js(pg, f"E.panels.filter(q=>q.type==='chrom'&&q.kind==='pda').length === {n0 + 1}")
            w = pg.evaluate("(()=>{const c=E.panels.filter(q=>q.type==='chrom'&&q.kind==='pda').pop(); return [c.mz0, c.mz1]})()")
            assert abs(w[0] - lo) < 0.06 and abs(w[1] - hi) < 0.06, (w, lo, hi)
        step("UV spectrum: zoom with the keys, then X traces the visible nm range (no dragging)", wl_range)
        def undo_wl():
            WL = "E.panels.filter(q=>q.type==='chrom'&&q.kind==='pda')"
            n0 = pg.evaluate(f"{WL}.length")
            pg.evaluate(f"({UV}).cv.focus()"); pg.keyboard.press("Escape")
            pg.evaluate(f"({UV}).zoom=[230,300]"); pg.evaluate(f"draw({UV})"); frames(pg, 3)
            pg.keyboard.press("x"); wait_for_js(pg, f"{WL}.length === {n0 + 1}")
            pg.keyboard.press("Control+z"); wait_for_js(pg, f"{WL}.length === {n0}")      # the opened trace is one undo step
            pg.keyboard.press("Control+y"); wait_for_js(pg, f"{WL}.length === {n0 + 1}")
            assert pg.evaluate(f"{WL}.pop().mz0") == 230
            w = f"{WL}[{n0}]"
            pg.evaluate(f"(()=>{{const i={w}.el.querySelector('input[data-o=mz0]'); i.value='240'; i.dispatchEvent(new Event('change',{{bubbles:true}}))}})()")
            wait_for_js(pg, f"{w}.mz0 === 240")
            pg.evaluate(f"{w}.cv.focus()"); pg.keyboard.press("Control+z"); wait_for_js(pg, f"{w}.mz0 === 230")      # the nm range is undone
        step("lambda trace: opening it and changing its nm range can be undone and redone", undo_wl)
        def undo_uv():
            n0 = pg.evaluate("E.panels.filter(q=>q.uv).length")
            pg.evaluate("(()=>{const c=E.panels.find(q=>q.type==='chrom'&&q.kind==='pda');c.cv.focus()})()")
            dbl(pg, "E.panels.find(q=>q.type==='chrom'&&q.kind==='pda')", 0.7)
            wait_for_js(pg, f"E.panels.filter(q=>q.uv&&q._a).length === {n0 + 1}")
            pg.keyboard.press("Control+z"); wait_for_js(pg, f"E.panels.filter(q=>q.uv).length === {n0}")
            pg.keyboard.press("Control+y"); wait_for_js(pg, f"E.panels.filter(q=>q.uv).length === {n0 + 1}")
        step("UV spectrum: opening it can be undone and redone", undo_uv)
        def axe():
            if not AXE: steps.append(("axe-core not available (SKIP)", "ok")); return
            pg.add_script_tag(path=AXE)
            v = pg.evaluate(RUN % "'#dpanels'"); assert not v, v
        step("axe-core: no serious or critical violation with the UV spectrum open", axe)
        pg.close()
        pg = r.page(p)
        stage(pg, [T0]); pg.click("text=Load data"); ready(pg)
        def no_matrix():
            assert pg.evaluate("E.files[0].pda") is True
            pick_kind(pg, "pda"); ready(pg)
            wait_for_js(pg, "E.panels.find(q=>q.type==='chrom')._a && E.panels.find(q=>q.type==='chrom').kind==='pda'")
            dbl(pg, "E.panels.find(q=>q.type==='chrom')", 10)
            wait_for_js(pg, "/DAD/.test(document.body.innerText)")
            assert pg.evaluate("E.panels.filter(q=>q.uv).length") == 0
            wait_for_js(pg, "E.panels.find(q=>q.type==='chrom')._xwHas === false")
            assert bar_of(pg, "E.panels.find(q=>q.type==='chrom')", "xic").is_hidden(), "a TWC-only file has no XWC button"
            assert pg.evaluate("E.panels.filter(q=>q.type==='chrom').length") == 1
        step("a file with only the PDA trace: a clear message, no XWC button, no panel", no_matrix)
        pg.close()
        pg = r.page(p)
        stage(pg, [SPECTRA]); pg.click("text=Load data"); ready(pg)
        def spectra_only():
            assert pg.evaluate("E.files[0].pda") is True
            pick_kind(pg, "pda"); ready(pg); c = "E.panels.find(q=>q.type==='chrom')"
            wait_for_js(pg, f"{c}._a && {c}.kind==='pda'")
            top = pg.evaluate("fetch('api/chrom?k=0&kind=pda').then(r=>r.json()).then(j=>[j.rt.length, j.rt[j.y.indexOf(Math.max(...j.y))]])")
            assert top == [200, 10], top
            dbl(pg, c, 10); wait_for_js(pg, f"!!({UV} && {UV}._a && {UV}._a.uvd)")
            mx = pg.evaluate(f"{UV}._a.uvd.nm[{UV}._a.uvd.y.indexOf(Math.max(...{UV}._a.uvd.y))]"); assert mx == 260, mx
        step("a file with UV spectra and no total trace of them: the trace is their sum, a double click opens the UV spectrum", spectra_only)
        pg.close()
        pg = r.page(p)
        stage(pg, [ROOT / "mzlab" / "web" / "esempi" / "FullScan-10min.mzML"]); pg.click("text=Load data"); ready(pg)
        CH = "E.panels.find(q=>q.type==='chrom')"
        UVS = "E.panels.filter(q=>q.uv&&q._a)"
        def demo_uv_at(rt, nm):
            dbl(pg, CH, rt)
            AT = f"{UVS}.filter(q=>Math.abs(q._a.uvd.rt - {rt}) < 0.15)"      # a new spectrum goes under the graph, above the older ones: pick the one of this time, not the last
            wait_for_js(pg, f"{AT}.length > 0")
            a = pg.evaluate(f"(()=>{{const u={AT}[0]._a.uvd; return {{n: u.nm.length, nm0: u.nm[0], nm1: u.nm[u.nm.length-1], rt: u.rt, mx: u.nm[u.y.indexOf(Math.max(...u.y))]}}}})()")
            assert a["n"] == 201 and a["nm0"] == 200 and a["nm1"] == 400 and abs(a["rt"] - rt) < 0.1 and abs(a["mx"] - nm) <= 4, a
        def demo_open():
            pick_kind(pg, "pda"); ready(pg)
            wait_for_js(pg, f"{CH}._a && {CH}.kind==='pda'")
            demo_uv_at(14.30, 224)
        step("FullScan-10min demo: double click on the PDA trace at 14.30 min opens the UV spectrum, maximum near 224 nm", demo_open)
        step("FullScan-10min demo: at 7.07 min the UV spectrum has its maximum near 248 nm", lambda: demo_uv_at(7.07, 248))
        def demo_wl():
            n0 = pg.evaluate("E.panels.filter(q=>q.type==='chrom'&&q.kind==='pda').length")
            UV1 = f"{UVS}.pop()"
            pg.evaluate(f"(()=>{{const u={UV1};u.zoom=[244,252];draw(u);u.cv.focus()}})()"); frames(pg, 3)
            pg.keyboard.press("x")
            wait_for_js(pg, f"E.panels.filter(q=>q.type==='chrom'&&q.kind==='pda').length === {n0 + 1}")
            w = pg.evaluate("(()=>{const c=E.panels.filter(q=>q.type==='chrom'&&q.kind==='pda').pop(); return [c.mz0, c.mz1]})()")
            assert abs(w[0] - 244) < 0.06 and abs(w[1] - 252) < 0.06, w
            wait_for_js(pg, "E.panels.filter(q=>q.type==='chrom'&&q.kind==='pda').pop()._a")
        step("FullScan-10min demo: the trace at 248 +/- 4 nm is created without errors", demo_wl)
        pg.close()
        pg = r.page(p)
        pg.set_input_files("#pick", str(ROOT / "mzlab" / "web" / "esempi" / "HRMS-10min.mzML"))
        pg.click("text=Load data"); ready(pg)
        def no_ms_filter():
            C = "E.panels.find(q=>q.type==='chrom')"
            wait_for_js(pg, f"!!{C}.el.querySelector('[data-bf=filt]')")      # the high-resolution header: the TIC has the filter of the scan types
            pg.evaluate(f"(()=>{{E.files.forEach(f=>f.pda=true); const p={C}; p.kind='pda'; p.mz0=258; p.mz1=262; ctl(p)}})()"); frames(pg, 3)
            assert not pg.evaluate(f"!!{C}.el.querySelector('[data-bf=filt]')") and pg.evaluate(f"!!{C}.el.querySelector('[data-bf=pin]')")
            assert pg.evaluate("[BANCO.eligible({type:'spec', uv:true}), BANCO.eligible({type:'spec'})]") == [False, True]
        step("high resolution: a UV trace or a UV spectrum has no filter of the MS scan types", no_ms_filter)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
r.report()
