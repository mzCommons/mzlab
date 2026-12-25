"""Flow «This browser» centroids low-resolution profile mzML itself (spectra.centroid -> rb.flowCentroid, the engine call of Settings; flow/lazy/flow-live-jobs.js): the «Feature table» plan on two profile P_FullMass files runs to the end,
no job is blocked by platform.computer, MZLAB_LR_MISS stays empty and series.mzfeat is the file of `mzlab-cli flow run`, byte for byte; a second run reuses the copy; the «Feature table» of the map does it at its first run too. A
high-resolution profile file gives the MS2 spectra of `flow run` (centroid, then spectra.ms2). Decoy: a file of centroids is «already centroided» and makes no copy. Builds the site and the .wasm of mzFinder (needs cargo, wasm-bindgen, python3 and numpy: SKIP without). Run from the repo root: python3 tests_e2e/e2e_flow_centroid_web.py"""
# covers: flow/lazy/flow-live
import hashlib, json, os, shutil, subprocess, sys, tempfile, threading, urllib.request
from pathlib import Path
from playwright.sync_api import sync_playwright
HERE = Path(__file__).resolve().parent; ROOT = HERE.parent
sys.path.insert(0, str(ROOT / "tools")); sys.path.insert(0, str(HERE)); import lib  # noqa: F401  (patches wait_for_function for the CSP)

steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e)[:900]))

try: import numpy as np
except ImportError: print("SKIP numpy is needed for the synthetic files"); sys.exit(0)
if not (shutil.which("cargo") and shutil.which("wasm-bindgen")):
    print("SKIP cargo and wasm-bindgen are needed to build crates/mzlab-feat-wasm"); sys.exit(0)
import dati_sintetici as ds

tmp = Path(tempfile.mkdtemp(prefix="flow_cen_web_"))
site = tmp / "site"; env = dict(os.environ, RUNNER_TEMP=str(tmp / "rt"))
subprocess.run([sys.executable, str(ROOT / "tools" / "build_site.py"), "--out", str(site)], check=True)
from lib_sito import add_wasm; add_wasm(site)
from lib import build_feat; build_feat(site / "static", env)
run = tmp / "run"; run.mkdir()
rng = np.random.default_rng(5)
NAMES = ["P_FullMass-t0.mzML", "P_FullMass-t15.mzML"]
for n, t in zip(NAMES, (0, 15)): ds.full_scan_profile(run / n, t, rng)
hr = tmp / "hr"; hr.mkdir(); ds.hr_dda(hr / "HR_profile.mzML", np.random.default_rng(31), "exploris", profile=True)
cen = tmp / "cen"; cen.mkdir(); ds.full_scan(cen / "C_FullMass-t0.mzML", 0, np.random.default_rng(7))

# the Feature table plan, the files of the series as the source of its first step
BUILD = """(names) => {
  const S = document.querySelector('.flx-list').__flow, p = FLOW.exportPlan(FLOW.templatePlan(S.reg, FLOW.TEMPLATES.find(t => t.id === 'table')));
  const mz = p.inputs.find(i => i.type === 'mzml' || i.type === 'raw');
  p.steps.filter(s => s.in.source && [].concat(s.in.source)[0] === 'file:' + mz.name).forEach(s => { s.in.source = names.map(n => 'file:' + n); });
  p.inputs = names.map(n => ({ name: n, sha256: '', type: mz.type })).concat(p.inputs.filter(i => i !== mz));
  return p;
}"""
RUN = """async (plan) => {
  const S = document.querySelector('.flx-list').__flow, ev = [], on = e => ev.push(e.detail);
  S.plan.inputs = JSON.parse(JSON.stringify(plan.inputs)); S.plan.steps = JSON.parse(JSON.stringify(plan.steps));
  document.addEventListener('flow:web-step', on);
  try { await FLOW.runners.web.run(S); return { ev }; }
  catch (e) { return { ev, err: { key: e.key, params: e.params, msg: String(e && e.message || e) } }; }
  finally { document.removeEventListener('flow:web-step', on); }
}"""
READ = """async () => { const d = await (await (await navigator.storage.getDirectory()).getDirectoryHandle('mzlab')).getDirectoryHandle('flow'); return Array.from(new Uint8Array(await (await (await d.getFileHandle('series.mzfeat')).getFile()).arrayBuffer())); }"""
CENS = """async () => { let d = await navigator.storage.getDirectory(); d = await (await d.getDirectoryHandle('mzlab')).getDirectoryHandle('idx'); const out = []; for await (const [n, h] of d.entries()) if (/\\.cen\\.(mzidx|key)$/.test(n)) { const f = await h.getFile(); out.push([n, f.size, f.lastModified]); } return out.sort(); }"""
# a list of the files that is asked for while the copies are being made, and has none of them, is given once they are all there
LATE = """async () => {
  const rb = await MZLAB_RUST_READY, make = rb.flowCentroid; let making = 0; window.HELD = 0;
  rb.flowCentroid = Object.assign(async (...a) => { making++; await new Promise(r => setTimeout(r, 300)); return make(...a); }, make);
  await QTOOLS.ensure(); const { F } = await QTOOLS.flowBoot(QTOOLS.ctx); F.goLate(); await F.whenLate;
  const kit = F.runners.web.kit, list = kit.listIdx, copies = f => f.filter(i => i.cen).length;
  kit.listIdx = async () => {
    const r = await list();
    if (making && !copies(r)) { window.HELD++; while (copies(await list()) < r.length) await new Promise(r => setTimeout(r, 20)); await new Promise(r => setTimeout(r, 500)); }
    return r;
  };
}"""
# the jobs route gives the state only: the reason a job is blocked is in its last event
JOBS = """async () => { const S = document.querySelector('.flx-list').__flow, c = S.plan.steps.find(s => String(s.step).split('@')[0] === 'spectra.centroid');
  if (!c) return null;
  const ask = async op => (await (await fetch('api/flow/sched/' + op, { method: 'POST', body: '{"since":0}' })).json()), ev = await ask('events');
  return (await ask('jobs')).filter(j => j.instance === c.id).map(j => { const e = ev.filter(e => e.kind === 'job' && e.instance === j.instance && e.item === j.item).pop(); return [j.item, j.state, (e && e.blocked_by) || '']; }); }"""
