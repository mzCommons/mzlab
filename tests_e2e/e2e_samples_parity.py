"""The sample table of one case (tests/data/samples_parity/case.json) in the page: the experiments, times, replicate sets and findings are those the CLI
(tests/test_samples_parity.py) and the app (crates/mzlab-desktop/tests/parity_samples_table.rs) give, for two orders of the files, and stay the same after
sorting the table, a save and reload, and an edit undone."""
# covers: mzlab/web/ruoli-carica.js, mzlab/web/samples-doc.js, mzlab/web/samples.js, mzlab/web/conversione.js
import os, shutil, sys, tempfile; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import lib
from lib import *
import samples_parity_case as case
lib.AUTO_TIMES = False       # the file without a time stays without one
step = steps = Steps()
tmp = Path(tempfile.mkdtemp(prefix="sp_"))
files = case.write(tmp)
paths = [f["path"] for f in case.CASE["files"]]
DOC = "SAMPLES_DOC.doc(SAMPLES.files()).samples"
CHECK = """async () => (await fetch('api/samples/check', { method: 'POST', body: JSON.stringify({ samples: SAMPLES_DOC.doc(SAMPLES.files()) }) })).json()"""
SETTLED = "() => !RUOLI.busy() && !OPENNOW.busy() && SAMPLES.files().length === %d && SAMPLES.files().every(f => f.sha256)" % len(paths)
r = Run(port=9004, wd=str(tmp / "wd"))
try:
    with sync_playwright() as p:
        def table(pg):
            entries = pg.evaluate(DOC)
            return case.facts(entries, files), entries

        def open_case(order):
            pg = r.page(p, viewport={"width": 1280, "height": 900})
            pg.wait_for_selector("#start:not([hidden])", timeout=60000)
            stage(pg, [files[k] for k in order])
            wait_for_js(pg, SETTLED, timeout=90000)
            return pg

        def same_as_case(pg):
            facts, entries = table(pg)
            assert facts == case.CASE["samples"], facts
            assert case.replicate_sets(facts) == case.replicate_sets(case.CASE["samples"])
            # the replicates of one set have different numbers
            found = case.by_path(entries, files)
            for members in case.replicate_sets(facts).values():
                assert len({found[m]["replicate"] for m in members}) == len(members), {m: found[m]["replicate"] for m in members}
            answer = pg.evaluate(CHECK)
            assert case.findings(answer["check"]["warnings"], answer["samples"]["samples"], files) == case.CASE["checks"], answer["check"]["warnings"]
            assert all(sorted(e) == case.CASE["keys"] for e in answer["samples"]["samples"])

        def shuffled():
            for order in (paths[::-1], paths[1::2] + paths[::2]):
                pg = open_case(order)
                same_as_case(pg)
                pg.context.close()
        step("shuffled files give the experiments, times, replicate sets and findings of the case", shuffled)

        def kept():
            pg = open_case(paths)
            show_table(pg)
            before = table(pg)[0]
            rows = pg.locator("#flist tr[data-nm]")
            order = rows.evaluate_all("rows => rows.map(r => r.dataset.nm)")
            button = pg.locator('#flist [data-colsort="time"]')
            button.press("Enter")
            button.press("Space")
            assert rows.evaluate_all("rows => rows.map(r => r.dataset.nm)") != order
            assert table(pg)[0] == before
            same_as_case(pg)
            pg.evaluate("async () => { uiSave(true); await nbQueue; await nbFlight; }")
            pg.reload()
            wait_for_js(pg, "() => typeof E !== 'undefined' && E.files.length === %d" % len(paths), timeout=90000)
            ready(pg)
            wait_for_js(pg, SETTLED, timeout=90000)
            same_as_case(pg)
            show_table(pg)
            name = case.by_path(table(pg)[1], files)["one/ExpA_final.mzML"]["file"]
            field = pg.locator(f'#flist tr[data-nm="{name}"] input[data-k=time]')
            field.fill("30")
            field.press("Enter")
            wait_for_js(pg, DOC + ".some(e => e.time_min === 30)")
            assert table(pg)[0]["one/ExpA_final.mzML"] == ["ExpA", "sample", 30]
            pg.evaluate("document.activeElement.blur()")
            pg.keyboard.press("Control+z")
            wait_for_js(pg, "!%s.some(e => e.time_min === 30)" % DOC)
            same_as_case(pg)
            pg.context.close()
        step("a sorted table, a reload and an undone edit keep them", kept)
finally:
    r.close(); shutil.rmtree(tmp, ignore_errors=True)
bad = [s for s in steps if s[1] != "ok"]
for n, s in steps: print(("OK   " if s == "ok" else "FAIL ") + n + ("" if s == "ok" else "  -> " + s))
errs = [e for e in r.errs if e[0] in ("pageerror",)]
print("page errors:", errs)
sys.exit(1 if bad or errs else 0)
