"""The pillars reach the link slot of the feature view (PILLARS-SLOT-PAGE): on the synthetic table of crates/mzlab-feat/tests/data/ms2links and a pillars/1 written by hand
in the shape tp.pillars writes (the slot only reads it; its `table.sha256` is the table's), the Feature table view of the Flow passes the pillars of the run that made the table
(the tp.pillars step fed by the step holding the table, matched by the run, not by name) to the table session, says so, and the link slot of the row shows the three pillars;
a pillars file chosen beside the table opens it with those pillars; a pillars file of another table (another SHA-256, or another row count) says err.pillars.table and the
table opens without them. The phone tables page does the same with a pillars file chosen with the table.
Builds the site and the .wasm of mzFinder (needs cargo and wasm-bindgen: SKIP without). Run from the repo root: python3 tests_e2e/e2e_pillars_slot_page.py"""
# covers: flow/lazy/flow-views-features.js, mzlab/web/telefono-tabelle.js, TP_Mine/js/36_feature_qc.js
import hashlib, json, os, shutil, subprocess, sys, tempfile, threading, urllib.request
from pathlib import Path
from playwright.sync_api import sync_playwright
HERE = Path(__file__).resolve().parent; ROOT = HERE.parent
sys.path.insert(0, str(ROOT / "tools")); sys.path.insert(0, str(HERE)); import lib  # noqa: F401  (patches wait_for_function for the CSP)
from lib import wait_for_js  # noqa: E402

steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + type(e).__name__ + " " + " ".join(str(e).split())[:900]))

if not (shutil.which("cargo") and shutil.which("wasm-bindgen")):
    print("SKIP cargo and wasm-bindgen are needed to build the .wasm of the table"); sys.exit(0)

DATA = ROOT / "crates" / "mzlab-feat" / "tests" / "data" / "ms2links"
SHA = hashlib.sha256((DATA / "table.mzfeat").read_bytes()).hexdigest()
LINK = json.loads((DATA / "links.json").read_text(encoding="utf-8"))["links"][0]
ROW, MZ = LINK["row"], LINK["mz"]

def pillars(rows, sha=SHA):
    """A pillars/1 of the shape tp.pillars writes for a table of `rows` rows, with one line on row ROW (the same shape as tests/test_feat_slots_wasm.py)."""
    line = {"id": ROW, "mz": MZ, "rt_min": 5.0, "delta": "+O", "hidden": None, "n_supports": 1,
            "ms2": {"sign": "supports", "reason": "cosine", "ref": None, "cos_mod": 0.8, "entropy": 0.6, "equal": 3, "shifted": 2, "losses": 1},
            "rt": {"sign": "against", "reason": "other_side", "shift_min": 0.9, "observed": "less_polar", "expected": "more_polar", "rules": ["hydroxylation"]},
            "kinetics": {"sign": "no_data", "reason": "no_time_course"}}
    return json.dumps({"schema": "pillars/1", "table": {"name": "table.mzfeat", "sha256": sha, "rows": rows, "interpreted": 1},
                       "parent": {"id": 1, "mz": 250.1, "rt_min": 5.5, "ion_formula": "C10H12NO4", "class": "decreasing", "t_half_min": 12}, "params": {}, "choices": [],
                       "counts": {"by_supports": [0, 1, 0, 0], "by_pillar": {}}, "rows": [line]})

tmp = Path(tempfile.mkdtemp(prefix="pillars_slot_page_"))
site = tmp / "site"; env = dict(os.environ, RUNNER_TEMP=str(tmp / "rt"))
subprocess.run([sys.executable, str(ROOT / "tools" / "build_site.py"), "--out", str(site)], check=True)
from lib_sito import add_wasm; add_wasm(site)  # noqa: E402
from lib import build_feat; build_feat(site / "static", env)  # noqa: E402
data = site / "static" / "dati_pillars_slot"; data.mkdir()
shutil.copy2(DATA / "table.mzfeat", data / "table.mzfeat")

