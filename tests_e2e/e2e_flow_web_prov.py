"""Flow «This browser» prov/1 and run-report/2 (flow-web-prov.js, `record_prov` and `record_run_report` of the engine, `flow_job_meta`): over the five demo full-scan files the browser writes the record of the run of the base chain (index, detection, alignment, gap filling)
that `mzlab-cli flow run` writes of the same plan, apart from the declared fields (times, memory peak, who ran it, reused or not); the files are kept in OPFS and the Report view opens the run-report/2. Then the presets: a high-resolution
pair with a library, a DIA pair (with a library too), a pair in profile and an MRM series, run as a batch in the page: plan.json is the one of `flow batch` byte for byte, prov.json and report.json too apart from the declared fields, the run folder in OPFS holds the outputs of the steps and `flow save` takes it; the same with a molecule, found or absent. Builds the site and the .wasm of mzFinder (needs cargo,
wasm-bindgen and python3: SKIP without). Run from the repo root: python3 tests_e2e/e2e_flow_web_prov.py"""
import base64, hashlib, json, os, shutil, subprocess, sys, tempfile, threading, urllib.request
from pathlib import Path
from playwright.sync_api import sync_playwright
HERE = Path(__file__).resolve().parent; ROOT = HERE.parent
sys.path.insert(0, str(ROOT / "tools")); sys.path.insert(0, str(HERE)); import lib  # noqa: F401  (patches wait_for_function for the CSP)
lib.AUTO_TIMES = False          # the times of the names, as `flow batch` reads them: a time written in the page would be one the user gave

import versione   # the release version the browser and the CLI write into the plan
step = steps = lib.Steps()

if not (shutil.which("cargo") and shutil.which("wasm-bindgen")):
    print("SKIP cargo and wasm-bindgen are needed to build crates/mzlab-feat-wasm"); sys.exit(0)

# the demo files under names that sort like the plan: the browser lists the indexes of OPFS by name, `flow run` takes the order of the plan
NAMES = ["FullScan_t00", "FullScan_t05", "FullScan_t10", "FullScan_t15", "FullScan_t30"]
TIMES = [0, 5, 10, 15, 30]
PLAN = {"format": "mzflow/2", "program": {"name": "mzLab", "version": versione.versioni()["Cargo.toml"]}, "inputs": [{"name": n + ".mzML", "sha256": "", "type": "raw"} for n in NAMES],
        "steps": [{"id": "idx", "step": "index.mzidx@1", "in": {"source": ["file:" + n + ".mzML" for n in NAMES]}},
                  {"id": "det", "step": "features.detect@1", "in": {"index": ["idx.index"]}},
                  {"id": "ali", "step": "features.align@1", "in": {"peaks": ["det.peaks"]}},
                  {"id": "gap", "step": "features.gapfill@1", "in": {"table": "ali.table", "index": ["idx.index"]}}]}

