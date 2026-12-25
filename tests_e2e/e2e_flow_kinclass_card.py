"""Flow «This browser» card of table.kinetic_class@1: after the run the card says the class counts (bell, rising, decreasing, background), draws their bar and names the values used (ratio, drop, pseudocount with its
origin). Every number on the card is read from `counts` and `params` of the kinetic-class/1 text the step wrote, which is the native `flow run` file byte for byte; a step that cannot classify (no treated sample)
shows the text of its err.kinclass.noTreated key. Synthetic series: a time zero, a blank and five times of one series, four compounds (bell, rising, decreasing, constant). Builds the site and the .wasm of mzFinder
(needs cargo, wasm-bindgen, python3 and numpy: SKIP without). Run from the repo root: python3 tests_e2e/e2e_flow_kinclass_card.py"""
# covers: flow/lazy/flow-kinclass-card.js, flow/lazy/flow-live-card.js, flow/lazy/flow-web-stat.js, mzlab/web/lang/en/flow-card.js
import hashlib, json, os, shutil, subprocess, sys, tempfile, threading, time, urllib.request
from pathlib import Path
from playwright.sync_api import sync_playwright
HERE = Path(__file__).resolve().parent; ROOT = HERE.parent
sys.path.insert(0, str(ROOT / "tools")); sys.path.insert(0, str(HERE)); import lib  # noqa: F401  (patches wait_for_function for the CSP)

step = steps = lib.Steps()

try: import numpy as np
except ImportError: print("SKIP numpy is needed for the synthetic series"); sys.exit(0)
if not (shutil.which("cargo") and shutil.which("wasm-bindgen")):
    print("SKIP cargo and wasm-bindgen are needed to build crates/mzlab-feat-wasm"); sys.exit(0)
import dati_sintetici as ds
from valida import sintetici_mzml as sm

# the time zero, the blank and five injections of one series; `gains` multiplies each compound: bell, rising, decreasing, constant (the blank holds the constant one)
FILES = [{"name": "KC_T0", "kind": "sample", "series": "A", "time": 0, "gains": [0, 0, 30, 1]},
         {"name": "KC_BLK", "kind": "blank", "series": "", "time": None, "gains": [0, 0, 0, 1]}]
for t, g in zip((10, 30, 60, 120, 240), ([3, 2, 28, 1], [10, 8, 15, 1], [20, 20, 7, 1], [8, 40, 3, 1], [0.5, 60, 1, 1])):
    FILES.append({"name": f"KC_A{t}", "kind": "sample", "series": "A", "time": t, "gains": g})
for i, f in enumerate(FILES): f["order"] = i + 1
NAMES = [f["name"] for f in FILES]
COMPOUNDS = [(301.1234, 1.0, 1.0e6), (357.2011, 1.6, 1.0e6), (415.3102, 2.2, 1.0e6), (523.4417, 2.8, 1.0e6)]
CYCLE, RT_FROM, RT_TO, SIGMA = 0.01, 0.6, 3.4, 0.04

def write_mzml(path, gains, seed):
    """One file: MS1 centroids every CYCLE min, the compounds with their height times their `gains`, and a little noise."""
    rng = np.random.default_rng(seed)
    rts = np.arange(RT_FROM, RT_TO, CYCLE)
    specs, tic = [], []
    for n, rt in enumerate(rts):
        mz = [rng.uniform(100, 900, 60)]; it = [rng.lognormal(np.log(8e3), 0.7, 60)]
        for (m, r0, h), gain in zip(COMPOUNDS, gains):
            y = h * gain * np.exp(-0.5 * ((rt - r0) / SIGMA) ** 2) * rng.normal(1, 0.01)
            if y >= 2e3: mz.append(np.array([m * (1 + rng.normal(0, 0.8e-6))])); it.append(np.array([y]))
        mz, it = np.concatenate(mz), np.concatenate(it); o = np.argsort(mz, kind="stable")
        specs.append(sm._scan(n, rt, 1, mz[o], it[o], filt=sm.FILTER1, res=60000)); tic.append(float(it.sum()))
    chroms = [ds._chrom(0, "TIC", rts, np.array(tic))]
    path.write_text(ds._hr_head("exploris", False, path.stem) + f'<spectrumList count="{len(specs)}">' + "".join(specs) + "</spectrumList>"
                    + f'<chromatogramList count="{len(chroms)}">' + "".join(chroms) + "</chromatogramList></run></mzML>", encoding="utf-8")