# the plan of a run: `t` (tp.link) made the table, `p` (tp.pillars) read it and wrote p.json; the results as the page keeps them after a run
RUN = """async ([text, withRun]) => {
  const S = document.querySelector('.flx-list').__flow, file = new File([await (await fetch('static/dati_pillars_slot/table.mzfeat')).arrayBuffer()], 'table.mzfeat');
  const item = { type: 'table', label: 'table.mzfeat', file, text: async () => '' };
  S.plan.inputs = [{ name: 'table.mzfeat', sha256: '', type: 'table' }];
  S.plan.steps = [{ id: 't', step: 'tp.link@1', in: {}, params: {} }].concat(withRun ? [{ id: 'p', step: 'tp.pillars@1', in: { tp: 't.tp' }, params: {} }] : []);
  S.results = { t: [item], ...(withRun ? { p: [{ type: 'report', label: 'p.json', text: async () => text }] } : {}) };
  await FLOW.openResult(item);
}"""
SAY = "document.querySelector('.flx-res .fl-note[role=status]')"
LINKSLOT = """async (row) => {
  const find = sel => document.querySelector('.flx-res')?.querySelector(sel);
  for (let i = 0; i < 200 && !find(`[data-tg="${row}"]`); i++) await new Promise(r => setTimeout(r, 50));      // the view opens again after a file is chosen: its rows come a moment after the note
  const box = document.querySelector('.flx-res');
  box.querySelector(`[data-tg="${row}"]`).click();
  for (let i = 0; i < 200 && !box.querySelector('[role=tab][data-tab=slots]'); i++) await new Promise(r => setTimeout(r, 50));
  box.querySelector('[role=tab][data-tab=slots]').click();
  for (let i = 0; i < 400 && !box.querySelector('.tpsl-card[data-slot=link]'); i++) await new Promise(r => setTimeout(r, 50));
  const c = box.querySelector('.tpsl-card[data-slot=link]'); return c ? c.textContent : null;
}"""
PORT = lib.free_port()
srv = subprocess.Popen([sys.executable, str(HERE / "servi.py"), str(PORT), str(site)], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
URL = f"http://127.0.0.1:{PORT}/"; errs = []
for _ in range(100):
    try: urllib.request.urlopen(URL, timeout=2); break
    except OSError: threading.Event().wait(0.2)
IPHONE = "Mozilla/5.0 (iPhone; CPU iPhone OS 17_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.0 Mobile/15E148 Safari/604.1"
SHOWN = ("Link to parent #1", "+O", "1 of 3 pillars support", "MS2 ✓ supports: cosine 0.80", "RT shift ✗ against: 0.90 min", "Kinetics – no data (no time course)")
try:
    with sync_playwright() as p:
        b = p.chromium.launch(); pg = b.new_context(viewport={"width": 1400, "height": 1000}, reduced_motion="reduce").new_page()
        pg.add_init_script("try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');localStorage.setItem('mzlab.panels.side_by_side.hint','1');localStorage.setItem('mzlab.admin','1');}catch(_){}")
        pg.on("pageerror", lambda e: errs.append(str(e)))
        pg.on("console", lambda m: errs.append(m.text) if m.type == "error" and "GL Driver" not in m.text else None)
        pg.goto(URL); pg.wait_for_selector("#drop", timeout=120000)
        pg.wait_for_selector('#nav button[data-v="flow"]', timeout=120000); pg.click('#nav button[data-v="flow"]')
        wait_for_js(pg, "window.PIPEQC && window.PIPET && window.PIPEV && window.FLOW && document.querySelector('.flx-list') && document.querySelector('.flx-list').__flow && (FLOW.viewFor('table', { file: {}, label: 'a.mzfeat' }) || {}).id === 'feattable'", timeout=120000)
        ROWS = pg.evaluate("async () => PIPEV.readFeat(new Uint8Array(await (await fetch('static/dati_pillars_slot/table.mzfeat')).arrayBuffer())).rows")
        GOOD, OTHER_SHA, OTHER_ROWS = tmp / "pillars.json", tmp / "other_sha.json", tmp / "other_rows.json"
        GOOD.write_text(pillars(ROWS), encoding="utf-8"); OTHER_SHA.write_text(pillars(ROWS, "ab" * 32), encoding="utf-8"); OTHER_ROWS.write_text(pillars(ROWS + 1), encoding="utf-8")

        def by_run():
            pg.evaluate(RUN, [GOOD.read_text(encoding="utf-8"), True])
            wait_for_js(pg, SAY + " && " + SAY + ".textContent.includes('rows in')", timeout=60000)
            say = pg.inner_text(".flx-res .fl-note[role=status]"); assert "Pillars from p.json: 1 row in the link slot." in say, say
            t = pg.evaluate(LINKSLOT, ROW); assert t and all(w in t for w in SHOWN), t
        step("the Feature table of a run passes the pillars/1 of its tp.pillars step: the line says so and the link slot shows the three pillars", by_run)

        def no_run():
            pg.evaluate(RUN, [GOOD.read_text(encoding="utf-8"), False])
            wait_for_js(pg, SAY + " && " + SAY + ".textContent.includes('rows in')", timeout=60000)
            say = pg.inner_text(".flx-res .fl-note[role=status]"); assert "Pillars" not in say, say
            t = pg.evaluate(LINKSLOT, ROW); assert t is not None and "pillars support" not in t, t
        step("without a tp.pillars step in the run nothing is passed: the link slot stays empty", no_run)

        def picked_other(f, field):
            pg.set_input_files('.flx-res [data-pillars="pick"]', str(f))
            wait_for_js(pg, SAY + " && " + SAY + ".textContent.includes('were not shown')", timeout=60000)
            say = pg.inner_text(".flx-res .fl-note[role=status]")
            assert f"The pillars in {f.name} were not shown. The pillars file does not belong to this table: {field}" in say, say
            t = pg.evaluate(LINKSLOT, ROW); assert t is not None and "pillars support" not in t, t
        step("a pillars file made for another table (another SHA-256) chosen beside it says err.pillars.table", lambda: picked_other(OTHER_SHA, "sha256"))
        step("a pillars file with another row count chosen beside it says err.pillars.table from the engine", lambda: picked_other(OTHER_ROWS, "rows"))

        def picked():
            pg.set_input_files('.flx-res [data-pillars="pick"]', str(GOOD))
            wait_for_js(pg, SAY + " && " + SAY + ".textContent.includes('Pillars from pillars.json')", timeout=60000)
            t = pg.evaluate(LINKSLOT, ROW); assert t and all(w in t for w in SHOWN), t
        step("the pillars file of this table chosen beside it reaches the link slot", picked)

        c = b.new_context(viewport={"width": 390, "height": 844}, is_mobile=True, has_touch=True, user_agent=IPHONE); q = c.new_page()
        q.on("pageerror", lambda e: errs.append(str(e)))
        def phone(files, ok):
            q.goto(URL + "?telefono=1"); q.wait_for_selector("#phone:not([hidden])", timeout=15000)
            q.click("#phtables"); wait_for_js(q, "document.querySelector('#phview input[type=file]')", timeout=60000)
            q.set_input_files("#phview input[type=file]", [str(DATA / "table.mzfeat"), *map(str, files)])
            wait_for_js(q, "document.querySelectorAll('#phview .phv-tab').length > 0 && document.querySelector('#phview .phv-sub').textContent", timeout=60000)
            line = q.inner_text("#phview [data-links]")
            if not ok: assert "The pillars in other_sha.json were not shown. The pillars file does not belong to this table: sha256" in line, line; return
            assert "Pillars from pillars.json: 1 row in the link slot." in line and "MS2 links" not in line, line
            q.fill("#phview input[type=number]", str(ROW)); q.click("#phview .phv-find button"); q.click("#phview .phv-tab[data-slot=link]")
            wait_for_js(q, "(document.querySelector('#phview .tpsl-card[data-slot=link]:not([hidden])') || {}).textContent?.includes('1 of 3 pillars support')", timeout=30000)
        step("the phone page: a pillars file of another table chosen with the table says err.pillars.table", lambda: phone([OTHER_SHA], False))
        step("the phone page: of two pillars files the one made for the table (by its SHA-256) reaches the link slot of the row", lambda: phone([OTHER_SHA, GOOD], True))
        b.close()
finally:
    srv.terminate(); shutil.rmtree(tmp, ignore_errors=True)
for s in steps: print(s)
print("page errors:", errs)
sys.exit(1 if any(s[1] != "ok" for s in steps) or errs else 0)
