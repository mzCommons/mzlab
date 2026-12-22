"""The table of the isotope comparison of a spectrum panel (iso-table.js): opened from the right-click menu when a pattern is drawn, its rows hold the numbers of
the engine's answer (iso-fit/1) at unit and at high resolution, a click on a row zooms on that stick (one undo step), the CSV is the engine's table of the same
request and ends with the citation, and the table goes when the pattern goes. Synthetic files only."""
# covers: mzlab/web/iso-table.js, mzlab/web/iso-overlay.js, mzlab/web/spettro.js, mzlab/web/picchi.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
from lib_hr import synth
sys.path.insert(0, str(ROOT / "tools")); import dati_sintetici as ds
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e:
        import traceback; ln = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename.endswith("e2e_iso_table.py")][-1]
        steps.append((name, f"FAIL line {ln}: " + str(e).split("\n")[0][:240]))
D = synth("isotab")
LR = "C20H13NO6"                       # invented: its [M+H]+ falls on the 364 cluster of the synthetic Full Scan
SPEC = "E.panels.find(p=>p.type==='spec'&&p._a)"
FIT = SPEC + "._isoFit.val[0].fit"
POP = ".pnl.spec .it-pop"
r = Run(port=8976, wd="/tmp/wd_isotab")
try:
    with sync_playwright() as p:
        pg = None
        def open_file(name, n):                               # a fresh browser per file: the page would reopen the files of the visit before
            global pg
            if pg: r.b.close()
            pg = r.page(p); pg.set_viewport_size({"width": 1400, "height": 1000}); pg.set_input_files("#pick", [str(D / name)])
            wait_for_js(pg, "document.querySelectorAll('#flist input[data-k=use]').length>=1"); pg.click("text=Load data"); wait_for_js(pg, f"E.files.length>={n}"); ready(pg)
            pg.evaluate(f"(()=>{{const p={SPEC};p.r0=14.25;p.r1=14.35;return draw(p)}})()"); ready(pg)
        def ctx():
            pg.evaluate(f"(()=>{{const p={SPEC},a=p._a;window.__c={{view:'spec',p,a,m:a.data[0].d.mz[0],has:true,pol:1,lab:'',e:{{clientX:50,clientY:50,preventDefault(){{}}}},px:50,py:50}}}})()")
        def menu_ids():
            ctx(); pg.evaluate("menu({preventDefault(){},clientX:50,clientY:50},AZIONI.forContext(__c))")
            out = pg.evaluate("[...document.querySelectorAll('#ctx [data-azione]')].map(d=>[d.dataset.azione,d.textContent.trim()])"); pg.evaluate("document.querySelector('#ctx').hidden=true"); return dict(out)
        def put(formula):
            pg.evaluate(f"(async()=>{{await loadScript('iso-overlay.js');await ISOOVER.set({SPEC},{{formula:'{formula}',ad:'[M+H]+'}})}})()"); ready(pg)
        def show():
            ctx(); pg.evaluate("AZIONI.run('spec.isoTable', __c)"); wait_for_js(pg, f"!!document.querySelector('{POP} tbody tr')")
        def cells():
            return pg.evaluate(f"[...document.querySelectorAll('{POP} tbody tr')].map(t=>[...t.children].map(c=>c.textContent.trim()))")
        sg = lambda v, n: ("+" if v >= 0 else "−") + f"{abs(v):.{n}f}"
        def rows_match(hr):
            f = pg.evaluate(FIT); c = cells(); dm = 4 if hr else 2
            assert len(c) == len(f["sticks"]) + len(f["unexplained"]), (len(c), f["score"])
            seen = 0
            for s, row in zip(f["sticks"], c):
                assert row[0] == ("M+%d" % s["off"] if s["off"] else "M") and row[1] == f"{s['mz_theo']:.{dm}f}" and row[4] == f"{s['rel_theo']:.1f}", (row, s)
                if s["found"]:
                    seen += 1; assert row[2] == f"{s['mz_obs']:.{dm}f}" and row[5] == f"{s['rel_obs']:.1f}" and row[6] == sg(s["d_rel"], 1), (row, s)
                    assert row[3] == (sg(s["d_mz_ppm"], 1) if hr else sg(s["d_mz_da"], 2)), (row, s)
                else: assert row[2] == "not found" and row[3] == "" and row[5] == "", row
            assert seen >= 2, f["score"]
            for u, row in zip(f["unexplained"], c[len(f["sticks"]):]): assert row[0] == "unexplained" and row[2] == f"{u['mz']:.{dm}f}", (row, u)
            head = pg.evaluate(f"[...document.querySelectorAll('{POP} thead th')].map(t=>t.textContent)"); assert ("Δ m/z (ppm)" in head) == hr and ("Δ m/z (Da)" in head) != hr, head
            facts = pg.inner_text(POP + " .tp-facts"); assert f"score {f['score']['value']:.2f}" in facts and f"{f['score']['found']} of {f['score']['sticks']} found" in facts, facts
            return f
        def menu_entry():
            open_file("B_FullMass-t0.mzML", 1)
            ids = menu_ids(); assert "spec.isoTable" not in ids, ids                                  # no pattern, no entry
            put(LR); ids = menu_ids(); assert ids.get("spec.isoTable") == "Isotope comparison table", ids
            show(); rows_match(False)
        step("unit resolution: the menu entry opens the table with the numbers of the engine's answer", menu_entry)
        def row_zoom():
            f = pg.evaluate(FIT); s = [k for k in f["sticks"] if k["off"] == 1][0]
            pg.click(f"{POP} tbody tr:nth-child(2)"); ready(pg)
            z = pg.evaluate(SPEC + ".zoom"); assert abs((z[0] + z[1]) / 2 - s["mz_theo"]) < 1e-6 and 2 < z[1] - z[0] < 4, (z, s)
            assert pg.evaluate(f"!!document.querySelector('{POP} tbody tr')") and pg.evaluate("document.activeElement.tagName") == "TR", "the table stays open, the row keeps the focus"
            pg.keyboard.press("ArrowDown"); pg.evaluate(f"document.querySelector('{POP} tbody tr').focus()"); pg.keyboard.press("Enter"); ready(pg)
            z2 = pg.evaluate(SPEC + ".zoom"); assert abs((z2[0] + z2[1]) / 2 - f["sticks"][0]["mz_theo"]) < 1e-6, z2      # Enter on a row does the same
            pg.evaluate("HISTORY.undo()"); ready(pg); assert pg.evaluate(SPEC + ".zoom") == z, "one undo step per row"
        step("a click or Enter on a row zooms on that stick, one undo step each", row_zoom)
        def csv():
            with pg.expect_download() as d: pg.click(f"{POP} [data-f=csv]")
            assert d.value.suggested_filename.endswith("_isotopes.csv"), d.value.suggested_filename
            t = open(d.value.path(), encoding="utf-8-sig").read(); f = pg.evaluate(FIT); ln = t.split("\n")
            assert ln[0] == "stick,mz_theoretical,mz_observed,delta_mz_da,delta_mz_ppm,rel_theoretical_pct,rel_observed_pct,delta_rel_points,found", ln[0]
            for s, row in zip(f["sticks"], ln[1:]):
                q = row.split(","); assert float(q[1]) == s["mz_theo"] and float(q[5]) == s["rel_theo"] and q[8] == ("yes" if s["found"] else "no"), (row, s)
                if s["found"]: assert float(q[2]) == s["mz_obs"] and float(q[7]) == s["d_rel"], (row, s)
            assert f'formula,"{LR}"' in ln and f"score,{f['score']['value']}" in ln and any(x.startswith("spectrum,") and "B_FullMass" in x for x in ln), ln[-14:]
            assert "10.5281/zenodo." in ln[-2] and ln[-1] == "", ln[-2:]                               # the citation closes the file
            same = pg.evaluate(f"(async()=>{{const p={SPEC};return ISOTAB.csv(p)}})()"); assert same == t, "the download is the engine's text"
            ctx(); names = pg.evaluate("AZIONI.downloads(__c).map(d=>d.label)"); assert "Isotope comparison (CSV)" in names, names       # also in the download menu of the panel
        step("the CSV is the engine's table of the same request, with the spectrum and the citation", csv)
        def xlsx_svg():
            import io, zipfile
            with pg.expect_download() as d: pg.click(f"{POP} [data-f=xlsx]")
            assert d.value.suggested_filename.endswith("_isotopes.xlsx"), d.value.suggested_filename
            z = zipfile.ZipFile(io.BytesIO(open(d.value.path(), "rb").read())); f = pg.evaluate(FIT)
            sh = z.read("xl/worksheets/sheet1.xml").decode(); assert f'<c r="B2"><v>{f["sticks"][0]["mz_theo"]}</v></c>' in sh, sh[:600]   # numbers as numbers
            assert "10.5281/zenodo." in z.read("xl/worksheets/sheet2.xml").decode()
            ctx(); names = pg.evaluate("AZIONI.downloads(__c).map(d=>d.label)"); assert {"Isotope comparison (Excel)", "Isotope comparison (SVG)"} <= set(names), names
            with pg.expect_download() as d: ctx(); pg.evaluate("AZIONI.run('spec.isoSvg', __c)")
            t = open(d.value.path(), encoding="utf-8").read(); assert d.value.suggested_filename.endswith("_isotopes.svg") and t.startswith("<svg "), t[:80]
            assert f"Score {f['score']['value']:.2f} ({f['score']['found']} of {f['score']['sticks']} sticks found)" in t, t[:600]   # the numbers of the table
        step("Excel and SVG are the engine's workbook and figure of the same comparison", xlsx_svg)
        def each_ion():
            pg.evaluate(f"(async()=>{{await ISOOVER.set({SPEC},{{formula:'{LR}',ad:'[M+H]+',adds:[{{ad:'[M+H]+'}},{{ad:'[M+Na]+'}}]}})}})()"); wait_for_js(pg, f"{SPEC}._isoFit.val.length===2"); ready(pg)
            got = []
            with pg.expect_event("download", lambda d: got.append(d) or len(got) == 2): pg.evaluate(f"ISOTAB.file({SPEC},'svg')")
            names = sorted(d.suggested_filename for d in got); assert len(names) == 2 and names[0].endswith("_isotopes_M+H+.svg") and names[1].endswith("_isotopes_M+Na+.svg"), names
            for d, ad in zip(sorted(got, key=lambda d: d.suggested_filename), ("[M+H]+", "[M+Na]+")): assert f"{LR} {ad}" in open(d.path(), encoding="utf-8").read(), ad
            put(LR)
        step("several ions drawn: one figure per ion, the adduct in the name", each_ion)
        def profile():
            # a unit-resolution profile scan asks twice (peaks, then the line for the peak width): the saved table is that of the peaks
            t = pg.evaluate(f"""(async()=>{{const p={SPEC},d=p._a.data[0].d,keep=[d.pmz,d.py],x=[],y=[];
              for(let i=0;i<d.mz.length;i++)for(let j=-3;j<=3;j++){{x.push(d.mz[i]+j*0.1);y.push(d.y[i]*Math.exp(-j*j/4))}}
              const o=x.map((v,i)=>[v,y[i]]).sort((a,b)=>a[0]-b[0]);d.pmz=o.map(q=>q[0]);d.py=o.map(q=>q[1]);
              try{{await ISOOVER.fits(p,p._a.data[0],false);return await ISOTAB.csv(p)}}finally{{d.pmz=keep[0];d.py=keep[1]}}}})()""")
            assert t.startswith("stick,mz_theoretical") and f'formula,"{LR}"' in t, t[:200]
            put(LR); ready(pg)
        step("a profile scan at unit resolution saves its table", profile)
        def a11y():
            ax = axe_path()
            if not ax: return
            pg.add_script_tag(path=ax); res = pg.evaluate(f"axe.run(document.querySelector('{POP}'),{{resultTypes:['violations']}})")
            bad = [v["id"] for v in res["violations"] if v["impact"] in ("serious", "critical")]; assert not bad, bad
        step("axe: no serious violation in the table", a11y)
        def goes():
            pg.focus(f"{POP} [data-f=csv]"); pg.keyboard.press("Escape")
            assert pg.evaluate(f"!document.querySelector('{POP}')") and pg.evaluate(f"!!{SPEC}.iso"), "Esc in the table closes the table, not the pattern"
            show(); ctx(); pg.evaluate("AZIONI.run('spec.isoOff', __c)"); ready(pg)
            assert pg.evaluate(f"!document.querySelector('{POP}')"), "no pattern, no table"
            ctx(); assert "Isotope comparison (CSV)" not in pg.evaluate("AZIONI.downloads(__c).map(d=>d.label)")
        step("Esc closes the table alone; removing the pattern closes it too", goes)
        def hr():
            open_file(ds.HR_NAMES["exploris"], 2); put(ds.HR_PARENT); show(); f = rows_match(True)
            pg.click(f"{POP} tbody tr:nth-child(1)"); ready(pg); z = pg.evaluate(SPEC + ".zoom"); assert 0.1 < z[1] - z[0] < 0.3, z
        step("high resolution: ppm column, four decimals, narrow zoom on a row", hr)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300]))
    try: r.close()
    except Exception: pass
for n, s in steps: print(s.split(" ")[0].upper(), n, s if s != "ok" else "")
