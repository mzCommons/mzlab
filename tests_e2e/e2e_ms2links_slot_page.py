"""The MS2 links reach the MS2 slot of the feature view (MS2-LINK-SLOT-PAGE): on the synthetic fixtures of crates/mzlab-feat/tests/data/ms2links (a table and the ms2links/1
features.ms2_link wrote for it), the Feature table view of the Flow passes the links of the run that made the table (the features.ms2_link step fed by the step holding the table,
matched by the run, not by name) to the table session, says so, and the MS2 slot of row 2 lists the linked file; a links file chosen beside a table opens it with those links, a links
file of another table (another m/z) says err.ms2links.table and the table opens without links. The phone tables page does the same with a links file chosen beside the table.
Builds the site and the .wasm of mzFinder (needs cargo and wasm-bindgen: SKIP without). Run from the repo root: python3 tests_e2e/e2e_ms2links_slot_page.py"""
# covers: flow/lazy/flow-views-features.js, mzlab/web/telefono-tabelle.js, TP_Mine/js/36_feature_qc.js
import json, os, shutil, subprocess, sys, tempfile, threading, urllib.request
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
LINKS = (DATA / "links.json").read_text(encoding="utf-8")
N = len(json.loads(LINKS)["links"])
ROW = json.loads(LINKS)["links"][0]["row"]
tmp = Path(tempfile.mkdtemp(prefix="ms2links_slot_page_"))
other = json.loads(LINKS); other["links"][0]["mz"] += 1.0          # the links of another table: the row has another m/z
OTHER = tmp / "other.json"; OTHER.write_text(json.dumps(other), encoding="utf-8")
site = tmp / "site"; env = dict(os.environ, RUNNER_TEMP=str(tmp / "rt"))
subprocess.run([sys.executable, str(ROOT / "tools" / "build_site.py"), "--out", str(site)], check=True)
from lib_sito import add_wasm; add_wasm(site)  # noqa: E402
from lib import build_feat; build_feat(site / "static", env)  # noqa: E402
data = site / "static" / "dati_ms2links_slot"; data.mkdir()
shutil.copy2(DATA / "table.mzfeat", data / "table.mzfeat")