def sample(f, kind=None):
    t = f["time"]
    return {"compound": "", "concentration": None, "file": f["name"] + ".mzML", "istd": False, "note": "", "injection_order": f["order"], "replicate": 1, "series": f["series"], "sha256": "", "time": t,
            "time_confirmed": t is not None, "time_min": t, "kind": kind or f["kind"], "blank_kind": None, "concentration_unit": None, "time_unit": "min"}
def doc(**kw): return json.dumps({"samples": [sample(f, **kw) for f in FILES], "schema": "samples/1"}, separators=(",", ":"))
SAMPLES, NO_TREATED = doc(), doc(kind="blank")   # the second list has no treated sample: the step refuses

def plan():
    """index → detect → align → gap filling, then the kinetic class with its samples list (kc) and with a list that has no treated sample (kz)."""
    inputs = [{"name": n + ".mzML", "sha256": "", "type": "mzml"} for n in NAMES] + [{"name": n, "sha256": "", "type": "samples"} for n in ("samples.json", "nothing.json")]
    st = [{"id": "idx", "step": "index.mzidx@1", "in": {"source": ["file:" + n + ".mzML" for n in NAMES]}},
          {"id": "det", "step": "features.detect@1", "in": {"index": ["idx.index"]}},
          {"id": "ali", "step": "features.align@1", "in": {"peaks": ["det.peaks"]}},
          {"id": "gap", "step": "features.gapfill@1", "in": {"table": "ali.table", "index": ["idx.index"]}},
          {"id": "kc", "step": "table.kinetic_class@1", "in": {"table": "gap.table", "samples": "file:samples.json"}},
          {"id": "kz", "step": "table.kinetic_class@1", "in": {"table": "gap.table", "samples": "file:nothing.json"}}]
    return {"format": "mzflow/2", "inputs": inputs, "steps": st}

tmp = Path(tempfile.mkdtemp(prefix="flow_kc_"))
site = tmp / "site"; env = dict(os.environ, RUNNER_TEMP=str(tmp / "rt"))
subprocess.run([sys.executable, str(ROOT / "tools" / "build_site.py"), "--out", str(site)], check=True)
from lib_sito import add_wasm; add_wasm(site)
from lib import build_feat; build_feat(site / "static", env)
run = tmp / "run"; run.mkdir()
for i, f in enumerate(FILES): write_mzml(run / (f["name"] + ".mzML"), f["gains"], 300 + i)
(run / "samples.json").write_text(SAMPLES); (run / "nothing.json").write_text(NO_TREATED)
good = plan(); good["steps"] = [s for s in good["steps"] if s["id"] != "kz"]
(run / "kc.json").write_text(json.dumps(good))
out = run / "out"
nat_run = subprocess.run(["cargo", "run", "--release", "-q", "-p", "mzlab-cli", "--", "flow", "run", str(run / "kc.json"), "--in", str(run), "--out", str(out)], cwd=ROOT, capture_output=True, text=True)
assert nat_run.returncode == 0, nat_run.stderr[-1500:]
data = site / "static" / "dati_flow_kc"; data.mkdir()
for n in NAMES: shutil.copy2(next(out.glob("*-" + n + ".mzidx")), data / (n + ".mzidx"))
NATIVE = (out / "kc.json").read_bytes()

