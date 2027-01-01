"""The CSV and copy buttons of the card «Integrations», and «Copy peak list» of a chart, give every row the card shows: only traces (TIC, XIC), traces with
transitions (one table, joined), only transitions (the engine's bytes). Synthetic files. Needs the site and the .wasm (python tools/prepara_sito.py)."""
# covers: mzlab/web/integra-estremi.js, mzlab/web/integrazioni-manuali, mzlab/web/integrazioni-campione, mzlab/web/integrazioni-tracce, mzlab/web/panel-names
import csv, io, os, sys, tempfile
from pathlib import Path
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
import numpy as np
sys.path.insert(0, str(ROOT / "tools")); import dati_sintetici as ds

step = steps = Steps()
D = Path(tempfile.mkdtemp(prefix="manint_csv_"))
ds.full_scan(D / "scan, one.mzML", 0, np.random.default_rng(11)); ds.mrm(D / "std.mzML", 90000.0, np.random.default_rng(12), 1); ds.hr_series(D / "hr.mzML", np.random.default_rng(13), [(364.1, 5.0, 0.06, 1e6)])
r = Run(port=8894, wd="/tmp/wd_manint_csv")
# integrates the tallest peak of the first series of the panel `p`, in the file shown
PEAK = "(p => { setActive(p); p.imode = null; p.intf = 'all'; const s = p._a.sr[0]; let k = 0; s.y.forEach((v, i) => { if (v > s.y[k]) k = i; }); intTargets(p, s.x[k], null).forEach(q => autoInt(p, q, s.x[k])); })(E.panels.find(p => p.type === '%s' && p._a && p._a.sr && p._a.sr.length))"
try:
    with sync_playwright() as p:
        pg = r.page(p); errs = r.errs
        pg.context.grant_permissions(["clipboard-read", "clipboard-write"])

        def panel(kind):
            wait_for_js(pg, "E.pending.length === 0 && E.panels.some(p => p.type === '%s' && p._a && p._a.sr && p._a.sr.length)" % kind, timeout=60000)

        def load(f, n):
            pg.set_input_files("#pick", [str(f)])
            wait_for_js(pg, f"E.files.length >= {n} && E.pending.length === 0", timeout=60000); ready(pg)

        def table(text, sep=","):
            """The table of an export: no provenance line, one dictionary per row, every row as long as the header."""
            head, *body = list(csv.reader(io.StringIO("".join(l for l in text.splitlines(True) if not l.startswith("# "))), delimiter=sep))
            assert len(set(head)) == len(head) and all(len(b) == len(head) for b in body), (head, body[:2])
            return [dict(zip(head, b)) for b in body]

        def exports():
            """The rows of the CSV button; the copy button and «Copy peak list» give the same ones."""
            n = pg.locator("#manint-b tbody tr").count(); assert n and f"({n})" in pg.inner_text("#manint-h"), n
            with pg.expect_download() as d: pg.click("#manint [data-dl]")
            assert d.value.suggested_filename == "manual-integrations.csv"
            text = Path(d.value.path()).read_text(encoding="utf-8"); rows = table(text)
            assert text.startswith("# mzLab ") and len(rows) == n, (n, text[:300])
            pg.evaluate("navigator.clipboard.writeText('x')")      # the table of the step before is still there, and the wait below would accept it
            pg.click("#manint [data-copy]"); wait_for_js(pg, "navigator.clipboard.readText().then(s => s.includes('apex_rt_min'))")
            copied = table(pg.evaluate("navigator.clipboard.readText()"), "\t")
            assert [(c["channel"], c["sample"], c["area"]) for c in copied] == [(c["channel"], c["sample"], c["area"]) for c in rows], copied
            pg.evaluate("navigator.clipboard.writeText('x')")
            assert pg.evaluate("MANINT.copyList(200, 200)") is True
            assert table(pg.evaluate("navigator.clipboard.readText()"), "\t") == [{k: v for k, v in c.items()} for c in rows]
            return rows, text

        def traces():
            load(D / "scan, one.mzML", 1); panel("chrom")
            pg.evaluate("addPanel('xic', {traces: [{id: E.seq++, mz: 364.4, w: 0.5, label: 'm/z 364'}]})")
            panel("xic")
            name = pg.evaluate("plotName(E.panels.find(p => p.type === 'xic'))")
            assert name.startswith("XIC_m-z363.9-364.9_"), name      # a unit window is named by its edges, not by a centre nobody typed
            pg.evaluate(PEAK % "chrom"); pg.evaluate(PEAK % "xic")
            wait_for_js(pg, "window.MANTR && MANTR.count() === 2 && document.querySelectorAll('#manint-x tbody tr').length === 2", timeout=60000)
            rows, text = exports()
            assert {c["sample"] for c in rows} == {"scan, one"} and all(c["panel"] and float(c["area"]) > 0 for c in rows), rows
            assert text.split("\n", 1)[1] == pg.evaluate("MANTR.csv()")      # the engine's bytes
        step("only traces: the CSV, the copy and «Copy peak list» have a row for each one", traces)

        def both():
            load(D / "std.mzML", 2)
            pg.evaluate("E.panels.some(p => p.type === 'mrm') || addPanel('mrm', {imode: 'man', intf: 'all', intfFixed: true})")
            box = pg.locator("#flst .fgh", has_text="MRM").locator("input.gall"); box.wait_for(timeout=60000)
            if not box.is_checked(): box.click()
            panel("mrm")
            pg.evaluate("(f => { f.type = 'standard'; f.conc = 5; f.cunit = 'ppm'; })(E.files.find(f => f.file === 'std.mzML'))")
            assert pg.evaluate("SAMPLES.kindOf(E.files.find(f => f.file === 'std.mzML'))") in ("std", "calibration")
            pg.evaluate(PEAK % "mrm")
            wait_for_js(pg, "!!MANINT.state().csv && MANTR.count() === 2 && document.querySelectorAll('#manint-b table').length === 2", timeout=60000)
            # The baseline is near the panel bottom. Each endpoint action must be reachable there.
            anchor = pg.locator(".iep.anc:not([hidden])").first
            anchor.scroll_into_view_if_needed()
            anchor.focus()
            pg.keyboard.press("Shift+F10")
            items = pg.locator(".iep-menu [role=menuitemradio]")
            items.first.wait_for()
            assert items.count() == 3
            assert items.evaluate_all("""buttons => buttons.every(b => {
                const r = b.getBoundingClientRect();
                return document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2) === b;
            })"""), "endpoint menu clipped by the panel or viewport"
            pg.keyboard.press("Escape")
            assert not items.count() and anchor.evaluate("b => document.activeElement === b")
            rows, _ = exports()
            mrm = [c for c in rows if c["sample"] == "std"]; tr = [c for c in rows if c["sample"] == "scan, one"]
            assert mrm and len(tr) == 2 and rows == mrm + tr, rows
            assert all(">" in c["channel"] and not c["panel"] and (c["conc"], c["conc_unit"]) == ("5", "ppm") for c in mrm), mrm
            assert all(c["panel"] and not c["conc"] for c in tr), tr
            # one number per file: the two engine tables both start from 0
            assert len({c["sample_id"] for c in mrm}) == len({c["sample_id"] for c in tr}) == 1 and mrm[0]["sample_id"] != tr[0]["sample_id"], rows
        step("traces and transitions: one table with the rows of both", both)

        def transitions():
            pg.evaluate("E.panels.filter(p => p.type !== 'mrm' && p.ints && p.ints.length).forEach(p => { delInts(p, [...p.ints]); draw(p); })")
            wait_for_js(pg, "MANTR.count() === 0 && document.querySelectorAll('#manint-b table').length === 1", timeout=60000)
            _, text = exports()
            assert text.split("\n", 1)[1] == pg.evaluate("MANINT.state().csv")
            assert " · file=std · " in text.split("\n", 1)[0], text[:200]      # the file of the rows, not the other one still open
        step("only transitions: the engine's bytes", transitions)
        def other_world():
            """The table follows each change of the list of files: with fewer files than the place its rows were made for, it still knows their sample."""
            pg.set_input_files("#pick", [str(D / "hr.mzML")])
            wait_for_js(pg, "UPBUSY === 0 && OPENNOW.busy() === 0 && !document.querySelector('#hrmix').hidden", timeout=60000)
            assert max(pg.evaluate("MANINT.state().ks")) >= 1, "the rows are not of the first file: the check would prove nothing"
            show_table(pg); pg.click("#hrmix-hr")
            wait_for_js(pg, "OPENNOW.busy() === 0 && OPENNOW.world() === true && E.files.length === 1", timeout=60000); hold(pg, 1500)
            assert pg.evaluate("!document.querySelector('#errbox') || document.querySelector('#errbox').hidden || !document.querySelector('#errbox').innerText.trim()"), pg.evaluate("document.querySelector('#errbox').innerText")
        step("high resolution after a standard with a concentration: no error", other_world)
        bad = [e for e in errs if e[0] in ("pageerror", "console.error")]
        step("no page errors", lambda: (_ for _ in ()).throw(AssertionError(bad[:3])) if bad else None)
finally:
    r.close()
for s in steps: print("  ", s)