tmp = Path(tempfile.mkdtemp(prefix="flow_web_export_"))
site = tmp / "site"; env = dict(os.environ, RUNNER_TEMP=str(tmp / "rt"))
subprocess.run([sys.executable, str(ROOT / "tools" / "build_site.py"), "--out", str(site)], check=True)
from lib_sito import add_wasm; add_wasm(site)
from lib import build_feat; build_feat(site / "static", env)
run = tmp / "run"; run.mkdir()
for n, t in zip(NAMES, TIMES): shutil.copy2(ROOT / "mzlab" / "web" / "esempi" / ("FullScan-%dmin.mzML" % t), run / (n + ".mzML"))
(run / "plan.json").write_text(json.dumps(PLAN))
subprocess.run(["cargo", "run", "--release", "-q", "-p", "mzlab-cli", "--", "flow", "run", str(run / "plan.json"), "--in", str(run), "--out", str(run / "out"), "--budget-mb", "192"], cwd=ROOT, check=True, capture_output=True)
print("native outputs:", sorted(x.name for x in (run / "out").iterdir() if not x.name.endswith(".mzidx")))
data = site / "static" / "dati_flow_prov"; data.mkdir()
for n in NAMES: shutil.copy2(run / "out" / ("idx-" + n + ".mzidx"), data / (n + ".mzidx"))
# a synthetic .wiff whose data file is cut at two thirds, indexed by `flow run`: the index keeps what its read lost (`source.lost`), the step of flowrun/1 says it
cut, CUT = run / "cut", None
if subprocess.run([sys.executable, str(ROOT / "tools" / "wiff_grande.py"), str(cut / "in"), "--name", "c", "--samples", "1", "--scans", "12", "--points", "40"], capture_output=True).returncode == 0:
    sc = cut / "in" / "c.wiff.scan"; b = sc.read_bytes(); sc.write_bytes(b[: len(b) * 2 // 3])
    (cut / "plan.json").write_text(json.dumps({"format": "mzflow/2", "inputs": [{"name": "c.wiff@1", "type": "raw"}], "steps": [
        {"id": "imp", "step": "import.raw@1", "in": {"files": ["file:c.wiff@1"]}}, {"id": "idx", "step": "index.mzidx@1", "in": {"source": ["imp.raw"]}}]}))
    o = subprocess.run(["cargo", "run", "--release", "-q", "-p", "mzlab-cli", "--", "flow", "run", str(cut / "plan.json"), "--in", str(cut / "in"), "--out", str(cut / "out"), "--json"], cwd=ROOT, check=True, capture_output=True, text=True)
    CUT = next(x for x in json.loads(o.stdout)["steps"] if x["instance"] == "idx")
    shutil.copy2(cut / "out" / "idx-c-1.mzidx", data / "cut.mzidx")

# the presets: what `flow batch` writes of the demo files, to compare with the record of the same batch in the page. The library has invented spectra
DEMO = ROOT / "mzlab" / "web" / "esempi"
LIB = "NAME: Invented A\nPRECURSORMZ: 315.1483\nPRECURSORTYPE: [M+H]+\nIONMODE: Positive\nNum Peaks: 3\n120.05 100\n200.10 60\n315.1483 20\n\n"
(run / "lib.msp").write_text(LIB)
GROUPS = {"hr": (["HRMS-0min.mzML", "HRMS-10min.mzML"], LIB), "mrm": (["MRM-Sample-0min.mzML", "MRM-Sample-5min.mzML", "MRM-Sample-10min.mzML"], "")}
def cli(*args): return subprocess.run(["cargo", "run", "--release", "-q", "-p", "mzlab-cli", "--", *map(str, args)], cwd=ROOT, capture_output=True, text=True)
# two DIA files of centroids with an orbitrap: the step that reads their MS2 spectra comes after the centroid step, which leaves the files as they are (the generator declares no analyser)
import numpy as np
from synthetic_data_series import dia
ORBITRAP = '<componentList count="1"><analyzer order="1"><cvParam cvRef="MS" accession="MS:1000484" name="orbitrap" value=""/></analyzer></componentList></instrumentConfiguration>'
DIA = ["DIA-0min.mzML", "DIA-10min.mzML"]
for n, seed in zip(DIA, (67, 68)):
    dia(run / n, np.random.default_rng(seed)); (run / n).write_text((run / n).read_text().replace("</instrumentConfiguration>", ORBITRAP, 1))
GROUPS["dia"] = ([run / n for n in DIA], "")
# two more whose one ion has fragments that follow its trace: with the library the plan gets the steps that match them (`mat`) and give the level
from dati_sintetici import _chrom, _g, _spec, _write
def dia_match(path, rng):
    """DIA of centroids whose one ion has fragments that follow its trace."""
    specs, tic, rts = [], [], np.arange(0.5, 12.0, 0.08)
    for rt in rts:
        v = 2e7 * _g(rt, 6.0, 0.12) * rng.normal(1, 0.01); mz = [315.1483 + rng.normal(0, 2e-4)] if v > 200 else []
        ground = np.sort(rng.uniform(120, 480, 8)); m = np.sort(np.r_[ground, mz]); it = np.where(np.isin(m, mz), v, 3e3)
        specs.append(_spec(len(specs), rt, m, it)); tic.append(it.sum())
        for k in range(8):
            lo, hi = 120.0 + 45 * k, 165.0 + 45 * k; f, w = np.sort(rng.uniform(60, 110, 4)), np.full(4, 2e3)
            if lo <= 315.1483 < hi and v > 200: f, w = np.r_[f, 120.05, 200.10, 250.07], np.r_[w, v * np.array([0.5, 0.3, 0.2])]
            specs.append(_spec(len(specs), rt + 0.004 * (k + 1), f, w, level=2, prec=round((lo + hi) / 2, 1), ce=25.0, iso=(lo, hi)))
    _write(path, specs, [_chrom(0, "TIC", rts, tic)]); path.write_text(path.read_text().replace("</instrumentConfiguration>", ORBITRAP, 1))
MATCH = ["DIA-lib-0min.mzML", "DIA-lib-10min.mzML"]
for n, seed in zip(MATCH, (69, 70)): dia_match(run / n, np.random.default_rng(seed))
GROUPS["dialib"] = ([run / n for n in MATCH], LIB.replace("315.1483 20", "250.07 40"))
# a low-resolution series in profile: the page makes the centroids in the browser and keeps only their index
subprocess.run([sys.executable, str(ROOT / "tools" / "lr_synthetic.py"), str(run / "lr")], check=True, capture_output=True)
GROUPS["profile"] = ([run / "lr" / n for n in ("LR_bench-s1.mzML", "LR_bench-blank-s1.mzML")], "")
for g, (files, library) in GROUPS.items():
    lib_file = run / (g + "-lib") / "lib.msp"; lib_file.parent.mkdir(); lib_file.write_text(library)
    o = cli("flow", "batch", *[DEMO / f for f in files], "--out", run / g, "--budget-mb", "192", "--json", *(["--lib", lib_file] if library else []))
    assert (run / g / "g1" / "run" / "prov.json").is_file(), (g, o.returncode, o.stderr[-900:])

PUT = """async (names) => {
  let d = await navigator.storage.getDirectory();
  for (const p of ["mzlab", "idx"]) d = await d.getDirectoryHandle(p, { create: true });
  for (const n of names) { const w = await (await d.getFileHandle(n + ".mzidx", { create: true })).createWritable(); await (await fetch("static/dati_flow_prov/" + n + ".mzidx")).body.pipeTo(w); }
}"""
RUN = """async (plan) => {
  const S = document.querySelector('.flx-list').__flow;
  window.MZLAB_RUST.budgetMb = 192;
  S.plan.inputs = JSON.parse(JSON.stringify(plan.inputs.slice(0, 1))); S.plan.steps = JSON.parse(JSON.stringify(plan.steps)); S.plan.steps[0].in.source = S.plan.steps[0].in.source.slice(0, 1);
  const late = new Promise((_, no) => setTimeout(() => no(new Error("the run took more than 240 s")), 240000));
  try { const r = await Promise.race([FLOW.runners.web.run(S), late]); return { record: r.record }; }
  catch (e) { return { err: { key: e.key, params: e.params, msg: String(e && e.message || e) } }; }
}"""
KEPT = """async () => {
  const d = await (await (await navigator.storage.getDirectory()).getDirectoryHandle('mzlab')).getDirectoryHandle('flow'), out = {};
  for (const n of ['prov.json', 'report.json']) out[n] = await (await (await d.getFileHandle(n)).getFile()).text();
  out.alone = await (async () => { try { await d.getFileHandle('alone.mzfeat'); return true; } catch (_) { return false; } })();
  out.report = await (await FLOW.lastRunReport()).text();
  return out;
}"""
# what the facts worker of the record (worker-flow-web.js, op `source`) reads of the index of the cut file, put in OPFS
SOURCE = """async () => {
  let d = await navigator.storage.getDirectory();
  for (const p of ["mzlab", "prova"]) d = await d.getDirectoryHandle(p, { create: true });
  const w0 = await (await d.getFileHandle("cut.mzidx", { create: true })).createWritable(); await (await fetch("static/dati_flow_prov/cut.mzidx")).body.pipeTo(w0);
  const p = await FLOW.runners.web.kit.getPool(), w = new Worker(new URL("mzfinder/lazy/worker-flow-web.js", QTOOLS.ctx.base), { type: "module" });
  try {
    return await new Promise((ok, no) => { w.onmessage = ev => ev.data.error ? no(new Error(ev.data.error.text)) : ok(JSON.parse(ev.data.json)); w.postMessage({ id: 1, wasm: p.featWasm, op: "source", paths: ["mzlab/prova/cut.mzidx"] }); });
  } finally { w.terminate(); await d.removeEntry("cut.mzidx"); }
}"""
# the record of a run whose alignment failed: the jobs as the scheduler reports them (the gap filling blocked after it)
FAILED = """async () => {
  const x = FLOW.live.state(), items = x.plan.inputs.map(i => i.name);
  const jobs = [...items.map(item => ({ instance: "idx", item, state: "reused" })), ...items.map(item => ({ instance: "det", item, state: "reused" })),
    { instance: "ali", item: null, state: "error", error_key: "err.flow.align.polarity", params: { positive: items[0], negative: "b.mzML" } }, { instance: "gap", item: null, state: "blocked" }];
  const r = await FLOW.webProv.record(x, jobs);
  const d = await (await (await navigator.storage.getDirectory()).getDirectoryHandle('mzlab')).getDirectoryHandle('flow');
  return r && { prov: r.prov, kept: await (await (await d.getFileHandle('prov.json')).getFile()).text() };
}"""
# a batch of files open in Data, then the folder it left in OPFS (base64): the run folder of its group, with the samples and the molecule beside it
BATCH = """async ({ files, library, tp, sets, suspects }) => {
  window.MZLAB_RUST.budgetMb = 192;
  const b64 = b => { let s = ""; for (let i = 0; i < b.length; i += 8192) s += String.fromCharCode(...b.subarray(i, i + 8192)); return btoa(s); };
  const held = async (name, text, kind) => ({ name, text, kind, bytes: text.length, sha256: [...new Uint8Array(await crypto.subtle.digest("SHA-256", new TextEncoder().encode(text)))].map(v => v.toString(16).padStart(2, "0")).join("") });
  const libraries = [...(library ? [await held("lib.msp", library)] : []), ...(suspects ? [await held("list.csv", suspects, "suspects")] : [])];
  const r = await FLOW.batch.start({ ...await FLOW.batch.fromData(files), preset: "auto", libraries, sets: sets || [], ...(tp ? { tp: { query: tp, candidates: [] } } : {}) }, {});
  let d = await navigator.storage.getDirectory(); for (const n of ["mzlab", "flow", "batch", "g1"]) d = await d.getDirectoryHandle(n);
  const read = async at => { const out = {}; for await (const [n, h] of at.entries()) if (h.kind === "file") out[n] = b64(new Uint8Array(await (await h.getFile()).arrayBuffer())); return out; };
  return { json: r.json, record: r.groups[0].record, group: await read(d), run: await read(await d.getDirectoryHandle("run")) };
}"""
# the key files of the centroids the page keeps (rust-flow-centroid.js): without a key they are made again at every run
KEYS = """async () => {
  const d = await (await (await navigator.storage.getDirectory()).getDirectoryHandle("mzlab")).getDirectoryHandle("idx"), out = [];
  for await (const [n, h] of d.entries()) if (n.endsWith(".cen.key")) out.push(await (await h.getFile()).text());
  return out;
}"""
# a formula that fits the strongest row of the first file, looked for in the page, so no identity of an example file is written in the repository
FORMULA = """async csv => {
  const a = await import(new URL('molecules-archive.js', QTOOLS.ctx.base).href), [head, ...rows] = csv.trim().split('\\n').map(l => l.split(',')), at = head.findIndex(h => /^"?mz"?$/.test(h.trim()));
  const first = head.findIndex(h => /:area"?$/.test(h.trim())); rows.sort((x, y) => y[first] - x[first]);      // the parent is in the first file, the one at time zero
  for (const row of rows) { const hit = +row[at] > 120 && (await a.search((row[at] - 1.00728).toFixed(4), 1, 4))[0]; if (hit && hit.formula) return hit.formula; }
  return null;
}"""
# the rows the results page shows, by ID, for a table with products: the file of the page alone, without its dialog
KEPT_ROWS = """async files => {
  QTOOLS.guided ||= {}; await TPLAZY.load('flow-button-rows.js');
  return [...QTOOLS.guided.rows.kept(files, true)].map(String); }"""
# the fields of a record that differ by nature between the two runs: times, the memory peak, who ran it and whether the step was reused
def diff(a, b, path=""):
    if isinstance(a, dict) and isinstance(b, dict):
        return [d for k in sorted(set(a) | set(b)) for d in diff(a.get(k, "<missing>"), b.get(k, "<missing>"), path + "/" + k)][:12]
    if isinstance(a, list) and isinstance(b, list) and len(a) == len(b):
        return [d for i, (x, y) in enumerate(zip(a, b)) for d in diff(x, y, path + "/" + str(i))][:12]
    return [] if a == b else [(path, a, b)]
BLANK = {"ms", "total_ms", "heap_peak_bytes", "cached", "reused", "platform", "version", "commit"}
# who ran it (prov/1 `agent`, run-report/2 `engine`): the platform (x86_64-linux / wasm32), the executables hashed (the native binary only) and the build identity
# (`rustc`, `cargo_lock_sha256`: the site's .wasm is built with it, tools/prepara_sito.py `build_env`; the `cargo run` below shares a cached target folder with the other tests, so it is not)
AGENT_BLANK = {"target", "modules", "rustc", "cargo_lock_sha256"}
def blank(v):
    if isinstance(v, dict): return {k: ("ok" if k == "status" and x == "cached" else blank({a: b for a, b in x.items() if a not in AGENT_BLANK} if k in ("agent", "engine") and isinstance(x, dict) else x)) for k, x in v.items() if k not in BLANK}
    if isinstance(v, list): return [blank(x) for x in v]
    return v
def index_facts(v, profile=False):
    """A record without the hash and the size of each index and what is computed from them: the index names the mzML it was read from (of a profile file `cen-NAME.mzML` in the folder of the CLI, `NAME.mzML` in the page), and the
    links hold the hashes of the indexes. `digest` is the hash of the report itself. Of a `profile` file the CLI keeps the centroid mzML and the page its index only: another name, size and hash."""
    if isinstance(v, list): return [index_facts(x, profile) for x in v]
    if not isinstance(v, dict): return v
    own = lambda k: ("sha256", "bytes") if k.startswith("idx.index[") or k == "lnk.links" else ("sha256", "bytes", "label") if profile and k.startswith("cen.mzml[") else ()
    return {k: ({a: b for a, b in x.items() if a not in own(k)} if own(k) else index_facts(x, profile)) for k, x in v.items() if k != "digest"}
def native(path):
    """The native record with the one member only the CLI writes (flow_run.rs `prov_text`: the page's record has no `citation`): checked, then taken out."""
    rec = json.loads(Path(path).read_text())
    if "prov" in str(rec.get("schema", "")):
        cit = rec.pop("citation", None); assert isinstance(cit, str) and "mzLab" in cit and "https://github.com/" in cit, ("the native prov/1 has no citation", cit)
    return rec
PORT = lib.free_port()
srv = subprocess.Popen([sys.executable, str(HERE / "servi.py"), str(PORT), str(site)], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
errs = []
URL = f"http://127.0.0.1:{PORT}/"
for _ in range(100):
    try: urllib.request.urlopen(URL, timeout=2); break
    except OSError: threading.Event().wait(0.2)
try:
    with sync_playwright() as p:
        b = p.chromium.launch(); pg = b.new_context(viewport={"width": 1280, "height": 900}, reduced_motion="reduce").new_page()
        pg.add_init_script("try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');localStorage.setItem('mzlab.panels.side_by_side.hint','1');localStorage.setItem('mzlab.admin','1');}catch(_){}")
        pg.on("pageerror", lambda e: errs.append(str(e) + " " + str(getattr(e, "stack", ""))[:400]))
        pg.on("console", lambda m: errs.append(m.text) if m.type == "error" and "GL Driver" not in m.text else None)
        pg.goto(URL); pg.wait_for_selector("#drop", timeout=120000)
        pg.wait_for_function("window.QTOOLS", timeout=120000)
        pg.evaluate(PUT, NAMES)
        pg.wait_for_selector('#nav button[data-v="flow"]', timeout=120000); pg.click('#nav button[data-v="flow"]')
        pg.wait_for_function("window.FLOW && FLOW.runners && FLOW.runners.web && document.querySelector('.flx-list') && document.querySelector('.flx-list').__flow", timeout=120000)

        def first():
            r = pg.evaluate(RUN, PLAN); assert not r.get("err"), r["err"]
            assert r["record"], "the run gave no record"
            kept = pg.evaluate(KEPT)
            assert not kept["alone"], "the table of the alignment alone stayed in OPFS"
            for name, nat_name in (("prov.json", "prov.json"), ("report.json", "report.json")):
                nat = native(run / "out" / nat_name); web = json.loads(kept[name])
                assert blank(nat) == blank(web), (name, diff(blank(nat), blank(web)))
            assert kept["report"] == kept["report.json"] and r["record"]["run_report"] == kept["report.json"]
        step("the prov/1 and the run-report/2 of the browser are the records of the native flow run apart from the declared fields", first)

        def again():
            r = pg.evaluate(RUN, PLAN); assert not r.get("err"), r["err"]
            web = json.loads(r["record"]["prov"]); nat = native(run / "out" / "prov.json")
            assert blank(web) == blank(nat), "the record of a run that reuses everything differs"
        step("a second run, which reuses every step, gives the same record", again)

        def failed():
            r = pg.evaluate(FAILED); assert r, "a run with a failed job gave no record"
            web = json.loads(r["prov"]); nat = native(run / "out" / "prov.json")
            assert r["kept"] == r["prov"], "the record of the failed run is not the one kept in OPFS"
            assert web["activity"]["ali"]["error"] == {"error_key": "err.flow.align.polarity", "params": {"positive": PLAN["inputs"][0]["name"], "negative": "b.mzML"}}, web["activity"]["ali"]
            assert "gap" not in web["activity"] and "gap.table" not in web["entity"], "the gap filling that did not run is in the record"
            for i in ("idx", "det"): assert blank(web["activity"][i]) == blank(nat["activity"][i]), (i, diff(blank(nat["activity"][i]), blank(web["activity"][i])))
        step("a run whose alignment failed is recorded with the error and its parameters, without the steps after it", failed)

        def cut_file():
            if CUT is None: print("SKIP cut file: tools/wiff_grande.py needs numpy"); return
            got = pg.evaluate(SOURCE)
            assert CUT.get("warnings") == ["warn.file.truncated"], CUT
            # the page hands `lost` to record_prov, which reads it as its cause among the warnings and itself as the note (run_web_tests.rs)
            assert got.get("lost") == CUT["files"]["c.wiff@1"] and [got["lost"]["cause"]] == CUT["warnings"], (got, CUT)
        step("the facts the browser reads of the index of a cut vendor file give the warning and the counts of the step of flow run", cut_file)
        def opened(files):
            """A page with a storage of its own and `files` open in Data and indexed; no Flow page is opened, so no live run writes a record of its own."""
            q = b.new_context(viewport={"width": 1280, "height": 900}, reduced_motion="reduce").new_page(); q.set_default_timeout(120000)
            q.add_init_script("try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');localStorage.setItem('mzlab.panels.side_by_side.hint','1');sessionStorage.setItem('mzlab.coiReload','1');}catch(_){}")
            q.on("pageerror", lambda e: errs.append(str(e) + " " + str(getattr(e, "stack", ""))[:400]))
            q.goto(URL); q.wait_for_selector("#drop", timeout=120000)
            q.set_input_files("#pick", [str(DEMO / f) for f in files])
            q.wait_for_function("(n) => typeof E !== 'undefined' && E.files && E.files.length >= n", arg=len(files), timeout=120000)
            q.wait_for_function("window.QTOOLS", timeout=120000)
            q.evaluate("async () => { await QTOOLS.ensure(); const { F } = await QTOOLS.flowBoot(QTOOLS.ctx); F.goLate(); await F.whenLate; }")
            lib.wait_for_js(q, "async () => (await FLOW.runners.web.kit.listIdx()).length >= %d" % len(files), timeout=60000)
            return q
        def presets(g, q=None, tp="", sets=(), suspects=""):
            files, library = GROUPS[g.split("-")[0]]; nat = run / g / "g1" / "run"
            r = (q or opened(files)).evaluate(BATCH, {"files": [Path(f).name for f in files], "library": library, "tp": tp, "sets": list(sets), "suspects": suspects})
            assert r.get("record"), "the batch gave no record"
            page = tmp / ("page_" + g) / "run"; page.mkdir(parents=True)
            for at, d in ((page.parent, r["group"]), (page, r["run"])):
                for n, b in d.items(): (at / n).write_bytes(base64.b64decode(b))
            for n, t in (("plan.json", "plan"), ("prov.json", "prov"), ("report.json", "run_report")): assert (page / n).read_text(encoding="utf-8") == r["record"][t], n + " of the folder is not the record of the batch"
            for n in ("samples.json", *(["parent.json"] if tp else [])): assert (page.parent / n).read_bytes() == (nat.parent / n).read_bytes(), n + " is not the file of flow batch"
            assert (page / "plan.json").read_bytes() == (nat / "plan.json").read_bytes(), "the plan of the page is not the one of flow batch"
            assert hashlib.sha256((page / "plan.json").read_bytes()).hexdigest() == json.loads(r["record"]["prov"])["plan_sha256"], "the plan is not the one the record names"
            for n in ("prov.json", "report.json"):
                a, b = (index_facts(blank(v), g.split("-")[0] == "profile") for v in (native(nat / n), json.loads((page / n).read_text())))
                assert a == b, (n, diff(a, b))
            # the outputs of the steps: all the files of `flow batch` but the centroid copies, the indexes and the detections, which the browser keeps in its own folders
            made = {n for n in r["run"] if n not in ("plan.json", "prov.json", "report.json")}; want = {f.name for f in nat.iterdir() if f.is_file() and not f.name.startswith(".") and f.suffix not in (".mzidx", ".mzML", ".mzfeatf", ".weak")} - {"plan.json", "prov.json", "report.json"}
            assert made == want, ("the outputs of the folder", sorted(made ^ want))
            for n in made: assert n == "lnk.json" or (page / n).read_bytes() == (nat / n).read_bytes(), n + " is not the file of flow batch"
            o = cli("flow", "save", page, "--out", tmp / (g + ".flowpkg"), "--json"); assert o.returncode == 0, o.stderr[-900:]
        step("high resolution with a library: the page writes the run folder of flow batch, with the record and the outputs, and flow save takes it", lambda: presets("hr"))
        step("DIA: the page reads the MS2 spectra too, and writes the run folder of flow batch", lambda: presets("dia"))
        def dia_library():
            presets("dialib"); folder = tmp / "page_dialib" / "run"
            assert "spectra.match@1" in {a["step"] for a in json.loads((folder / "prov.json").read_text())["activity"].values()}, "the preset has no match step"
            assert "Invented A" in (folder / "mat.json").read_text(), "the library was not matched"
        step("DIA with a library: the record tells the match of the MS2 spectra and the levels as flow batch does", dia_library)
        def profile():
            q = opened(GROUPS["profile"][0]); presets("profile", q)
            prov = json.loads((tmp / "page_profile" / "run" / "prov.json").read_text()); cen = prov["activity"]["cen"]
            assert cen["warnings"] == ["warn.centroid.merged"] and all(f["via"] == "centroided" for f in cen["files"].values()), cen
            keys = q.evaluate(KEYS); assert len(keys) == 2 and all(len(k.split("\n")[0]) == 64 for k in keys), ("the key of the kept centroids", keys)
        step("profile files: the record tells how the centroids were made, and names the index the page keeps of them", profile)
        def rows():
            # the switches of Align: the rows a blank shows are not exported, the table keeps them
            sets = ["flt.blank_ratio=3"]
            o = cli("flow", "batch", *GROUPS["profile"][0], "--out", run / "profile-rows", "--budget-mb", "192", "--json", *[x for s in sets for x in ("--set", s)]); assert o.returncode == 0, o.stderr[-900:]
            presets("profile-rows", sets=sets); lines = {g: (run / g / "g1" / "run" / "csv.csv").read_text().count("\n") for g in ("profile", "profile-rows")}
            assert lines["profile-rows"] < lines["profile"], lines
        step("the rows a blank shows are left out: the page writes the same view and the same CSV as flow batch", rows)
        def formulas():
            # the tick of Identify; the second line names an ion of the other polarity, which both records warn about
            for name, sets in (("hr-formulas", ["frm.tol_ppm=5"]), ("hr-ion", ["frm.tol_ppm=5", "frm.ion=[M-H]-"])):
                o = cli("flow", "batch", *[DEMO / f for f in GROUPS["hr"][0]], "--out", run / name, "--budget-mb", "192", "--json", "--lib", run / "lib.msp", *[x for s in sets for x in ("--set", s)]); assert o.returncode == 0, o.stderr[-900:]
                presets(name, sets=sets); step_of = json.loads((tmp / ("page_" + name) / "run" / "prov.json").read_text())["activity"]["frm"]; assert ("warnings" in step_of) == (name == "hr-ion"), step_of
        step("the formulas of the signals: the page writes the same formulas and the same record as flow batch", formulas)
        def suspects():
            # a list with the mass of a row, and with the formulas of the signals the step reads them too
            head, row = (run / "hr" / "g1" / "run" / "csv.csv").read_text().splitlines()[:2]; mass = float(row.split(",")[head.split(",").index("mz")]) - 1.007276
            text = f"name,inchikey,formula,mass\nInvented S,{'S' * 14}-{'S' * 10}-N,C2H6O,{mass}\n"; at = run / "list.csv"; at.write_text(text)
            for name, sets in (("hr-suspects", []), ("hr-both", ["frm.tol_ppm=5"])):
                o = cli("flow", "batch", *[DEMO / f for f in GROUPS["hr"][0]], "--out", run / name, "--budget-mb", "192", "--json", "--lib", run / "lib.msp", "--suspects", at, *[x for s in sets for x in ("--set", s)]); assert o.returncode == 0, o.stderr[-900:]
                presets(name, sets=sets, suspects=text); assert "Invented S" in (tmp / ("page_" + name) / "run" / "sus.json").read_text()
        step("the suspects of the signals: the page finds the same ones and writes the same record as flow batch", suspects)
        step("MRM: the page writes the run folder of flow batch, and flow save takes it", lambda: presets("mrm"))
        def molecule(g, tp, *sets):
            q = opened(GROUPS["hr"][0]); tp = tp or q.evaluate(FORMULA, (run / "hr" / "g1" / "run" / "csv.csv").read_text())
            assert tp, "a row of the table that a formula fits"
            cli("flow", "batch", *[DEMO / f for f in GROUPS["hr"][0]], "--out", run / g, "--budget-mb", "192", "--json", "--lib", run / "lib.msp", "--tp", tp, *[x for s in sets for x in ("--set", s)])
            presets(g, q, tp, sets); return q
        def table(g, name): return [line.split(",") for line in (run / g / "g1" / "run" / name).read_text().splitlines()]
        def products():
            # the table with the products numbers its rows again (#7801): its CSV says what each row is
            molecule("hr-tp", ""); head, *rows = table("hr-tp", "tpc.csv"); assert "parent" in [r[head.index("tp_status")] for r in rows], head
        def product_rows():
            head, *rows = table("hr-tp", "tpc.csv"); areas = sorted(max(float(v or 0) for h, v in zip(head, r) if h.endswith(":area")) for r in rows)
            q = molecule("hr-tp-rows", "", f"flt.min_area={areas[len(areas) // 2]}"); files = [{"name": n, "text": (run / "hr-tp-rows" / "g1" / "run" / n).read_text()} for n in ("flt.json", "tpv.json")]
            shown = q.evaluate(KEPT_ROWS, files); left = [r[0] for r in table("hr-tp-rows", "tpc.csv")[1:]]
            assert sorted(shown) == sorted(left) and 0 < len(left) < len(rows), (len(shown), len(left), len(rows))
        step("with a molecule: the record tells the TP steps as flow batch does", products)
        step("with a molecule and a rule of Align: the page hides the rows its CSV leaves out", product_rows)
        step("with a molecule absent from the files: the record keeps the error of the step, as flow batch writes it", lambda: molecule("hr-absent", "C10H12N2O2"))

        b.close()
finally:
    srv.terminate(); shutil.rmtree(tmp, ignore_errors=True)
for s in steps: print(s)
print("page errors:", errs)
sys.exit(1 if any(s[1] != "ok" for s in steps) or errs else 0)