# the plan of a run: `t` made the table, `m` (features.ms2_link) read it and wrote m.json; the results as the page keeps them after a run
RUN = """async ([text, withRun]) => {
  const S = document.querySelector('.flx-list').__flow, file = new File([await (await fetch('static/dati_ms2links_slot/table.mzfeat')).arrayBuffer()], 'table.mzfeat');
  const item = { type: 'table', label: 'table.mzfeat', file, text: async () => '' };
  S.plan.inputs = [{ name: 'table.mzfeat', sha256: '', type: 'table' }];
  S.plan.steps = [{ id: 't', step: 'features.align@1', in: {}, params: {} }].concat(withRun ? [{ id: 'm', step: 'features.ms2_link@1', in: { table: 't.table' }, params: {} }] : []);
  S.results = { t: [item], ...(withRun ? { m: [{ type: 'report', label: 'm.json', text: async () => text }] } : {}) };
  await FLOW.openResult(item);
}"""
SAY = "document.querySelector('.flx-res .fl-note[role=status]')"
MS2 = """async (row) => {
  const find = sel => document.querySelector('.flx-res')?.querySelector(sel);
  for (let i = 0; i < 200 && !find(`[data-tg="${row}"]`); i++) await new Promise(r => setTimeout(r, 50));      // the view opens again after a file is chosen: its rows come a moment after the note
  const box = document.querySelector('.flx-res');
  box.querySelector(`[data-tg="${row}"]`).click();
  for (let i = 0; i < 200 && !box.querySelector('[role=tab][data-tab=slots]'); i++) await new Promise(r => setTimeout(r, 50));
  box.querySelector('[role=tab][data-tab=slots]').click();
  for (let i = 0; i < 400 && !box.querySelector('.tpsl-card[data-slot=ms2]'); i++) await new Promise(r => setTimeout(r, 50));
  const c = box.querySelector('.tpsl-card[data-slot=ms2]'); return c ? c.textContent : null;
}"""
PORT = lib.free_port()
srv = subprocess.Popen([sys.executable, str(HERE / "servi.py"), str(PORT), str(site)], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
URL = f"http://127.0.0.1:{PORT}/"; errs = []
for _ in range(100):
    try: urllib.request.urlopen(URL, timeout=2); break
    except OSError: threading.Event().wait(0.2)
IPHONE = "Mozilla/5.0 (iPhone; CPU iPhone OS 17_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.0 Mobile/15E148 Safari/604.1"
try:
    with sync_playwright() as p:
        b = p.chromium.launch(); pg = b.new_context(viewport={"width": 1400, "height": 1000}, reduced_motion="reduce").new_page()
        pg.add_init_script("try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');localStorage.setItem('mzlab.panels.side_by_side.hint','1');localStorage.setItem('mzlab.admin','1');}catch(_){}")
        pg.on("pageerror", lambda e: errs.append(str(e)))
        pg.on("console", lambda m: errs.append(m.text) if m.type == "error" and "GL Driver" not in m.text else None)
        pg.goto(URL); pg.wait_for_selector("#drop", timeout=120000)
        pg.wait_for_selector('#nav button[data-v="flow"]', timeout=120000); pg.click('#nav button[data-v="flow"]')
        wait_for_js(pg, "window.PIPEQC && window.PIPET && window.PIPEV && window.FLOW && FLOW.ms2LinksKept && document.querySelector('.flx-list') && document.querySelector('.flx-list').__flow && (FLOW.viewFor('table', { file: {}, label: 'a.mzfeat' }) || {}).id === 'feattable'", timeout=120000)

        def by_run():
            pg.evaluate(RUN, [LINKS, True])
            wait_for_js(pg, SAY + " && " + SAY + ".textContent.includes('rows in')", timeout=60000)
            say = pg.inner_text(".flx-res .fl-note[role=status]"); assert f"MS2 links from m.json: {N} links in the MS2 slot of the rows." in say, say
            t = pg.evaluate(MS2, ROW); assert t and "ms2.mzML · CE" in t and "automatic" in t, t
        step("the Feature table of a run passes the ms2links/1 of its features.ms2_link step: the line says so and the MS2 slot lists the link", by_run)

        def no_run():
            pg.evaluate(RUN, [LINKS, False])
            wait_for_js(pg, SAY + " && " + SAY + ".textContent.includes('rows in')", timeout=60000)
            say = pg.inner_text(".flx-res .fl-note[role=status]"); assert "MS2 links" not in say, say
            t = pg.evaluate(MS2, ROW); assert t is not None and "ms2.mzML · CE" not in t, t
        step("without a links step in the run nothing is passed: the MS2 slot shows the table alone", no_run)

        def picked_other():
            pg.set_input_files('.flx-res [data-ms2links="pick"]', str(OTHER))
            wait_for_js(pg, SAY + " && " + SAY + ".textContent.includes('were not shown')", timeout=60000)
            say = pg.inner_text(".flx-res .fl-note[role=status]")
            assert "The MS2 links in other.json were not shown. The MS2 links file does not belong to this table: mz" in say, say
            t = pg.evaluate(MS2, ROW); assert t is not None and "ms2.mzML · CE" not in t, t
        step("a links file of another table chosen beside it says err.ms2links.table and the table opens without links", picked_other)

        def picked():
            right = tmp / "links.json"; right.write_text(LINKS, encoding="utf-8")
            pg.set_input_files('.flx-res [data-ms2links="pick"]', str(right))
            wait_for_js(pg, SAY + " && " + SAY + ".textContent.includes('MS2 links from links.json')", timeout=60000)
            t = pg.evaluate(MS2, ROW); assert t and "ms2.mzML · CE" in t, t
        step("the links file of this table chosen beside it reaches the MS2 slot", picked)

        c = b.new_context(viewport={"width": 390, "height": 844}, is_mobile=True, has_touch=True, user_agent=IPHONE); q = c.new_page()
        q.on("pageerror", lambda e: errs.append(str(e)))
        q.goto(URL + "?telefono=1"); q.wait_for_selector("#phone:not([hidden])", timeout=15000)
        q.click("#phtables"); wait_for_js(q, "document.querySelector('#phview input[type=file]')", timeout=60000)
        def phone(files, ok):
            q.set_input_files("#phview input[type=file]", [str(DATA / "table.mzfeat"), *map(str, files)])
            wait_for_js(q, "document.querySelectorAll('#phview .phv-tab').length > 0 && document.querySelector('#phview .phv-sub').textContent", timeout=60000)
            line = q.inner_text("#phview [data-links]")
            if not ok: assert "The MS2 links in other.json were not shown. The MS2 links file does not belong to this table" in line, line; return
            assert f"MS2 links from links.json: {N} links in the MS2 slot." in line, line
            q.fill("#phview input[type=number]", str(ROW)); q.click("#phview .phv-find button"); q.click("#phview .phv-tab[data-slot=ms2]")
            wait_for_js(q, "(document.querySelector('#phview .tpsl-card[data-slot=ms2]:not([hidden])') || {}).textContent?.includes('ms2.mzML · CE')", timeout=30000)
        step("the phone page: a links file of another table chosen with the table says err.ms2links.table", lambda: phone([OTHER], False))
        def phone_ok():
            q.click("#phview .phv-table > .phv-btn"); right = tmp / "links.json"; right.write_text(LINKS, encoding="utf-8")
            q.reload(); q.wait_for_selector("#phone:not([hidden])", timeout=15000); q.click("#phtables"); wait_for_js(q, "document.querySelector('#phview input[type=file]')", timeout=60000)
            phone([right], True)
        step("the phone page: the links file of the table chosen with it reaches the MS2 slot of the row", phone_ok)
        b.close()
finally:
    srv.terminate(); shutil.rmtree(tmp, ignore_errors=True)
for s in steps: print(s)
print("page errors:", errs)
sys.exit(1 if any(s[1] != "ok" for s in steps) or errs else 0)
