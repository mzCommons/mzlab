"""A work saved by a published version opens again: every tests/data/saved_work/VERSION.zip is the copy that version wrote with one file of each maker open, VERSION-hr.zip the same with a timsTOF run (tools/saved_work.py), with types,
times, concentrations, a label, the peaks of the program and windows drawn by hand. A new browser restores the copy, the files are opened again from the disk, and every value is back on its
file; saved again, the work names the files as this version does. A file with the same name and other content still takes nothing from a work of now. Add the work of each release, never change one."""
# covers: mzlab/web/file-index.js, mzlab/web/samples.js, mzlab/web/samples-doc.js, mzlab/web/session-away.js, mzlab/web/lr-sessione.js, mzlab/web/importa-dati.js, tools/saved_work.py
import json, os, sys, tempfile, zipfile; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from pathlib import Path
from lib import *
import lib
sys.path.insert(0, str(ROOT / "tools"))
import saved_work as sw
lib.AUTO_TIMES = False      # the times are what this test is about
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e)[:900]))
FILES = "Object.fromEntries(NB.session.map(e => [e.file, [e.kind, e.time_min, e.concentration, e.concentration_unit]]))"
AREAS = "NB.ui.panels.flatMap(p => (p.ints || []).map(i => [p.type, i.file, i.ion, i.a, i.b, i.area]))"
def saved(z):
    """What the work says, read from the copy itself: the entries of the files, the integrations, the label."""
    nb = json.loads(next(x["value"] for x in json.loads(z.read("indexeddb/kv.json")) if x["key"] == "notebook"))
    return ({e["file"]: [e["kind"], e["time_min"], e["concentration"], e["concentration_unit"]] for e in nb["session"]},
            [[p["type"], i["file"], i["ion"], i["a"], i["b"], i["area"]] for p in nb["ui"]["panels"] for i in p.get("ints") or []], nb["ui"]["files"][0]["label"], nb["memo"])
def reopened(b, base, copy, tmp):
    hr = "-hr" if copy.stem.endswith("-hr") else ""      # the runs of high resolution are a work of their own
    files, ints, label, memo = saved(zipfile.ZipFile(copy))
    assert len(files) >= (2 if hr else 7) and len(ints) >= (2 if hr else 9), "the copy holds too little to prove anything"
    pg = b.new_context(locale="en-US", viewport={"width": 1280, "height": 900}, service_workers="block").new_page(); errs = []; pg.on("pageerror", lambda e: errs.append(str(e)))
    pg.goto(base); wait_for_js(pg, "window.qqReady && window.MZLAB_RUST", 60000)
    pg.set_input_files("#pick", str(copy)); pg.wait_for_selector("#impdlg[open]"); pg.wait_for_selector("#uip-import-go", state="visible")
    with pg.expect_navigation(timeout=60000): pg.click("#uip-import-go")
    wait_for_js(pg, "window.qqReady && window.MZLAB_RUST", 60000)
    sw.give(pg, sw.unpack(tmp, hr))
    try: wait_for_js(pg, f"E.panels.flatMap(p => p.ints || []).filter(i => Number.isFinite(i.area)).length === {len(ints)}", 30000)
    except TimeoutError: raise AssertionError(f"integrations back: {pg.evaluate('E.panels.map(p => [p.type, (p.ints || []).length])')} of {len(ints)}; files {pg.evaluate('E.files.map(f => [f.file, f.time, f.conc])')}")
    pg.evaluate("async () => { uiSave(true); await nbSave(true); }")
    given = {k.split("#")[0]: v for k, v in files.items() if v[1:3] != [None, None]}; files = {k: given.get(k.split("#")[0], v) for k, v in files.items()}      # the copy has the time or the concentration of a file on one of its parts: now every part has it
    now = pg.evaluate(FILES); assert now == files, {k: (files[k], now.get(k)) for k in files if files[k] != now.get(k)}
    key = lambda r: json.dumps(r[:5]); got = sorted(pg.evaluate(AREAS), key=key); want = sorted(ints, key=key)
    assert [r[:5] for r in got] == [r[:5] for r in want], (got, want)
    # within 0.1 %: the page measures the window again, and a reader may give the counts of a scan with more digits than it did (the TIC of an old ChemStation file)
    far = [(w, g[5]) for g, w in zip(got, want) if abs(g[5] - w[5]) > 1e-3 * abs(w[5])]; assert not far, far
    assert pg.evaluate("[E.files.some(f => f.label === %s), NB.memo]" % json.dumps(label)) == [True, memo]
    old = pg.evaluate("[NB.session.filter(e => e.sha256 !== E.files.find(f => f.file === e.file).sha256).map(e => e.file), E.panels.flatMap(p => p.ints || []).filter(i => i.peakHistory && i.peakHistory.source !== E.files[i.k].sha256).map(i => i.file)]")
    assert old == [[], []], f"still under the identity of the old version: {old}"
    replaced = "() => { const f = E.files.find(x => x.file === %s), e = { ...SAMPLES_DOC.session([f])[0], sha256: 'f'.repeat(64) }; return [e, { ...e, oldId: 1 }].map(s => matchSavedSamples([f], [s]).pairs.size); }" % json.dumps("bruker.mzML#MS1" if hr else "liquid.mzML")
    assert pg.evaluate(replaced) == [0, 1], "a replaced file is refused, one of an old work goes by its name"
    assert not errs, errs; pg.context.close()
r = Run(port=free_port(), wd="/tmp/wd_saved_work")
try:
    with sync_playwright() as p:
        b = p.chromium.launch(); r.b = b
        for copy in sorted(sw.DATA.glob("[0-9]*.zip")):
            step(f"the work of {copy.stem} opens again", lambda: reopened(b, f"http://127.0.0.1:{r.port}/", copy, Path(tempfile.mkdtemp(prefix="saved_work"))))
finally: r.close()
print("\nSTEPS"); [print(" ", s) for s in steps]
sys.exit(1 if not steps or any(not s[1].startswith("ok") for s in steps) else 0)
