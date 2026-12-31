# e2e6: default view (TIC on top, spectrum at the apex), collapsible file list, white PNG, formula+mass labels in Disegno
# covers: mzlab/web/tavola-periodica.js, mzlab/web/draw.js, mzlab/web/tables.js, mzlab/web/elements.js, mzlab/web/xlsx.js
import os, sys, json; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
step = steps = Steps()
r = Run(port=8816, wd="/tmp/wd6")
KQ = "document.getElementById('kframe').contentWindow.ketcher"
SELALL = "(()=>{const k=%s;k.editor.selection({atoms:[...k.editor.struct().atoms.keys()]})})()" % KQ
LBL = "[...document.getElementById('kframe').contentWindow.ketcher.editor.render.paper.canvas.querySelectorAll('#mzlab-labels text')].map(t=>t.textContent)"
try:
    with sync_playwright() as p:
        pg = r.page(p)
        pg.set_input_files("#pick", [mz(f) for f in FILES])
        pg.click("text=Load data"); ready(pg)
        pg.screenshot(path=SH + "60_default.png")
        def shown(sel): pg.wait_for_selector(sel, state="visible")
        def gone(sel): pg.wait_for_selector(sel, state="hidden")
        def lbl(want, sort=False):
            """Wait until the labels under the molecules read `want` (the molecule is drawn and labelled in the background)."""
            wait_for_js(pg, f"(l => JSON.stringify({'l.sort()' if sort else 'l'}) === {json.dumps(json.dumps(sorted(want) if sort else want, separators=(',', ':'), ensure_ascii=False))})({LBL})")
        def lbl_any(cond): wait_for_js(pg, f"{LBL}.some(x => {cond})")
        def hole(): wait_for_js(pg, "document.querySelector('#ctx') && !document.getElementById('ctx').hidden")
        def layout():
            P = pg.evaluate("E.panels.map(p=>({t:p.type,x:p.x,y:p.y,w:p.w,full:p.full,r0:p.r0,k:p.k,cur:p.cur}))"); W = pg.evaluate("Q('#dpanels').clientWidth")
            assert P[0]["t"] == "chrom" and P[1]["t"] == "spec", P
            assert P[0]["w"] == W and P[1]["w"] == W and P[1]["y"] > P[0]["y"], (P, W)
            assert P[1]["r0"] is not None and abs(P[1]["r0"] - P[0]["cur"]) < 0.05, P
            assert 13.5 < P[0]["cur"] < 15, P   # flufenacet apex ~14.3 min
            assert pg.evaluate("E.panels[0]._a.sr.every(s=>E.files[s.k].kind!=='mrm')"), "MRM TIC in the chromatogram"
        step("TIC on top, spectrum below at the apex, full width", layout)
        def helpq():
            assert pg.locator(".hq:visible").count() == 1, "only the general (i) is left"
            pg.locator('button.hq[data-help=header]').click(); shown("#helppop")
            tx = pg.inner_text("#helppop"); assert pg.is_visible("#helppop") and "free, open-source tool for mass spectrometry data" in tx, tx[:200]
            pg.screenshot(path=SH + "71_help.png")
            pg.keyboard.press("Escape"); gone("#helppop"); assert not pg.is_visible("#helppop")
            tt = pg.evaluate("document.querySelector('.pnl.chrom .ttl').title"); assert pg.evaluate("I18N.t('panel.rename.hint')") in tt and "F2" in tt, tt
        step("only the general (i) is left: it opens the info box; panel titles carry the short explanation", helpq)
        def xlsxexcel():
            open_kind(pg, "mrm"); ready(pg)
            with pg.expect_download() as d: dlmenu(pg, ".pnl.mrm", "xlsx")
            f = d.value; assert f.suggested_filename.endswith(".xlsx"), f.suggested_filename
            rows = xlsx_rows(f.path()); head = [c[1] for c in rows[0] if c]
            print("XLSX:", f.suggested_filename, head[:2], rows[1][:2])
            assert any("RT (min)" in h for h in head) and any("Intensity (cps)" in h for h in head), head
            assert all(c[0] == "n" for c in rows[1][:2] if c), rows[1][:2]                    # real numbers, not text
            assert 0 <= rows[1][0][1] < 40 and rows[5][0][1] > rows[1][0][1], (rows[1][0], rows[5][0])
            wb = xlsx_openpyxl(f.path())
            if wb: assert isinstance(wb.active.cell(2, 1).value, (int, float)) and wb.active.cell(1, 1).font.b
        step("plot Excel (.xlsx: numeric cells, units in headers)", lambda: (xlsxexcel(), pg.evaluate("setTab('full')"), ready(pg)))
        def fold():
            if pg.is_visible("#dfiles"): close_side(pg); gone("#dfiles"); wait_for_js(pg, "E.panels.filter(p=>p.full).every(p=>Math.abs(p.w - Q('#dpanels').clientWidth) <= 2)")      # open at first start
            w0 = pg.evaluate("E.panels[0].w"); drawer(pg); shown("#dfiles"); wait_for_js(pg, f"E.panels[0].w < {w0} - 150")
            w1 = pg.evaluate("E.panels[0].w"); assert w1 < w0 - 150 and pg.is_visible("#dfiles"), (w0, w1)         # pinned next to the charts: they narrow
            pg.screenshot(path=SH + "61_folded.png")
            close_side(pg); gone("#dfiles"); wait_for_js(pg, f"E.panels[0].w === {w0}"); assert pg.evaluate("E.panels[0].w") == w0 and not pg.is_visible("#dfiles")
        step("pinned file list narrows the panels, closing it widens them", fold)
        def png():
            with pg.expect_download() as d: dlmenu(pg, ".pnl.chrom", "png")
            path = "/tmp/wd6_chrom.png"; d.value.save_as(path)
            px = pg.evaluate("""async p=>{const i=new Image();i.src=p;await i.decode();const c=document.createElement('canvas');c.width=i.width;c.height=i.height;const g=c.getContext('2d');g.drawImage(i,0,0);return [...g.getImageData(2,2,1,1).data]}""",
                             "data:image/png;base64," + __import__("base64").b64encode(open(path, "rb").read()).decode())
            assert px == [255, 255, 255, 255], px
        step("PNG of a plot has a white background", png)
        def restore():
            drawer(pg); shown("#dfiles"); pg.reload(); ready(pg)
            assert pg.is_visible("#dfiles") and pg.evaluate("BARRA.open && BARRA.curTab === 'file'"); close_side(pg); gone("#dfiles")
        step("open file list is restored after reload", restore)
        def periodic():
            pg.click("#np-pt"); wait_for_js(pg, "document.querySelectorAll('.pt-c').length === 118")
            assert pg.locator(".pt-c").count() == 118
            pg.hover('.pt-c[data-s="Cl"]'); wait_for_js(pg, "['Chlorine', '34.96885', '75.76', '24.24'].every(s => document.querySelector('#pt-info').innerText.includes(s))")
            t = pg.inner_text("#pt-info"); assert "Chlorine" in t and "34.96885" in t and "75.76" in t and "24.24" in t, t
            pg.click('.pt-c[data-s="Br"]'); pg.hover('.pt-c[data-s="C"]'); wait_for_js(pg, "document.querySelector('#pt-info').innerText.includes('Bromine')")
            assert "Bromine" in pg.inner_text("#pt-info"), "click should pin the element"
            pg.screenshot(path=SH + "65_periodic.png")
        step("periodic table: hover shows masses and isotopes, click pins", periodic)
        def adducts():
            pg.click("#refx"); wait_for_js(pg, "!document.querySelector('#refdlg').open")      # the periodic table is a modal dialog: close it before the calculator
            pg.evaluate("QQQRef.open('ad')"); wait_for_js(pg, "BARRA.curTab === 'addloss' && !!document.querySelector('#calcin').offsetParent"); pg.fill("#calcin", "C14H13F4N3O2S"); wait_for_js(pg, "document.querySelector('#sb-panel-adducts').innerText.includes('386')")
            t = pg.inner_text("#sb-panel-adducts"); assert "364" in t and "386" in t, t[:400]   # flufenacet [M+H]+ and [M+Na]+ in the Adducts tab under the calculator
            pg.screenshot(path=SH + "66_adducts.png")      # docked in the sidebar: no close button
            pg.evaluate("QQQRef.open('ls')"); wait_for_js(pg, "!!document.querySelector('#nl-list .nlr[data-f=g42]')"); m = pg.evaluate("Object.fromEntries([...document.querySelectorAll('#nl-list .nlr')].map(r=>[r.dataset.f,r.querySelector('.nlm').textContent]))"); assert m.get("H2O") == "18" and m.get("g42") == "42", m
            if pg.evaluate("Q('#refdlg').open"): pg.click("#refx")      # the tables are docked in the sidebar; a dialog is closed only if one is open
        step("adducts and neutral losses tables", adducts); print(steps[-2:])
        if pg.evaluate("Q(\"#refdlg\").open"): pg.evaluate("Q(\"#refdlg\").close()")
        def isotopes():
            pg.click("#np-pt"); wait_for_js(pg, "document.querySelector('#reftitle') && document.querySelector('#reftitle').innerText.trim() === 'Periodic table'")
            assert pg.locator("#reftabs").count() == 0 and pg.inner_text("#reftitle").strip() == "Periodic table", "no tab bar: only the title"
            # periodic table keeps the same size whatever element is shown
            hs = []
            for el in ["F", "Sn", "C", "Hg"]:
                pg.hover(f'.pt-c[data-s="{el}"]'); frames(pg, 2); hs.append(pg.evaluate("Q('.pt').getBoundingClientRect().height"))
            assert max(hs) - min(hs) < 1, hs
            pg.click("#refx")
        step("no Isotopes tab; fixed-size periodic table", isotopes)
        def overlay():
            sp = pg.evaluate("E.panels.findIndex(p=>p.type==='spec')")
            pg.evaluate(f"(()=>{{const p=E.panels[{sp}];p.iso={{formula:'C14H13F4N3O2S',ad:'[M+H]+'}};p.zoom=[360,372];draw(p)}})()"); wait_for_js(pg, "(l => l.includes('theoretical') && l.includes('score'))([...document.querySelectorAll('.pnl.spec .leg2')].map(e=>e.textContent).join(' '))")
            leg = pg.evaluate("[...document.querySelectorAll('.pnl.spec .leg2')].map(e=>e.textContent).join(' ')"); print("ISO LEG:", leg.replace("\n", " | "))
            assert "theoretical" in leg and "score" in leg and " Da" in leg, leg      # the mass difference of M is written, the pattern is not moved onto the peak
            pg.screenshot(path=SH + "70_iso_overlay.png")
            pg.evaluate(f"(()=>{{const p=E.panels[{sp}];p.iso=null;draw(p)}})()")
        step("isotope overlay on the spectrum, with its score and the mass difference of M", overlay)
        pg.click("#nav button[data-v=draw]"); pg.wait_for_function("window.TPDraw && TPDraw.ready()", timeout=60000)
        def labels():
            open_labels(pg); pg.select_option("#lb-dec", "nominal")
            pg.evaluate(KQ + ".setMolecule('CC(=O)Nc1ccc(O)cc1')"); lbl(["C8H9NO2", "nominal mass 151"])
            t = pg.evaluate(LBL); assert t == ["C8H9NO2", "nominal mass 151"], t            # one text per line: formula, then mass
            open_labels(pg); pg.select_option("#lb-dec", "4"); lbl(["C8H9NO2", "exact mass 151.0633"])
            assert pg.evaluate(LBL) == ["C8H9NO2", "exact mass 151.0633"], pg.evaluate(LBL)
            open_labels(pg); pg.select_option("#lb-dec", "nominal"); lbl(["C8H9NO2", "nominal mass 151"])
        step("label under the molecule (formula, nominal mass)", labels)
        def ion():
            pg.evaluate(KQ + ".setMolecule('CC(=O)[NH2+]c1ccc(O)cc1')"); lbl(["C8H10NO2+", "m/z 152"])
            t = pg.evaluate(LBL); assert t == ["C8H10NO2+", "m/z 152"], t
            pg.screenshot(path=SH + "62_ion.png")
        step("charged structure shows m/z", ion)
        def breakbond():
            pg.evaluate(KQ + ".setMolecule('CC(=O)Nc1ccc(O)cc1')"); lbl(["C8H9NO2", "nominal mass 151"])
            # erase the amide C-N bond with Ketcher's own eraser tool (as a student would)
            pg.frame_locator("#kframe").locator("[data-testid=erase]:visible").first.click(); frames(pg, 5)      # first the tool: the layout may move, the position is read after it
            pos = pg.evaluate("""(()=>{const k=%s, st=k.editor.struct();let bid=null;st.bonds.forEach((b,id)=>{const a=st.atoms.get(b.begin).label,c=st.atoms.get(b.end).label;
               if((a==='N'&&c==='C'||a==='C'&&c==='N')&&bid===null){const o=[...st.bonds.values()].some(x=>(x.begin===(a==='C'?b.begin:b.end)||x.end===(a==='C'?b.begin:b.end))&&x.type===2);if(o)bid=id}});
               const b=st.bonds.get(bid),p1=st.atoms.get(b.begin).pp,p2=st.atoms.get(b.end).pp;
               const c=k.editor.render.paper.canvas, r=c.getBoundingClientRect(), vb=c.viewBox.baseVal, f=document.getElementById('kframe').getBoundingClientRect();
               const ux=(p1.x+p2.x)/2*40, uy=(p1.y+p2.y)/2*40; return {x:f.left+r.left+(ux-vb.x)*r.width/vb.width, y:f.top+r.top+(uy-vb.y)*r.height/vb.height}})()""" % KQ)
            pg.mouse.click(pos["x"], pos["y"]); lbl(["C2H4O", "nominal mass 44", "C6H7NO", "nominal mass 109"], sort=True)
            t = sorted(pg.evaluate(LBL)); assert t == sorted(["C2H4O", "nominal mass 44", "C6H7NO", "nominal mass 109"]), t
            pg.screenshot(path=SH + "63_broken.png")
            pg.evaluate(KQ + ".editor.undo()"); lbl(["C8H9NO2", "nominal mass 151"]); assert pg.evaluate(LBL) == ["C8H9NO2", "nominal mass 151"]
        step("erasing a bond gives two labels; undo restores", breakbond)
        def no_boxes():
            # the boxes that did the student's work are gone for good; the cream background option too
            assert pg.evaluate("['selcard','selbody','dcard','dcomp','cap-name','cap-on','ex-bg'].every(i=>!document.getElementById(i))")
        step("caption / adduct table / fragment-calculation boxes and cream option removed", no_boxes)
        def sel_smiles():
            pg.evaluate(KQ + ".setMolecule('CC(=O)Nc1ccc(O)cc1')"); lbl(["C8H9NO2", "nominal mass 151"])
            # one molecule: the Molecule tab has its properties at once, with or without a selection, and the table of the selected pieces stays away (#7100)
            PANEL = "document.querySelector('#ds-properties').innerText"
            LOGP = "(r => r ? parseFloat(r.querySelector('strong').textContent) : NaN)([...document.querySelectorAll('#ds-properties .ds-row')].find(r => r.querySelector('span').textContent === 'logP'))"
            wait_for_js(pg, f"!isNaN({LOGP})"); assert pg.is_visible("#ds-properties") and pg.is_hidden("#prop-card")
            t = pg.evaluate(PANEL); print("PROP:", t.replace("\n", " | ")[:200]); lp = pg.evaluate(LOGP); assert 0.3 < lp < 1.8, lp
            assert all(x in t for x in ("DBE", "TPSA", "logS", "151.16")), t
            # select the 4-aminophenol part (N, ring, OH), acetyl C(=O)CH3 stays out: a PIECE with 1 cut bond is no compound, the properties stay those of the whole molecule
            pg.evaluate("""(()=>{const k=%s,st=k.editor.struct(),acyl=new Set(),keep=[];
               st.bonds.forEach(b=>{const a=st.atoms.get(b.begin),c=st.atoms.get(b.end);if(b.type===2&&(a.label==='O'||c.label==='O')){acyl.add(b.begin);acyl.add(b.end)}});
               const co=[...acyl].find(i=>st.atoms.get(i).label==='C');st.bonds.forEach(b=>{if(b.begin===co&&st.atoms.get(b.end).label==='C')acyl.add(b.end);if(b.end===co&&st.atoms.get(b.begin).label==='C')acyl.add(b.begin)});
               st.atoms.forEach((a,i)=>{if(!acyl.has(i))keep.push(i)});k.editor.selection({atoms:keep})})()""" % KQ)
            ready(pg, settle=1500); wait_for_js(pg, f"!isNaN({LOGP})"); assert pg.evaluate(LOGP) == lp and pg.is_hidden("#prop-card"), pg.evaluate(PANEL)
            # two molecules and no selection: only the hint, no table
            pg.evaluate(KQ + ".setMolecule('CC(=O)Nc1ccc(O)cc1.Oc1ccc(N)cc1')"); wait_for_js(pg, f"{LBL}.length === 4")
            pg.wait_for_selector("#prop-card", state="visible"); wait_for_js(pg, "document.querySelector('#prop-body').textContent.includes('Select a molecule')")
            assert pg.locator("#prop-body table").count() == 0 and pg.is_hidden("#ds-properties")
        step("properties (logP...) of the molecule, the same for a selected part; two molecules without a selection show the hint", sel_smiles)
        def props_ion():
            pg.evaluate(KQ + ".setMolecule('CC(=O)Nc1ccc(O)cc1.Oc1ccc([NH3+])cc1')"); wait_for_js(pg, f"{LBL}.length === 4"); pg.evaluate(SELALL); pg.wait_for_function("document.querySelectorAll('#prop-body tr').length===3", timeout=20000)
            rows = pg.evaluate("[...document.querySelectorAll('#prop-body tr')].slice(1).map(r=>[...r.cells].map(c=>c.textContent))"); print("PROPS:", rows)
            # default: charge excluded -> the ion is computed on its neutral form (4-aminophenol, C6H7NO)
            assert len(rows) == 2 and rows[1][0] == "C6H7NO" and rows[1][1] != "\u2013" and rows[0][1] != "\u2013", rows
            # the charged piece is shown on its neutral form: the same logP the panel gives for that form (#7260)
            assert float(rows[1][1]) == 0.97, rows
            # untick "Exclude charge": the charged species has no logP
            pg.evaluate("(()=>{const c=document.querySelector('#prop-neut');c.checked=false;c.dispatchEvent(new Event('change',{bubbles:true}))})()"); pg.wait_for_function("(()=>{const r=document.querySelectorAll('#prop-body tr');return r.length===3&&r[2].cells[1].textContent==='\\u2013'})()", timeout=20000)
            rows = pg.evaluate("[...document.querySelectorAll('#prop-body tr')].slice(1).map(r=>[...r.cells].map(c=>c.textContent))"); print("PROPS (charge kept):", rows)
            assert len(rows) == 2 and rows[1][1] == "\u2013" and rows[0][1] != "\u2013", rows
        step("properties: ions on the neutral form by default, no logP with the charge kept", props_ion)
        def erased_meanwhile():
            # the drawing is erased while the properties of its first piece are computed: no error (the console errors fail the test), the card follows the empty canvas
            pg.evaluate(KQ + ".setMolecule('CC(=O)Nc1ccc(O)cc1.Oc1ccc(N)cc1')"); wait_for_js(pg, f"{LBL}.length === 4")
            pg.evaluate("""(() => { const k = %s, S = k.structService, real = S.convert; window.__erased = 0;
              S.convert = async function (...a) { const r = await real.apply(this, a); if (a[0] && a[0].output_format === 'chemical/x-daylight-smiles') { S.convert = real; k.editor.clear(); window.__erased++; } return r; }; })()""" % KQ)
            pg.evaluate(SELALL); wait_for_js(pg, "window.__erased === 1 && !document.querySelector('#prop-body tr')", 20000)
            pg.wait_for_function("document.querySelector('#prop-card').hidden || document.querySelector('#prop-body').textContent.includes('Select a molecule')", timeout=20000)
            assert "failed" not in pg.evaluate("document.querySelector('#prop-body').textContent"), pg.evaluate("document.querySelector('#prop-body').textContent")
        step("properties: the drawing erased while they are computed gives no error", erased_meanwhile)
        def one_logp():
            # #7260: the molecule panel (one structure) and the table of the selection must show the same logP, both from the engine
            SIDE = "(()=>{const r=[...document.querySelectorAll('#ds-properties .ds-row')].find(r=>r.children[0].textContent==='logP');return r?r.children[1].textContent:null})()"
            pg.evaluate(KQ + ".setMolecule('CC(=O)Nc1ccc(O)cc1')"); wait_for_js(pg, f"{LBL}.length === 2")
            wait_for_js(pg, f"{SIDE} !== null", timeout=20000)
            side = float(pg.evaluate(SIDE).replace("\u2212", "-")); print("SIDE logP:", side)
            pg.evaluate(KQ + ".setMolecule('CC(=O)Nc1ccc(O)cc1.Oc1ccc([NH3+])cc1')"); wait_for_js(pg, f"{LBL}.length === 4"); pg.evaluate(SELALL)
            pg.wait_for_function("document.querySelectorAll('#prop-body tr').length===3", timeout=20000)
            table = float(pg.inner_text("#prop-body tr:nth-child(2) td:nth-child(2)"))
            assert table == side, (table, side)
        step("the same logP in the molecule panel and in the table of the selection", one_logp)
        def hires():
            w = pg.evaluate("""async()=>{const b=await TPDraw.image('png');const i=await createImageBitmap(b);return [i.width,i.height]}"""); print("PNG px:", w)
            assert w[0] >= 3000, w
        step("PNG export is high resolution (>= 3000 px wide)", hires)
        def nobg():
            corner = """async()=>{const b=await TPDraw.image('png');const i=await createImageBitmap(b);const c=document.createElement('canvas');c.width=i.width;c.height=i.height;
                const g=c.getContext('2d');g.drawImage(i,0,0);return Array.from(g.getImageData(2,2,1,1).data)}"""
            assert pg.evaluate(corner) == [255, 255, 255, 255], "default: white background"
            pg.click("#ex-open"); pg.select_option("#ex-fmt", "jpg"); assert not pg.is_visible("#ex-nobg"), "JPEG has no Transparent option"
            pg.select_option("#ex-fmt", "png"); pg.check("#ex-nobg"); pg.click("#ex-cancel")
            assert pg.evaluate(corner)[3] == 0, "transparent PNG"
            with pg.expect_download() as d: export_click(pg, "svg")
            svg = open(d.value.path(), encoding="utf-8").read()
            assert "rgb(100%, 100%, 100%)" not in svg and "<text" in svg, "SVG: no background rectangle, labels kept"
            pg.click("#ex-open"); pg.select_option("#ex-fmt", "png"); pg.uncheck("#ex-nobg"); pg.click("#ex-cancel")
            assert pg.evaluate(corner) == [255, 255, 255, 255]
        step("\"without background\": transparent PNG and SVG, no option for JPEG; off = white", nobg)
        def ion_choice():
            pg.evaluate(KQ + ".setMolecule('CC(=O)[NH2+]c1ccc(O)cc1')"); lbl(["C8H10NO2+", "m/z 152"])       # the charge drawn by the student gives the ion label (there is no Ion menu any more)
            t = pg.evaluate(LBL); assert " ".join(t) == "C8H10NO2+ m/z 152", t
            pg.screenshot(path=SH + "67_ion_choice.png")
        step("a drawn charge: C8H10NO2+ m/z 152", ion_choice)
        def arrow_off():
            open_labels(pg); assert not pg.is_checked("#lb-a"), "the arrow labels are off by default"
            pg.evaluate(KQ + ".setMolecule('CC(=O)Nc1ccc(O)cc1>>CC(=O)Nc1ccc(O)c(O)c1')"); wait_for_js(pg, f"{LBL}.length >= 4")
            t = pg.evaluate(LBL); assert not any("\u0394m" in x for x in t), t
        step("arrow labels (neutral loss, Δm) are off by default", arrow_off)
        def labelmenu():
            pg.evaluate(KQ + ".setMolecule('CC(=O)[NH2+]c1ccc(O)cc1')"); lbl(["C8H10NO2+", "m/z 152"])
            xy = pg.evaluate("(()=>{const fr=document.getElementById('kframe'),r=fr.getBoundingClientRect(),t=fr.contentWindow.document.querySelector('#mzlab-labels text').getBoundingClientRect();return [r.left+t.x+t.width/2,r.top+t.y+t.height/2]})()")
            pg.mouse.click(xy[0], xy[1], button="right"); hole()
            t = pg.inner_text("#ctx"); print(t)
            assert "Copy formula (C8H10NO2+)" in t and "Copy mass (m/z 152)" in t, t
            pg.keyboard.press("Escape")
        step("right click on the label under a molecule: copy formula and mass", labelmenu)
        def side():
            assert pg.is_visible("#v-draw aside")
            pg.click("#sb-toggle"); gone("#v-draw aside"); assert not pg.is_visible("#v-draw aside")
            pg.click("#sb-toggle"); shown("#v-draw aside"); assert pg.is_visible("#v-draw aside")
        step("the side cards can be hidden and shown again", side)
        def nh3():
            open_labels(pg); pg.check("#lb-a")
            pg.evaluate(KQ + ".setMolecule('Oc1ccc([NH3+])cc1>>Oc1cc[c+]cc1')"); lbl_any("x.startsWith('\u2212NH3') && x.endsWith('\u0394m \u221217')")
            t = pg.evaluate(LBL); print("NH3:", t)
            assert any(x.startswith("\u2212NH3") and x.endswith("\u0394m \u221217") for x in t), t
        step("neutral loss written NH3 (not H3N) on the arrow", nh3)
        def arrow():
            pg.evaluate(KQ + ".setMolecule('CC(=O)Nc1ccc(O)cc1>>CC(=O)Nc1ccc(O)c(O)c1')"); lbl_any("x.startsWith('+O') && x.endsWith('\u0394m +16')")
            t = pg.evaluate(LBL); print("ARROW:", t)
            assert any(x.startswith("+O") and x.endswith("\u0394m +16") for x in t), t
            pg.screenshot(path=SH + "68_arrow.png")
            ket = pg.evaluate("(async()=>{const k=%s;return k.getKet()})()" % KQ); assert "\u0394m" not in ket and "+16" not in ket
        step("arrow label shows the change (+O, +16)", arrow)
        def smiles_warning():
            pg.fill("#ex-smi", "not a smiles((("); pg.click("#ex-load"); shown("#smi-warn")
            assert pg.is_visible("#smi-warn") and "SMILES" in pg.inner_text("#smi-warn"), "warning line missing"
            pg.fill("#ex-smi", "Nc1ccc(O)cc1"); pg.click("#ex-load"); gone("#smi-warn")
            assert not pg.is_visible("#smi-warn"), "warning should disappear after a valid SMILES"
        step("invalid SMILES warning line", smiles_warning)
        def macro():
            n = pg.evaluate("[...document.getElementById('kframe').contentDocument.querySelectorAll('[data-testid=polymer-toggler]')].filter(e=>e.getBoundingClientRect().width>0).length")
            assert n == 0, n
        step("macromolecule mode switch hidden", macro)
        def zoom():
            # start from 100 %: Quick draw of the step above fits the zoom a moment later (fitZoom), so the first width is read only once the zoom is settled
            pg.evaluate(KQ + ".editor.zoom(1)"); frames(pg, 10)
            b0 = pg.evaluate("document.getElementById('kframe').contentWindow.document.querySelector('#mzlab-labels text').getBoundingClientRect().width")
            pg.evaluate(KQ + ".editor.zoom(2)"); wait_for_js(pg, f"document.getElementById('kframe').contentWindow.document.querySelector('#mzlab-labels text').getBoundingClientRect().width > {b0} * 1.6")
            b1 = pg.evaluate("document.getElementById('kframe').contentWindow.document.querySelector('#mzlab-labels text').getBoundingClientRect().width")
            assert b1 > b0 * 1.6, (b0, b1); pg.evaluate(KQ + ".editor.zoom(1)")
        step("label follows the zoom", zoom)
        def off():
            open_labels(pg); pg.uncheck("#lb-a"); wait_for_js(pg, f"!{LBL}.some(x => x.includes('\u0394m'))")           # (the arrow labels are optional and were switched on by the previous steps)
            n0 = len(pg.evaluate(LBL)); assert n0 >= 1
            open_labels(pg); pg.uncheck("#lb-f"); pg.uncheck("#lb-m"); wait_for_js(pg, f"{LBL}.length === 0"); assert pg.evaluate(LBL) == []
            open_labels(pg); pg.check("#lb-f"); pg.check("#lb-m"); wait_for_js(pg, f"{LBL}.length === {n0}"); assert len(pg.evaluate(LBL)) == n0
        step("labels can be switched off", off)
        def export():
            ket = pg.evaluate("(async()=>{const k=%s;return k.getKet()})()" % KQ)
            assert '"text"' not in ket, "label leaked into the drawing"
            with pg.expect_download() as d: export_click(pg, "png")
            d.value.save_as(SH + "64_export.png")
        step("labels exported but not stored in the drawing", export)
finally:
    r.close(); r.report()
print("\nSTEPS"); [print(" ", s) for s in steps]