# the temporary index of a centroid copy, gone between the listing of the folder and the reading of its size
GONE = """async () => {
  const kit = FLOW.runners.web.kit, names = async () => (await kit.listIdx()).map(f => f.name), P = FileSystemFileHandle.prototype, get = P.getFile, gone = "a.mzML.cen-tmp.mzML.mzidx";
  let d = await navigator.storage.getDirectory(); for (const p of ["mzlab", "idx"]) d = await d.getDirectoryHandle(p);
  const before = await names();
  await d.getFileHandle(gone, { create: true });
  P.getFile = function () { return this.name === gone ? Promise.reject(new DOMException("gone", "NotFoundError")) : get.call(this); };
  try { return [before, await names()]; } finally { P.getFile = get; await d.removeEntry(gone); }
}"""
def open_flow(pg):
    pg.wait_for_selector('#nav button[data-v="flow"]', timeout=120000); pg.click('#nav button[data-v="flow"]')
    pg.wait_for_function("window.FLOW && FLOW.runners && FLOW.runners.web && document.querySelector('.flx-list') && document.querySelector('.flx-list').__flow", timeout=120000)
def fresh(b, files, flow=True):
    pg = b.new_context(viewport={"width": 1280, "height": 900}, reduced_motion="reduce").new_page()
    pg.add_init_script("try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');localStorage.setItem('mzlab.panels.side_by_side.hint','1');localStorage.setItem('mzlab.admin','1');}catch(_){}")
    pg.on("pageerror", lambda e: errs.append(str(e) + " " + str(getattr(e, "stack", ""))[:400]))
    pg.on("console", lambda m: errs.append(m.text) if m.type == "error" and "GL Driver" not in m.text else None)
    pg.goto(URL); pg.wait_for_selector("#drop", timeout=120000); pg.wait_for_function("window.QTOOLS", timeout=120000)
    lib.stage(pg, files); lib.ready(pg)
    if flow: open_flow(pg)
    return pg

