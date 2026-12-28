"""Flow «This browser» tp.filter@2, tp.position, tp.network, tp.pillars and tp.scheme (flow/lazy/flow-web-tp.js `post`, flow-live-jobs.js): over the synthetic identity series the plan of e2e_flow_tp_link.py goes on with the five steps after tp.link; the
browser makes the same texts (`filtri/1`, `sites/1`, `rete/1`, `pillars/1`, the table, figure and evidence of the scheme) that `mzlab-cli flow run` makes of the same plan, byte for byte; a second run takes them from OPFS. Builds the site and the .wasm of mzFinder (needs cargo, wasm-bindgen, python3 and numpy: SKIP without).
Run from the repo root: python3 tests_e2e/e2e_flow_tp_link.py"""
import json, os, shutil, subprocess, sys, tempfile, threading, urllib.request
from pathlib import Path
from playwright.sync_api import sync_playwright
HERE = Path(__file__).resolve().parent; ROOT = HERE.parent
sys.path.insert(0, str(ROOT / "tools")); sys.path.insert(0, str(HERE)); import lib  # noqa: F401  (patches wait_for_function for the CSP)

step = steps = lib.Steps()

try: import numpy  # noqa: F401
except ImportError: print("SKIP numpy is needed for the synthetic series"); sys.exit(0)
if not (shutil.which("cargo") and shutil.which("wasm-bindgen")):
    print("SKIP cargo and wasm-bindgen are needed to build crates/mzlab-feat-wasm"); sys.exit(0)

NAMES = ["SIN_blank", "SIN_dark", "SIN_t0", "SIN_t05min", "SIN_t10min", "SIN_t20min"]
PARENT = json.dumps({"formula": "C22H31N3O4S", "rt": 1.0})
PARENT2 = json.dumps({"smiles": "CCN(CC)C(=O)c1ccc(cc1)S(=O)(=O)N", "rt": 1.0})
def sample(n, i):
    kind, t = ("blank", None) if n.endswith("blank") else ("dark", None) if n.endswith("dark") else ("t0", 0) if n.endswith("t0") else ("sample", {"t05min": 5, "t10min": 10, "t20min": 20}[n.split("_")[1]])
    return {"compound": "", "concentration": None, "file": n + ".mzML", "istd": False, "note": "", "injection_order": i + 1, "replicate": 1, "series": "", "sha256": "", "time": t, "time_confirmed": False,
            "time_min": t, "kind": kind, "blank_kind": None, "concentration_unit": None, "time_unit": "min"}
SAMPLES = json.dumps({"samples": [sample(n, i) for i, n in enumerate(NAMES)], "schema": "samples/1"}, separators=(",", ":"))
PLAN = {"format": "mzflow/2", "inputs": [{"name": n + ".mzML", "sha256": "", "type": "raw"} for n in NAMES] + [{"name": "samples.json", "sha256": "", "type": "samples"}, {"name": "parent.json", "sha256": "", "type": "structure"}, {"name": "parent2.json", "sha256": "", "type": "structure"}],
        "steps": [{"id": "idx", "step": "index.mzidx@1", "in": {"source": ["file:" + n + ".mzML" for n in NAMES]}},
                  {"id": "det", "step": "features.detect@1", "in": {"index": ["idx.index"]}},
                  {"id": "ali", "step": "features.align@1", "in": {"peaks": ["det.peaks"]}},
                  {"id": "gap", "step": "features.gapfill@1", "in": {"table": "ali.table", "index": ["idx.index"]}},
                  {"id": "gen", "step": "tp.generate@1", "in": {"parent": "file:parent.json"}},
                  {"id": "lnk", "step": "tp.link@2", "in": {"table": "gap.table", "samples": "file:samples.json", "parent": "file:parent.json", "index": ["idx.index"], "hypotheses": "gen.hypotheses"}},
                  {"id": "flt", "step": "tp.filter@2", "in": {"tp": "lnk.tp", "hypotheses": "gen.hypotheses"}},
                  {"id": "pos", "step": "tp.position@1", "in": {"tp": "lnk.tp", "parent": "file:parent2.json"}},
                  {"id": "net", "step": "tp.network@1", "in": {"tp": "lnk.tp", "table": "lnk.tp", "samples": "file:samples.json"}},
                  {"id": "pil", "step": "tp.pillars@1", "in": {"tp": "lnk.tp", "samples": "file:samples.json"}},
                  {"id": "sch", "step": "tp.scheme@1", "in": {"tp": "lnk.tp", "network": "net.network"}},
                  {"id": "sc2", "step": "tp.scheme@1", "in": {"tp": "lnk.tp", "network": "net.network", "parent": "file:parent2.json"}}]}

