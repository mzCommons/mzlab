"""Block H1/H2: optional S/N (noise stretch chosen by the student) and chromatographic figures (w1/2, N, tailing) in the Integrations card."""
# covers: mzlab/web/grafici.js, mzlab/web/eventi.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e_cromato.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + str(e).split("\n")[0][:240]))
XP = "E.panels.find(p=>p.type==='xic')"
TBL = "#manint-x"
def rows_of(pg): return pg.evaluate("[...document.querySelectorAll('#manint-x tr')].map(r=>[...r.children].map(c=>c.textContent))")
def open_card(pg):
    wait_for_js(pg, "!!document.querySelector('#manint-h')", timeout=60000)
    pg.evaluate("(h => { if (h.getAttribute('aria-expanded') !== 'true') h.click(); })(document.querySelector('#manint-h'))"); wait_for_js(pg, f"!!document.querySelector('{TBL} tbody tr')", timeout=60000)
def tick(pg, sel):      # a checkbox of the card that is drawn again after each change: a DOM click (Playwright's check() fights with the new element in WebKit and Firefox)
    pg.wait_for_selector(sel, timeout=30000); pg.evaluate("s=>{const e=document.querySelector(s); if(!e.checked) e.click()}", sel)
r = Run(port=8881, wd="/tmp/wd81")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        pg.set_input_files("#pick", [mz("B_FullMass-t0"), mz("B_FullMass-t15"), mz("B_FullMass-t60"), mz("B_FullMass-t10")])
        pg.wait_for_function("document.querySelectorAll('#flist input[data-k=use]').length>=4", timeout=60000)      # all 4 uploaded: with a fixed pause, on a loaded machine «Load data» loaded only the files staged so far
        pg.click("text=Load data"); ready(pg)
        pg.evaluate("addPanel('xic',{traces:[{id:E.seq++,mz:364.4,w:0.5,label:'m/z 364'}]})"); pg.wait_for_function(f"(()=>{{const p={XP};return !!(p && p._a && p._a.sr && p._a.sr.length)}})()", timeout=60000)
        pg.evaluate(f"(()=>{{const p={XP};p.sr=p._a.sr;addInt(p,p._a.sr[0],13.9,14.9)}})()"); pg.wait_for_timeout(800)
        def default_off():
            open_card(pg)
            t = pg.inner_text("#manint-x"); assert "N (plates)" not in t and pg.locator("input[data-opt=par]").is_checked() is False and pg.locator("input[data-opt=sn]").is_checked() is False, t[:300]
        step("columns are optional and off by default", default_off)
        def params():
            tick(pg, "input[data-opt=par]"); wait_for_js(pg, "document.querySelector('#manint').innerText.includes('N (plates)')", timeout=60000)
            rows = rows_of(pg); h, d = rows[0], rows[1]
            i = [j for j, x in enumerate(h) if x.startswith("w")][0]
            w, N, T = float(d[i]), float(d[i + 1]), float(d[i + 2]); print(w, N, T)
            assert 0.05 < w < 0.6 and N > 100 and 0.5 < T < 6, (w, N, T)
        step("w1/2, N and tailing appear with the switch", params)
        def sn():
            tick(pg, "input[data-opt=sn]"); pg.wait_for_timeout(400)
            assert pg.locator("#manint-x button[data-xnz]").count() == 1, "no noise stretch yet: the cell asks for it"
            pg.click("button[data-xnz]"); pg.wait_for_timeout(300)
            c = pg.evaluate(f"(()=>{{const p={XP},r=p.cv.getBoundingClientRect();p.el.scrollIntoView({{block:'center'}});const q=p.cv.getBoundingClientRect();return {{x0:q.left+p._a.X(2),x1:q.left+p._a.X(5),y:q.top+q.height/2}}}})()")
            pg.mouse.move(c["x0"], c["y"]); pg.mouse.down(); pg.mouse.move(c["x1"], c["y"], steps=6); pg.mouse.up(); pg.wait_for_timeout(800)
            assert pg.evaluate(f"{XP}.ints.filter(i=>i.nz&&i.nz.scope==='file').length") == 1 and pg.evaluate(f"Object.keys({XP}.noise||{{}}).length") == 0      # a new pick belongs to its record (file scope), not to the trace
            wait_for_js(pg, "!document.querySelector('#manint-x button[data-xnz]')", timeout=60000)
            rows = rows_of(pg); h = rows[0]; v = rows[1][[j for j, x in enumerate(h) if x.startswith("S/N")][0]]
            assert float(v) > 1, rows[1]
        step("S/N: the student drags a noise stretch, the number appears", sn)
        def sn_all_files():
            pg.evaluate(f"NOISEINFO.toTrace({XP}, {XP}.ints.find(i=>i.nz))")      # «Share noise region across trace files» (the menu entry): the region becomes the trace's
            assert pg.evaluate(f"Object.keys({XP}.noise||{{}}).length") == 1 and pg.evaluate(f"{XP}.ints.filter(i=>i.nz).length") == 0
            pg.evaluate("E.files.forEach(f=>f.vis=true); syncBrowse(); redrawAll()")
            pg.wait_for_function(f"{XP}._a.sr.length>=3", timeout=30000)      # one trace per visible file
            pg.evaluate(f"(()=>{{const p={XP};p._a.sr.slice(1,3).forEach(s=>addInt(p,s,13.9,14.9))}})()"); wait_for_js(pg, f"{XP}.ints.length===3")
            wait_for_js(pg, "document.querySelectorAll('#manint-x tr').length>=4", timeout=60000)
            rows = rows_of(pg); h = rows[0]; body = rows[1:]
            assert len(body) == 3, ("rows", len(body), pg.evaluate(f"{XP}.ints.length"))
            assert pg.locator("#manint-x button[data-xnz]").count() == 0, "one noise zone serves every file of the trace: no more per-row buttons"
            assert all(float(r[[j for j, x in enumerate(h) if x.startswith("S/N")][0]]) > 0 for r in body), body
        step("one noise zone gives S/N on all 3 files", sn_all_files)
        def xl():
            with pg.expect_download() as d: pg.click("#manint [data-xlsx]")
            hd = [c[1] for c in xlsx_rows(d.value.path())[0] if c]; assert any(x.startswith("S/N") for x in hd) and any("plates" in x for x in hd), hd
        step("Excel has the extra columns", xl)
        def cascade():
            # sn_all_files already shared the region. Check it survived the export.
            assert pg.evaluate(f"Object.keys({XP}.noise||{{}}).length") == 1 and pg.evaluate(f"{XP}.ints.filter(i=>i.nz).length") == 0
            pg.evaluate("E.files.forEach(f=>f.vis=true); syncBrowse(); redrawAll()")
            pg.evaluate("E.panels.filter(p=>p.type==='xic').forEach(p=>p.el.querySelector('.x').click())"); pg.wait_for_timeout(300)
            ch = pg.evaluate("E.panels.findIndex(p=>p.type==='chrom'&&p.tab==='full')")
            assert "cascaded" in pg.evaluate(f"E.panels[{ch}].el.querySelector('[data-o=mode]').innerText")
            pg.select_option(f".pnl.chrom [data-o=mode]", "cas")
            try: pg.wait_for_function(f"(()=>{{const a=E.panels[{ch}]._a;return !!(a && a.cas && a.sr && a.sr.length===4)}})()", timeout=60000)
            except Exception: raise AssertionError("state: " + str(pg.evaluate(f"(()=>{{const p=E.panels[{ch}],a=p._a;return {{mode:p.mode,cas:a&&a.cas,n:a&&a.sr&&a.sr.length,files:E.files.map(f=>[f.label,f.vis,f.kind]),tab:E.tab}}}})()")))
            a = pg.evaluate(f"(()=>{{const a=E.panels[{ch}]._a;return {{cas:a.cas,n:a.sr.length}}}})()"); assert a["cas"] and a["n"] == 4, a
            assert pg.evaluate(f"E.panels[{ch}].fondo.mode") == "auto", "waterfall switches the automatic background on"
            pg.evaluate(f"E.panels[{ch}].el.scrollIntoView({{block:'center'}})"); pg.wait_for_timeout(300)
            box = pg.locator(".pnl.chrom canvas").first.bounding_box(); pg.mouse.move(box["x"] + 300, box["y"] + 150); pg.wait_for_timeout(2000)
            assert pg.locator(".pnl.chrom .tip").first.is_hidden(), "no reading of values in the waterfall view"
            pg.screenshot(path=SH + "cascata.png", clip={"x": box["x"], "y": box["y"] - 40, "width": box["width"], "height": box["height"] + 60})
            pg.select_option(".pnl.chrom [data-o=mode]", "ovl")
        step("waterfall view: 4 files in time order, no value readout", cascade)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300])); r.close()
for s in steps: print(" ", s)
r.report()
