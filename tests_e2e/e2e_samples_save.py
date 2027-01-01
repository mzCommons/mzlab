"""One writer and one saving of roles and times (samples/1): an edit in the Data view survives a reload (role, subtype, time, confirmation) and a .mzflow saved and opened again keeps the SHA-256 of its `samples` operation.
Synthetic files with invented names."""
# covers: mzlab/web/shell.js, mzlab/web/samples.js, mzlab/web/samples-doc.js, mzlab/web/samples-table.js, mzlab/web/ruoli-carica.js
import sys, os, json, shutil, tempfile; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import lib
from lib import *
import synth
step = steps = Steps()
NAMES = ["X_t000min", "X_t005min", "X_t030min", "X_t060min", "X_dark-adsorption", "X_blank"]
tmp = Path(tempfile.mkdtemp(prefix="cs_"))
paths = []
for k, n in enumerate(NAMES):
    p = tmp / f"{n}.mzML"; synth.write_full(p, 5 * k, blank=n.endswith("blank"), seed=k); paths.append(str(p))
SNAP = "E.files.filter(f=>!f.gone).map(f=>[f.file, SAMPLES.kindOf(f), f.time??null, f.tconf!==false])"
r = Run(port=8830 + 150, wd="/tmp/wd_samples_save")
try:
    with sync_playwright() as p:
        pg = r.page(p)
        pg.wait_for_selector("#start:not([hidden])", timeout=60000)
        stage(pg, paths)
        pg.click("#opbtn"); ready(pg)
        snap = {}
        def edit_and_reload():
            pg.evaluate("""() => SAMPLES.apply([{file:'X_blank.mzML', role:'blank'}, {file:'X_t005min.mzML', time:7, tconf:true}, {file:'X_t030min.mzML', role:'qc'}, {file:'X_t060min.mzML', time:61, tconf:false}])""")
            snap["a"] = pg.evaluate(SNAP)
            kinds = {x[0]: x for x in snap["a"]}
            assert kinds["X_blank.mzML"][1] == "blank" and kinds["X_t030min.mzML"][1] == "qc" and kinds["X_t005min.mzML"][2] == 7 and kinds["X_t060min.mzML"][3] is False, kinds
            pg.evaluate("uiSave(true)")
            wait_for_js(pg, "fetch('api/notebook').then(r => r.json()).then(j => (j.session || []).some(x => x.file === 'X_t005min.mzML' && x.time_min === 7))")
            pg.reload(); pg.wait_for_function("typeof E !== 'undefined' && E.files.length === 6", timeout=90000); ready(pg)
            after = pg.evaluate(SNAP)
            assert after == snap["a"], ([x for x in after if x not in snap["a"]], [x for x in snap["a"] if x not in after])
        step("an edit survives a reload: role, time, confirmation", edit_and_reload)
        def one_writer():
            nb = pg.evaluate("NB.session")
            assert nb and all(x.get("kind") and "time_min" in x for x in nb) and pg.evaluate("NB._v") == 2, nb[:1]
            assert pg.evaluate("(()=>{try{return Object.keys(JSON.parse(localStorage.getItem('mzlab.qaqc')||'{}').roles||{}).length}catch(e){return 0}})()") == 0, "mzlab.qaqc.roles is not written any more"
            assert pg.evaluate("QAQC.roleOf(E.files.find(f=>f.file==='X_t030min.mzML'))") == "qc"
            pg.evaluate("SAMPLES.apply([{file:'X_t030min.mzML', role:'dark'}])")
            assert pg.evaluate("QAQC.roleOf(E.files.find(f=>f.file==='X_t030min.mzML'))") == "dark" and pg.evaluate("E.files.find(f=>f.file==='X_t030min.mzML').type") == "sample"
            pg.evaluate("SAMPLES.apply([{file:'X_t030min.mzML', role:'qc'}])")
        step("NB.session is samples/1, mzlab.qaqc.roles is empty, the QA/QC follows the table", one_writer)
        identity = dict(experiment_id="trial-a", phase_id="light", reactor_id="r2", condition_id="river",
                        sample_id="s1", injection_id="repeat-2", channel_id="negative", polarity=-1, sub_sample="2")
        def old_documents():
            """A saved project of the old program: role «t0», blank subtypes, a dark with a positive time. It opens as sample at 0, plain blanks and a negative dark."""
            # #6633: a save of the step before, already on its way to the engine, would land after the old project and replace it: write it now and wait for it, then stop the page from saving
            pg.evaluate("async () => { uiSave(true); window.uiSave = window.nbSave = () => {}; await nbQueue; await nbFlight; }")
            def e(file, kind, time=None, blank_kind=None, k=1):
                return {"compound": "", "concentration": None, "file": file, "istd": False, "note": "", "injection_order": k, "replicate": 1, "series": "", "sha256": "", "time": time,
                        "time_confirmed": time is not None, "time_min": time, "kind": kind, "blank_kind": blank_kind, "concentration_unit": None, "time_unit": "min"}
            old = {"_v": 2, "session": [e("X_t000min.mzML", "t0", 0, k=1), e("X_t005min.mzML", "sample", 5, k=2), e("X_t030min.mzML", "sample", 30, k=3), e("X_t060min.mzML", "sample", 60, k=4),
                                        e("X_dark-adsorption.mzML", "dark", 15, k=5), e("X_blank.mzML", "blank", None, "solvent", k=6)]}
            old["session"][3].update(time=1, time_unit="h", **identity)  # still 60 minutes
            pg.evaluate("async (d) => { await fetch('api/notebook', {method: 'POST', body: JSON.stringify(d)}); localStorage.removeItem('mzlab.qaqc'); }", old)
            pg.reload(); pg.wait_for_function("typeof E !== 'undefined' && E.files.length === 6", timeout=90000); ready(pg)
            got = {x[0]: x for x in pg.evaluate(SNAP)}
            assert got["X_t000min.mzML"][1] == "sample" and got["X_t000min.mzML"][2] == 0, got
            assert got["X_blank.mzML"][1] == "blank" and pg.evaluate("E.files.every(f => f.sub == null)"), got
            assert got["X_dark-adsorption.mzML"][1] == "dark" and got["X_dark-adsorption.mzML"][2] == -15, got
            assert "-1" not in str(got["X_t005min.mzML"]) and got["X_t005min.mzML"][2] == 5, got
            ent = {x["file"]: x for x in pg.evaluate("SAMPLES_DOC.session(E.files.filter(f => !f.gone))")}
            assert ent["X_t000min.mzML"]["kind"] == "sample" and ent["X_blank.mzML"]["blank_kind"] is None and ent["X_dark-adsorption.mzML"]["time_min"] == -15, ent
            table = pg.evaluate("loadScript('samples-io.js').then(() => SAMPLE_IO.text(SAMPLES.files()))").splitlines()
            head = next(l for l in table if not l.startswith("#")).split("\t")
            assert "blank_type" not in head and "blank_kind" not in head, "the old subtype of the blank is not written"
        step("a project with t0, blank:solvent and a positive dark time opens as sample at 0, blank and negative dark", old_documents)
        def saved_units():
            read = "SAMPLES_DOC.doc(E.files).samples.find(s => s.file === 'X_t060min.mzML')"
            def measurement():
                item = pg.evaluate(read)
                assert {k: item.get(k) for k in identity} == identity, item
                return item["time"], item["time_unit"], item["time_min"]
            assert measurement() == (1, "h", 60), measurement()
            show_table(pg)
            field = pg.locator('#flist tr[data-nm="X_t060min.mzML"] input[data-k=time]')
            field.fill("42"); field.press("Enter")
            wait_for_js(pg, read + ".time_min === 42")
            assert measurement() == (42, "min", 42), measurement()
            pg.evaluate("document.activeElement.blur()"); pg.keyboard.press("Control+z")
            wait_for_js(pg, read + ".time_min === 60")
            assert measurement() == (1, "h", 60), measurement()
            pg.click("#samptab")
        step("saved time units survive reload and undo without overriding a changed time", saved_units)
        def mzflow():
            pg.evaluate("SAMPLES.apply([{file:'X_blank.mzML', role:'blank'}, {file:'X_t030min.mzML', role:'qc'}, {file:'X_t005min.mzML', time:6, tconf:true}, {file:'X_dark-adsorption.mzML', time:40}])")
            assert pg.evaluate("E.files.find(f => f.file === 'X_dark-adsorption.mzML').time") == -40, "a positive time written in a dark is read as negative"
            with pg.expect_download() as d: pg.evaluate("() => WORKFLOW.export()")
            wf = json.load(open(d.value.path(), encoding="utf-8"))
            ops = [o for o in wf["operations"] if o.get("op") == "samples"]
            assert len(ops) == 1 and ops[0]["schema"] == "samples/1" and len(ops[0]["sha256"]) == 64 and len(ops[0]["samples"]) == 6, ops
            before = pg.evaluate(SNAP)
            pg.evaluate("SAMPLES.apply([{file:'X_blank.mzML', role:'sample'}, {file:'X_t030min.mzML', role:'sample'}, {file:'X_t005min.mzML', time:9, tconf:false}])")
            assert pg.evaluate(SNAP) != before
            assert pg.evaluate("(wf) => WORKFLOW.applyWorkflow(wf, 't.mzflow')", wf) is True
            assert pg.evaluate(SNAP) == before, (pg.evaluate(SNAP), before)
            with pg.expect_download() as d2: pg.evaluate("() => WORKFLOW.export()")
            wf2 = json.load(open(d2.value.path(), encoding="utf-8"))
            ops2 = [o for o in wf2["operations"] if o.get("op") == "samples"]
            assert len(ops2) == 1 and ops2[0]["sha256"] == ops[0]["sha256"] and ops2[0]["samples"] == ops[0]["samples"], (ops2[0]["sha256"], ops[0]["sha256"])
        step(".mzflow saved and opened again: the SHA-256 of the operation samples does not change", mzflow)
        def sorted_identity():
            session = pg.evaluate("SAMPLES_DOC.session(E.files)")
            pair = dict(identity, injection_id="repeat-1")
            channels = [dict(pair, channel_id="positive", polarity=1), pair, identity]
            for row, ids in zip(session[1:4], channels):
                row.update(ids, kind="sample", time=60, time_unit="min", time_min=60, time_confirmed=True)
            pg.evaluate("""async session => {
                uiSave(true);
                window.uiSave = window.nbSave = () => {};
                await nbQueue; await nbFlight;
                await fetch('api/notebook', {method:'POST', body:JSON.stringify({_v:2, session})});
            }""", session)

            def reopen():
                pg.reload()
                pg.wait_for_function("typeof E !== 'undefined' && E.files.length === 6", timeout=90000)
                ready(pg)
                show_table(pg)

            def records():
                return pg.evaluate("SAMPLES_DOC.session(E.files)")

            reopen()
            before = records()
            assert [r["file"] for r in before] == [r["file"] for r in session]
            for item, ids in zip(before[1:4], channels):
                assert {k: item.get(k) for k in ids} == ids, item
            rows = pg.locator("#flist tr[data-nm]")
            order = rows.evaluate_all("rows => rows.map(r => r.dataset.nm)")
            button = pg.locator('#flist [data-colsort="time"]')
            button.press("Enter")
            button.press("Space")
            assert rows.evaluate_all("rows => rows.map(r => r.dataset.nm)") != order
            assert records() == before
            target = before[2]["file"]
            field = pg.locator(f'#flist tr[data-nm="{target}"] input[data-k=time]')
            field.fill("41")
            field.press("Enter")
            wait_for_js(pg, "SAMPLES_DOC.session(E.files)[2].time_min === 41")
            changed = records()
            assert [r["time_min"] for r in changed[1:4]] == [60, 41, 60]
            for item, original in zip(changed, before):
                for key in (*identity, "file", "injection_order"):
                    assert item.get(key) == original.get(key), (key, item)
            pg.evaluate("uiSave(true)")
            wait_for_js(pg, "fetch('api/notebook').then(r => r.json()).then(j => j.session[2].time_min === 41)")
            pg.evaluate("document.activeElement.blur()")
            pg.keyboard.press("Control+z")
            wait_for_js(pg, "SAMPLES_DOC.session(E.files)[2].time_min === 60")
            assert records() == before
            pg.evaluate("async () => { uiSave(true); await nbQueue; await nbFlight; }")
            reopen()
            assert records() == before
        step("sorted edits preserve paired channels and reinjection order through undo and reload", sorted_identity)
finally:
    r.close(); shutil.rmtree(tmp, ignore_errors=True)
bad = [s for s in steps if s[1] != "ok"]
for n, s in steps: print(("OK   " if s == "ok" else "FAIL ") + n + ("" if s == "ok" else "  -> " + s))
errs = [e for e in r.errs if e[0] in ("pageerror",)]
print("page errors:", errs)
sys.exit(1 if bad or errs else 0)
