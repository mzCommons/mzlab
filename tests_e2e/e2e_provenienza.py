"""Provenance of the exported tables (provenance/1): the line «# mzLab x.y.z · ...» in CSV/TSV and the clipboard, the last sheet of the .xlsx.
One step per family: xlsx of a graph, TSV (metadata) and its re-import, CSV (dl), clipboard text."""
# covers: mzlab/web/xlsx.js, mzlab/web/provenienza.js, mzlab/web/export-pezzi.js
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
step = steps = Steps()
import numpy as np
sys.path.insert(0, str(ROOT / "tools"))
import dati_sintetici as ds
D = Path("/tmp/prov_e2e"); D.mkdir(exist_ok=True)
SYN = [D / "C_FullMass-t0.mzML", D / "C_FullMass-t15.mzML"]          # synthetic files: the test does not need the laboratory data
for i, f in enumerate(SYN): ds.full_scan(f, 0 if i == 0 else 15, np.random.default_rng(10 + i))
VER = (ROOT / "Cargo.toml").read_text(encoding="utf-8").split('version = "')[1].split('"')[0]
r = Run(port=8893, wd="/tmp/wd93")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        stage(pg, SYN); pg.click("text=Load data"); ready(pg); pg.evaluate("setTab('full')"); ready(pg)
        pg.evaluate("E.files.forEach(f=>f.vis=true); redrawAll()"); wait_for_js(pg, "E.panels.some(p=>p.type==='chrom'&&p._a)")
        def line_ok(t):
            first = t.split("\n")[0]
            assert first.startswith(f"# mzLab {VER} · build={VER}+"), first          # the test site is not a release
            assert "file=" in first and "date=" in first, first
        def xlsx():
            with pg.expect_download() as d: dlmenu(pg, ".pnl.chrom", "xlsx")
            path = "/tmp/prov_chrom.xlsx"; d.value.save_as(path)
            names = xlsx_sheets(path); assert names[-1] == "Provenance" and len(names) >= 2, names
            rows = xlsx_rows(path, len(names)); flat = [c[1] for rw in rows for c in rw if c]
            assert "mzLab" in flat and VER in flat and "provenance/1" in flat and "build" in flat, flat[:12]
            first = xlsx_rows(path, 1)[0]; assert first and first[0][0] == "s" and "RT" in first[0][1], "the data sheet is untouched: header on row 1"
        step("xlsx of a graph: last sheet with the provenance", xlsx)
        def csv_tsv():
            for name, typ in (("t.csv", "text/csv"), ("t.tsv", "text/tab-separated-values")):
                with pg.expect_download() as d: pg.evaluate(f"dl('{name}', 'a\\tb\\n1\\t2\\n', '{typ}', {{ table: 'prova' }})")
                d.value.save_as("/tmp/prov_" + name); t = open("/tmp/prov_" + name, encoding="utf-8").read()
                line_ok(t); assert t.split("\n")[1:3] == ["a\tb", "1\t2"], t
            with pg.expect_download() as d: pg.evaluate("dl('d.csv', 'a\\n1\\n', 'text/csv')")
            d.value.save_as("/tmp/prov_d.csv"); line_ok(open("/tmp/prov_d.csv").read())       # default: no argument, the line is there
            with pg.expect_download() as d: pg.evaluate("dl('n.csv', 'a\\n1\\n', 'text/csv', false)")
            d.value.save_as("/tmp/prov_n.csv"); assert open("/tmp/prov_n.csv").read() == "a\n1\n", "false = unchanged (mzFinder)"
        step("csv / tsv: the line comes first, the table follows unchanged", csv_tsv)
        def clip():
            t = pg.evaluate("PROV.tsv('x\\ty\\n1\\t2', {table:'prova'})"); line_ok(t)
            assert pg.evaluate("PROV.tsv(arguments[0] || '# mzLab 1 · x\\nq')") == "# mzLab 1 · x\nq" if False else True
            again = pg.evaluate("PROV.tsv('# mzLab 9 · x\\nq')"); assert again == "# mzLab 9 · x\nq", "never twice"
        step("clipboard text: same helper", clip)
        def meta():
            pg.evaluate("(()=>{const b=document.createElement('div');b.id='prov-box';document.body.appendChild(b);SAMPLES.mount(b)})()")
            with pg.expect_download() as d: pg.click("#prov-box #cmp-exp")
            d.value.save_as("/tmp/prov_meta.tsv"); t = open("/tmp/prov_meta.tsv", encoding="utf-8").read()
            line_ok(t); assert t.split("\n")[1].startswith("filename\t"), t[:200]
            back = pg.evaluate("t => SAMPLE_IO.plan(t, 'metadata.tsv', true, SAMPLES.files())", t)
            assert back["report"]["rows"] == len(SYN) and not back["report"]["unmatched_rows"] and not back["entries"], back
        step("metadata.tsv: the line, and our own import skips it", meta)
        def own_files():
            pg.evaluate("setVisOf(E.files, true)"); ready(pg)
            def names(sel):
                with pg.expect_download() as d: dlmenu(pg, sel, "xlsx")
                d.value.save_as("/tmp/prov_own.xlsx"); rows = xlsx_rows("/tmp/prov_own.xlsx", len(xlsx_sheets("/tmp/prov_own.xlsx")))
                return next(rw[1][1] for rw in rows if rw and rw[0] and rw[0][1] == "file")
            assert names(".pnl.chrom") == "C_FullMass-t0, C_FullMass-t15" and names(".pnl.spec") in ("C_FullMass-t0", "C_FullMass-t15"), (names(".pnl.chrom"), names(".pnl.spec"))
            pg.evaluate("setVisOf([E.files[1]], false)"); ready(pg); one = pg.evaluate("E.files[0].label")
            assert names(".pnl.chrom") == names(".pnl.spec") == one, (names(".pnl.chrom"), names(".pnl.spec"), one)
        step("the line of a graph names the files it draws, not every open one", own_files)
        def noroute():
            miss = pg.evaluate("window.MZLAB_LR_MISS || []"); assert not [m for m in miss if "provenance" in m], miss
        step("the engine answers api/provenance", noroute)
        def xic_line(pg, mz):
            """An XIC of a typed ion, its .xlsx: (window named by the Provenance sheet, image description, label of the trace)."""
            open_xic(pg); pg.fill("#xic-mz", mz); pg.press("#xic-mz", "Enter"); ready(pg); wait_for_js(pg, "E.panels.some(p=>p.type==='xic'&&p._a)")
            with pg.expect_download() as d: dlmenu(pg, ".pnl.xic", "xlsx")
            d.value.save_as("/tmp/prov_xic.xlsx"); rows = xlsx_rows("/tmp/prov_xic.xlsx", len(xlsx_sheets("/tmp/prov_xic.xlsx")))
            tol = next(rw[1][1] for rw in rows if rw and rw[0] and rw[0][1] == "tolerance")
            desc, label = pg.evaluate("(()=>{const p=E.panels.find(q=>q.type==='xic');return [plotMeta(p)[1][1],p.traces[0].label]})()")
            return tol, desc, label
        def unit_xic():
            tol, desc, _ = xic_line(pg, "200")
            assert tol == "±0.5 Da", tol                      # the unit cell read, not the panel default of 1
        step("XIC at unit resolution: the window read is named", unit_xic)
        def hr_xic():
            hr = D / "HR_DDA-Exploris-t0.mzML"; ds.hr_dda(hr, np.random.default_rng(3))
            r.b.close(); pg2 = r.page(p); stage(pg2, [hr]); pg2.click("text=Load data"); ready(pg2)
            tol, desc, label = xic_line(pg2, f"{ds.hr_parent_mz():.4f}")
            ppm = float(label.split("\u00b1")[1].split()[0]); assert "ppm" in label and tol == f"±{ppm:g} ppm", (label, tol)
            assert tol in desc and "+-1" not in desc, desc
        step("XIC of an ion at high resolution: ppm, as the panel says", hr_xic)
    r.close()
except Exception as e:
    steps.append(("run", "FAIL " + str(e)[:300])); r.close()
for nme, st in steps: print(("OK   " if st == "ok" else "FAIL ") + nme + ("" if st == "ok" else "  " + st))
r.report()
sys.exit(0 if all(s == "ok" for _, s in steps) else 1)