PUT = """async (names) => {
  let d = await navigator.storage.getDirectory();
  for (const p of ["mzlab", "idx"]) d = await d.getDirectoryHandle(p, { create: true });
  for (const n of names) { const w = await (await d.getFileHandle(n + ".mzidx", { create: true })).createWritable(); await (await fetch("static/dati_flow_kc/" + n + ".mzidx")).body.pipeTo(w); }
}"""
# sets the plan and the files of the plan in the open Flow page (the canvas draws it), runs it and resolves with the error key, if the run raised one
RUN = """async ([plan, files]) => {
  const S = document.querySelector('.flx-list').__flow;
  S.plan.inputs = JSON.parse(JSON.stringify(plan.inputs)); S.plan.steps = JSON.parse(JSON.stringify(plan.steps));
  S.samplesJson = S.samplesJson || {}; Object.assign(S.samplesJson, files); S.refresh();
  try { await FLOW.runners.web.run(S); return {}; } catch (e) { return { err: { key: e.key, msg: String(e && e.message || e) } }; }
}"""
# the text the run kept in OPFS (mzlab/flow/<name>), by name
KEPT = """async (name) => {
  const d = await (await (await navigator.storage.getDirectory()).getDirectoryHandle('mzlab')).getDirectoryHandle('flow'), msn = await d.getDirectoryHandle('msn');
  for await (const [n, h] of msn.entries()) if (n !== 'index.json') { const j = JSON.parse(await (await h.getFile()).text()); if (j.name === name) return j.text; }
  return null;
}"""
# what the card of a step shows: the line of counts, the widths of the bar and its name, the line of values
CARD = """(id) => {
  const box = document.querySelector('.fln-live[data-ids~="' + id + '"] .fln-kc');
  if (!box || box.hidden) return null;
  const q = s => (box.querySelector(s) || {}), bar = box.querySelector('.fln-kcbar');
  return { counts: q('.fln-kcn').textContent, bad: q('.fln-kcn').dataset.bad === '1', params: q('.fln-kcp').textContent, aria: bar ? bar.getAttribute('aria-label') : '',
           grow: bar ? Object.fromEntries([...bar.children].map(i => [i.dataset.class, Number(i.style.flexGrow)])) : {} };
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
        pg.wait_for_selector('#nav button[data-v="flow"]', timeout=120000); pg.click('#nav button[data-v="flow"]')
        pg.wait_for_function("window.FLOW && FLOW.runners && FLOW.runners.web && document.querySelector('.flx-list') && document.querySelector('.flx-list').__flow", timeout=120000)
        pg.evaluate(PUT, NAMES)
        r = pg.evaluate(RUN, [plan(), {"samples.json": SAMPLES, "nothing.json": NO_TREATED}])
        nat = json.loads(NATIVE)

        def card(id):
            """the card of step `id` once its line is filled (polled: wait_for_function of lib.py takes expressions only)"""
            t0 = time.time()
            while True:
                c = pg.evaluate(CARD, id)
                if c and (c["counts"] or c["aria"]): return c
                assert time.time() - t0 < 60, ("the card of " + id + " stayed empty", pg.evaluate("[...document.querySelectorAll('.fln-live')].map(n => [n.dataset.ids, n.dataset.state])"))
                lib.frames(pg, 6)

        def same():
            web = pg.evaluate(KEPT, "kc.json"); assert web is not None
            assert hashlib.sha256(web.encode()).hexdigest() == hashlib.sha256(NATIVE).hexdigest(), "the browser text is not the native text"
            assert nat["schema"] == "kinetic-class/1" and all(nat["counts"][k] >= 1 for k in ("bell", "rising", "decreasing", "background")), nat["counts"]
        step("the browser writes the native kinetic-class/1 text, with every class present in the synthetic series", same)

        def counts():
            c = card("kc"); n = nat["counts"]; assert not c["bad"], c
            for k in ("bell", "rising", "decreasing", "background"):
                assert f"{k} {n[k]}" in c["counts"], (k, c["counts"], n)
                assert f"{k} {n[k]}" in c["aria"] and c["grow"][k] == n[k], (k, c)
            assert f"{nat['table']['rows']} rows" in c["aria"], c["aria"]
        step("the card says the class counts of the text the step wrote, and its bar has a segment of that size per class", counts)

        def used():
            c = card("kc"); p, default = nat["params"], {x["key"] for x in nat["choices"] if x["reason"].startswith("default")}
            assert f"ratio {p['factor']:g} (default)" in c["params"] and f"drop {p['drop']:g} (default)" in c["params"] and "factor" in default and "drop" in default, (c["params"], p)
            assert p["pseudocount_origin"] == "blanks" and f"pseudocount {p['pseudocount']:.3E} (from the blanks)" in c["params"], (c["params"], p)
        step("the card names the defaults used and the origin of the pseudocount", used)

        def refused():
            c = card("kz"); assert c["bad"] and "No column is a treated sample" in c["counts"] and not c["aria"], c
        step("a list with no treated sample shows the text of err.kinclass.noTreated on the card, with no counts", refused)

        step("no page error, no request left unserved", lambda: (errs == [] and not pg.evaluate("window.MZLAB_LR_MISS && window.MZLAB_LR_MISS.length")) or (_ for _ in ()).throw(AssertionError((errs, pg.evaluate("window.MZLAB_LR_MISS")))))
        b.close()
finally:
    srv.terminate(); shutil.rmtree(tmp, ignore_errors=True)
for s in steps: print(s)
print("page errors:", errs)
sys.exit(1 if any(s[1] != "ok" for s in steps) or errs else 0)