tmp = Path(tempfile.mkdtemp(prefix="flow_tp_link_"))
site = tmp / "site"; env = dict(os.environ, RUNNER_TEMP=str(tmp / "rt"))
subprocess.run([sys.executable, str(ROOT / "tools" / "build_site.py"), "--out", str(site)], check=True)
from lib_sito import add_wasm; add_wasm(site)
from lib import build_feat; build_feat(site / "static", env)
ser = tmp / "ser"
subprocess.run([sys.executable, "tools/feat_synthetic.py", str(ser), "--only", "identita"], cwd=ROOT, check=True, capture_output=True)
run = tmp / "run"; run.mkdir()
for n in NAMES: shutil.copy2(ser / "identita" / (n + ".mzML"), run / (n + ".mzML"))
(run / "plan.json").write_text(json.dumps(PLAN)); (run / "samples.json").write_text(SAMPLES); (run / "parent.json").write_text(PARENT); (run / "parent2.json").write_text(PARENT2)
subprocess.run(["cargo", "run", "--release", "-q", "-p", "mzlab-cli", "--", "flow", "run", str(run / "plan.json"), "--in", str(run), "--out", str(run / "out")], cwd=ROOT, check=True, capture_output=True)
print("native outputs:", sorted(x.name for x in (run / "out").iterdir() if not x.name.endswith(".mzidx")))
data = site / "static" / "dati_flow_tp"; data.mkdir()
for n in NAMES: shutil.copy2(run / "out" / ("idx-" + n + ".mzidx"), data / (n + ".mzidx"))

PUT = """async (names) => {
  let d = await navigator.storage.getDirectory();
  for (const p of ["mzlab", "idx"]) d = await d.getDirectoryHandle(p, { create: true });
  for (const n of names) { const w = await (await d.getFileHandle(n + ".mzidx", { create: true })).createWritable(); await (await fetch("static/dati_flow_tp/" + n + ".mzidx")).body.pipeTo(w); }
}"""
# sets the plan, the samples and the parent in the open Flow page, runs it, resolves with the events and the error key
RUN = """async ([plan, samples, parent, parent2]) => {
  const S = document.querySelector('.flx-list').__flow, ev = [], on = e => ev.push(e.detail);
  S.plan.inputs = JSON.parse(JSON.stringify(plan.inputs)); S.plan.steps = JSON.parse(JSON.stringify(plan.steps));
  S.samplesJson = S.samplesJson || {}; S.samplesJson['samples.json'] = samples;
  await FLOW.parentSet(S, S.plan.inputs.find(i => i.name === 'parent.json'), parent);
  await FLOW.parentSet(S, S.plan.inputs.find(i => i.name === 'parent2.json'), parent2);
  document.addEventListener('flow:web-step', on);
  try { await FLOW.runners.web.run(S); return { ev }; }
  catch (e) { return { ev, err: { key: e.key, params: e.params, msg: String(e && e.message || e) } }; }
  finally { document.removeEventListener('flow:web-step', on); }
}"""
# the texts the run kept in OPFS (mzlab/flow/msn/<key>.json = {name, text}), by name
KEPT = """async () => {
  const d = await (await (await navigator.storage.getDirectory()).getDirectoryHandle('mzlab')).getDirectoryHandle('flow'), msn = await d.getDirectoryHandle('msn'), out = {};
  for await (const [n, h] of msn.entries()) if (n !== 'index.json') { const j = JSON.parse(await (await h.getFile()).text()); out[j.name] = j.text;
    if (j.bundle && j.bundle.figure) {
      const stem = j.name.slice(0, -4);
      out[stem + ".svg"] = j.bundle.figure;
      out[stem + ".json"] = j.bundle.evidence;
    }
  }
  for (const id of ["sch", "sc2"]) for (const ext of [".csv", ".svg", ".json"]) {
    const name = id + ext, file = await (await d.getFileHandle(name)).getFile();
    if (await file.text() !== out[name]) throw Error("Published report differs from cache " + name);
  }
  return out;
}"""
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
            r = pg.evaluate(RUN, [PLAN, SAMPLES, PARENT, PARENT2]); assert not r.get("err"), (r.get("err"), r["ev"][-4:])
            for i in ("flt", "pos", "net", "pil", "sch", "sc2"): assert any(e["passo"] == i and e["stato"] == "done" and e["via"] == "browser" for e in r["ev"]), (i, r["ev"][-6:])
            kept = pg.evaluate(KEPT)
            for i, n in (("flt", 1), ("pos", 1), ("net", 1), ("pil", 1), ("sch", 3), ("sc2", 3)):
                nat = [x for x in (run / "out").iterdir() if x.name.startswith(i) and not x.name.endswith(".mzidx")]
                assert len(nat) == n, (i, nat)
                for f in nat:
                    assert f.name in kept, (i, f, list(kept))      # the same file name on both sides
                    assert f.read_text() == kept[f.name], (i, f.read_text()[:300], kept[f.name][:300])
        step("tp.filter, tp.position, tp.network, tp.pillars and tp.scheme (with and without the structure of the parent) in the browser give the texts of the native flow run", first)

        def again():
            r = pg.evaluate(RUN, [PLAN, SAMPLES, PARENT, PARENT2]); assert not r.get("err"), r
            pg.evaluate(KEPT)
            assert not [e for e in r["ev"] if e["passo"] in ("flt", "pos", "net", "pil", "sch", "sc2") and e["stato"] == "running"], r["ev"]
        step("a second run takes the texts from OPFS", again)
        b.close()
finally:
    srv.terminate(); shutil.rmtree(tmp, ignore_errors=True)
for s in steps: print(s)
print("page errors:", errs)
sys.exit(1 if any(s[1] != "ok" for s in steps) or errs else 0)