PORT = lib.free_port()
srv = subprocess.Popen([sys.executable, str(HERE / "servi.py"), str(PORT), str(site)], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
errs = []
URL = f"http://127.0.0.1:{PORT}/"
for _ in range(100):
    try: urllib.request.urlopen(URL, timeout=2); break
    except OSError: threading.Event().wait(0.2)
try:
    with sync_playwright() as p:
        b = p.chromium.launch()
        pg = fresh(b, [run / n for n in NAMES]); plan = pg.evaluate(BUILD, NAMES)
        (run / "plan.json").write_text(json.dumps(plan)); out = run / "out"
        nat = subprocess.run(["cargo", "run", "--release", "-q", "-p", "mzlab-cli", "--", "flow", "run", str(run / "plan.json"), "--in", str(run), "--out", str(out)], cwd=ROOT, capture_output=True, text=True)
        assert nat.returncode == 0, nat.stderr[-1500:]

        def first():
            r = pg.evaluate(RUN, plan); assert not r.get("err"), (r.get("err"), r["ev"][-4:])
            assert not [e for e in r["ev"] if "platform.computer" in json.dumps(e)], r["ev"]
            jobs = pg.evaluate(JOBS); assert jobs and all(j[1] in ("done", "cached", "reused") and not j[2] for j in jobs), jobs
            assert len(pg.evaluate(CENS)) == 4, pg.evaluate(CENS)      # a .cen.mzidx and a .cen.key for each of the two files
            web = bytes(pg.evaluate(READ)); tables = {t.name: t.read_bytes() for t in sorted(out.glob("*.mzfeat"))}
            # the plan aligns and then fills the gaps: flow run writes both tables, the page keeps the filled one in series.mzfeat
            assert len(web) > 100 and tables.get("gapfill.mzfeat") == web, (len(web), {n: len(b) for n, b in tables.items()})
            # each file is named with the SHA-256 of its copy and, beside it, the one of the file the user has: the samples of the series match by it
            meta = json.loads(web[16:16 + int.from_bytes(web[8:16], "little")])
            for i, n in zip(meta["inputs"], NAMES, strict=True):
                sha = hashlib.sha256((run / n).read_bytes()).hexdigest(); assert i["name"] == n and i["original"] == sha != i["sha256"], (i, sha)
        step("two low-resolution profile files: the browser centroids them, no job waits for the desktop app, series.mzfeat is the file of flow run", first)

        def again():
            made = pg.evaluate(CENS); assert len(made) == 4 and all(size for _, size, _ in made), ("a copy without its key is made again at every run", made)
            r = pg.evaluate(RUN, plan); assert not r.get("err"), r.get("err")
            assert pg.evaluate(CENS) == made, ("the copies were made again", made, pg.evaluate(CENS))
        step("a second run takes the copies it made", again)
        def vanished():
            before, now = pg.evaluate(GONE); assert len(before) == 2 and now == before, (before, now)
        step("an index that goes away while the folder is read does not hide the others", vanished)
        step("no request was left unserved by the engine", lambda: (lambda m: m == [] or (_ for _ in ()).throw(AssertionError(m)))(pg.evaluate("window.MZLAB_LR_MISS || []")))
        pg.context.close()

        # the same table from the panel of the map, on a page that never opened the Flow view: the copies do not exist before the first run
        def map_panel(late=False):
            q = fresh(b, [run / n for n in NAMES], flow=False); assert q.locator(".flx-list").count() == 0
            if late: q.evaluate(LATE)
            q.click("#np-map"); q.wait_for_selector(".pnl.map [data-mz=ftab]", state="attached"); lib.frames(q, 30)
            # the controls that do not fit the header are in its «⋯» (panel-header.js): how many depends on the fonts of the computer
            if not q.locator(".pnl.map [data-mz=ftab]").is_visible(): q.click('.pnl.map [data-a="more"]')
            q.click(".pnl.map [data-mz=ftab]"); q.wait_for_selector(".pnl.map .mzft-t tbody tr")
            q.click(".pnl.map [data-ft=run]")
            q.wait_for_function("/^Done|stopped|fail|error|not start/i.test((document.querySelector('.pnl.map .mzft-s') || {}).textContent || '')", timeout=240000)
            said = q.inner_text(".pnl.map .mzft-s"); assert said.startswith("Done"), (said, q.inner_text(".pnl.map .mzft-l"))
            assert len(q.evaluate(CENS)) == 4 and len(q.evaluate(READ)) > 100, q.evaluate(CENS)
            assert not late or q.evaluate("window.HELD"), "no list was asked for while the copies were being made: this step tests nothing"
            q.context.close()
        step("the first run of the map's Feature table centroids the files and reaches the table, the Flow view never opened", map_panel)
        step("a list of the files read before the copies were made does not hide them from the detection", lambda: map_panel(late=True))

        def hr_ms2():
            pl = {"format": "mzflow/2", "inputs": [{"name": "HR_profile.mzML", "type": "mzml", "sha256": ""}], "steps": [{"id": "cen", "step": "spectra.centroid@1", "in": {"source": ["file:HR_profile.mzML"]}, "params": {}},
                {"id": "ms2", "step": "spectra.ms2@1", "in": {"source": ["cen.mzml"]}, "params": {}}]}
            (hr / "plan.json").write_text(json.dumps(pl))
            r = subprocess.run(["cargo", "run", "--release", "-q", "-p", "mzlab-cli", "--", "flow", "run", str(hr / "plan.json"), "--in", str(hr), "--out", str(hr / "out")], cwd=ROOT, capture_output=True, text=True)
            assert r.returncode == 0, r.stderr[-1500:]
            q = fresh(b, [hr / "HR_profile.mzML"]); got = q.evaluate(RUN, pl); assert not got.get("err"), got
            jobs = q.evaluate(JOBS); assert jobs and jobs[0][1] == "done" and not jobs[0][2], jobs
            text = q.evaluate("FLOW.live.state().files.get('ms2').text"); assert "BEGIN IONS" in text and text == (hr / "out" / "ms2.mgf").read_text(), text[:300]
            q.context.close()
        step("a high-resolution profile file: centroid and spectra.ms2 run in the browser, the MGF is the file of flow run", hr_ms2)

        def decoy_centroid():
            q = fresh(b, [cen / "C_FullMass-t0.mzML"]); pl = q.evaluate(BUILD, ["C_FullMass-t0.mzML"]); q.evaluate(RUN, pl)
            jobs = q.evaluate(JOBS); assert jobs and jobs[0][1] in ("cached", "done", "reused") and not jobs[0][2], jobs
            assert q.evaluate(CENS) == [], q.evaluate(CENS)
            q.context.close()
        step("decoy: a file of centroids is already centroided and makes no copy", decoy_centroid)
        b.close()
finally:
    srv.terminate(); shutil.rmtree(tmp, ignore_errors=True)
for s in steps: print(s)
print("page errors:", errs)
sys.exit(1 if any(s[1] != "ok" for s in steps) or errs else 0)
