"""Flow «This browser» runs table.drift@1 (QC drift correction of the areas along the injection order, module `flowtab`): a synthetic series of 2 batches of 17 injections, a QC every 4, with a known linear
drift of the areas, a blank after a strong sample in each batch and a compound the QC files do not have. The plan detect → align → gapfill → table.drift (`linear` and `loess`) goes to `mzlab-cli flow run`, and the deriva/1 text the browser keeps is the native file byte for byte (same SHA-256);
the Feature table view then lists the peaks of the blanks and the areas without a factor with the numbers of `mzlab-cli table qc` and of the table.drift file, and a click opens the row;
every job is `done` with `via: "browser"`, a second run takes the texts from OPFS, no request is left unserved (`MZLAB_LR_MISS`), and the `flowtab` .wasm is fetched only when table.drift runs.
Builds the site and the .wasm of mzFinder (needs cargo, wasm-bindgen, python3 and numpy: SKIP without). Run from the repo root: python3 tests_e2e/e2e_flow_web_drift.py"""
import hashlib, json, os, shutil, subprocess, sys, tempfile, threading, urllib.request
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

# 2 batches of 17 injections, a QC at the positions 0, 4, 8, 12, 16 of each; the areas of batch A rise 2 % per injection, those of batch B fall 1.5 %
PER_BATCH = 17
FILES = []
for b in range(2):
    for k in range(PER_BATCH):
        FILES.append({"name": f"DR_{'AB'[b]}{k:02d}", "batch": "AB"[b], "kind": "qc" if k % 4 == 0 else "blank" if k == 6 else "sample", "order": b * PER_BATCH + k + 1,
                      "gain": (1 + 0.02 * k if b == 0 else 1 - 0.015 * k) * ((0.12, 0.05)[b] if k == 6 else 1)})
NAMES = [f["name"] for f in FILES]
ONLY_SAMPLES = (611.2894, 1.3, 7.0e5)      # no peak in a QC file: its areas get no factor
CONTAMINANT = (447.2733, 1.9, 6.0e5)       # the same height in every file, blanks too: «Not in blank» hides it
COMPOUNDS = [(301.1234, 1.0, 1.0e6), (357.2011, 1.6, 8.0e5), (415.3102, 2.2, 1.2e6), (523.4417, 2.8, 9.0e5)]   # m/z, RT (min), height
CYCLE, RT_FROM, RT_TO, SIGMA = 0.01, 0.6, 3.4, 0.04

def write_mzml(path, gain, seed, qc):
    """One file: MS1 centroids every CYCLE min, the compounds with their height times `gain`, and a little noise."""
    rng = np.random.default_rng(seed)
    rts = np.arange(RT_FROM, RT_TO, CYCLE)
    specs, tic = [], []
    for n, rt in enumerate(rts):
        mz = [rng.uniform(100, 900, 60)]; it = [rng.lognormal(np.log(8e3), 0.7, 60)]
        for m, r0, h in COMPOUNDS + [CONTAMINANT] + ([] if qc else [ONLY_SAMPLES]):
            y = h * (1 if m == CONTAMINANT[0] else gain) * np.exp(-0.5 * ((rt - r0) / SIGMA) ** 2) * rng.normal(1, 0.01)
            if y >= 2e3: mz.append(np.array([m * (1 + rng.normal(0, 0.8e-6))])); it.append(np.array([y]))
        mz, it = np.concatenate(mz), np.concatenate(it); o = np.argsort(mz, kind="stable")
        specs.append(sm._scan(n, rt, 1, mz[o], it[o], filt=sm.FILTER1, res=60000)); tic.append(float(it.sum()))
    chroms = [ds._chrom(0, "TIC", rts, np.array(tic))]
    path.write_text(ds._hr_head("exploris", False, path.stem) + f'<spectrumList count="{len(specs)}">' + "".join(specs) + "</spectrumList>"
                    + f'<chromatogramList count="{len(chroms)}">' + "".join(chroms) + "</chromatogramList></run></mzML>", encoding="utf-8")

def sample(f):
    return {"compound": "", "concentration": None, "file": f["name"] + ".mzML", "istd": False, "note": "", "injection_order": f["order"], "replicate": 1, "series": "", "sha256": "", "time": None, "time_confirmed": False,
            "time_min": None, "kind": f["kind"], "blank_kind": None, "concentration_unit": None, "time_unit": "min"}
SAMPLES = json.dumps({"samples": [sample(f) for f in FILES], "schema": "samples/1"}, separators=(",", ":"))
DESIGN = json.dumps({"conditions": [{"levels": {}, "name": "", "replicates": 1}], "comparisons": [], "factors": [], "batches": [{"file": f["name"] + ".mzML", "batch": f["batch"], "sha256": ""} for f in FILES],
                     "reference": None, "schema": "design/1"}, separators=(",", ":"))

def plan(drift):
    """The plan: index → detect → align → gap filling, and (with `drift`) the two corrections of the areas."""
    inputs = [{"name": n + ".mzML", "sha256": "", "type": "mzml"} for n in NAMES] + [{"name": "samples.json", "sha256": "", "type": "samples"}, {"name": "design.json", "sha256": "", "type": "design"}]
    st = [{"id": "idx", "step": "index.mzidx@1", "in": {"source": ["file:" + n + ".mzML" for n in NAMES]}},
          {"id": "det", "step": "features.detect@1", "in": {"index": ["idx.index"]}},
          {"id": "ali", "step": "features.align@1", "in": {"peaks": ["det.peaks"]}},
          {"id": "gap", "step": "features.gapfill@1", "in": {"table": "ali.table", "index": ["idx.index"]}}]
    if drift:
        ins = {"table": "gap.table", "samples": "file:samples.json", "design": "file:design.json"}
        st += [{"id": "lin", "step": "table.drift@1", "in": ins, "params": {"method": "linear"}},
               {"id": "lo", "step": "table.drift@1", "in": ins, "params": {"method": "loess", "span": 0.9}}]
    return {"format": "mzflow/2", "inputs": inputs, "steps": st}

tmp = Path(tempfile.mkdtemp(prefix="flow_drift_"))
site = tmp / "site"; env = dict(os.environ, RUNNER_TEMP=str(tmp / "rt"))
subprocess.run([sys.executable, str(ROOT / "tools" / "build_site.py"), "--out", str(site)], check=True)
from lib_sito import add_wasm; add_wasm(site)
from lib import build_feat; build_feat(site / "static", env)
run = tmp / "run"; run.mkdir()
for i, f in enumerate(FILES): write_mzml(run / (f["name"] + ".mzML"), f["gain"], 100 + i, f["kind"] == "qc")
(run / "samples.json").write_text(SAMPLES); (run / "design.json").write_text(DESIGN)
(run / "drift.json").write_text(json.dumps(plan(True)))
out = run / "out"
nat_run = subprocess.run(["cargo", "run", "--release", "-q", "-p", "mzlab-cli", "--", "flow", "run", str(run / "drift.json"), "--in", str(run), "--out", str(out)], cwd=ROOT, capture_output=True, text=True)
assert nat_run.returncode == 0, nat_run.stderr[-1500:]
data = site / "static" / "dati_flow_drift"; data.mkdir()
for n in NAMES: shutil.copy2(next(out.glob("*-" + n + ".mzidx")), data / (n + ".mzidx"))
NATIVE = {i: (out / (i + ".json")).read_bytes() for i in ("lin", "lo")}

shutil.copy2(out / "gap.mzfeat", data / "gap.mzfeat")
QC = json.loads(subprocess.run(["cargo", "run", "--release", "-q", "-p", "mzlab-cli", "--", "table", "qc", str(out / "gap.mzfeat"), "--samples", str(run / "samples.json")], cwd=ROOT, check=True, capture_output=True, text=True).stdout)

PUT = """async (names) => {
  let d = await navigator.storage.getDirectory();
  for (const p of ["mzlab", "idx"]) d = await d.getDirectoryHandle(p, { create: true });
  for (const n of names) { const w = await (await d.getFileHandle(n + ".mzidx", { create: true })).createWritable(); await (await fetch("static/dati_flow_drift/" + n + ".mzidx")).body.pipeTo(w); }
}"""
# sets the plan and the files of the plan in the open Flow page, runs it, resolves with the events and the error key
RUN = """async ([plan, samples, design]) => {
  const S = document.querySelector('.flx-list').__flow, ev = [], on = e => ev.push(e.detail);
  S.plan.inputs = JSON.parse(JSON.stringify(plan.inputs)); S.plan.steps = JSON.parse(JSON.stringify(plan.steps));
  S.samplesJson = S.samplesJson || {}; S.samplesJson['samples.json'] = samples; S.samplesJson['design.json'] = design;
  document.addEventListener('flow:web-step', on);
  try { await FLOW.runners.web.run(S); return { ev }; }
  catch (e) { return { ev, err: { key: e.key, params: e.params, msg: String(e && e.message || e) } }; }
  finally { document.removeEventListener('flow:web-step', on); }
}"""
# the texts the run kept in OPFS (mzlab/flow/msn/<key>.json = {name, text}), by name
KEPT = """async () => {
  const d = await (await (await navigator.storage.getDirectory()).getDirectoryHandle('mzlab')).getDirectoryHandle('flow'), msn = await d.getDirectoryHandle('msn'), out = {};
  for await (const [n, h] of msn.entries()) if (n !== 'index.json') { const j = JSON.parse(await (await h.getFile()).text()); out[j.name] = j.text; }
  return out;
}"""
PORT = lib.free_port()
srv = subprocess.Popen([sys.executable, str(HERE / "servi.py"), str(PORT), str(site)], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
errs = []; asked = []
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
        pg.on("request", lambda r: asked.append(r.url) if "/flowtab/" in r.url else None)
        pg.goto(URL); pg.wait_for_selector("#drop", timeout=120000)
        pg.wait_for_function("window.QTOOLS", timeout=120000)
        pg.wait_for_selector('#nav button[data-v="flow"]', timeout=120000); pg.click('#nav button[data-v="flow"]')
        pg.wait_for_function("window.FLOW && FLOW.runners && FLOW.runners.web && document.querySelector('.flx-list') && document.querySelector('.flx-list').__flow", timeout=120000)
        pg.evaluate(PUT, NAMES)

        def upstream():
            r = pg.evaluate(RUN, [plan(False), SAMPLES, DESIGN]); assert not r.get("err"), (r.get("err"), r["ev"][-4:])
            for i in ("det", "ali", "gap"): assert any(e["passo"] == i and e["stato"] in ("done", "reused") and e["via"] == "browser" for e in r["ev"]), (i, r["ev"][-6:])   # the gap filling is made with the alignment
            assert not asked, ("the flowtab module was fetched by a plan without table.drift", asked)
        step("a plan without table.drift does not fetch the flowtab module", upstream)

        def first():
            r = pg.evaluate(RUN, [plan(True), SAMPLES, DESIGN]); assert not r.get("err"), (r.get("err"), r["ev"][-4:])
            for i in ("lin", "lo"): assert any(e["passo"] == i and e["stato"] == "done" and e["via"] == "browser" for e in r["ev"]), (i, r["ev"][-6:])
            assert asked, "the flowtab module was not fetched when table.drift ran"
            kept = pg.evaluate(KEPT)
            for i in ("lin", "lo"):
                web = kept.get(i + ".json"); assert web is not None, (i, list(kept))
                nat = NATIVE[i].decode()
                at = next((j for j, (x, y) in enumerate(zip(nat, web)) if x != y), 0)
                assert nat == web and len(web) > 50, (i, "first difference at", at, nat[max(0, at - 80):at + 80], web[max(0, at - 80):at + 80])
                assert hashlib.sha256(web.encode()).hexdigest() == hashlib.sha256(NATIVE[i]).hexdigest(), i
                d = json.loads(web); assert d["schema"] == "deriva/1" and d["factor"], (i, web[:200])
        step("the browser gives the deriva/1 of the native flow run, byte for byte (linear and loess)", first)

        def again():
            before = len(asked)
            r = pg.evaluate(RUN, [plan(True), SAMPLES, DESIGN]); assert not r.get("err"), r
            assert not [e for e in r["ev"] if e["passo"] in ("lin", "lo") and e["stato"] == "running"], r["ev"]
            for i in ("lin", "lo"): assert any(e["passo"] == i and e["stato"] in ("done", "reused") and e["via"] == "browser" for e in r["ev"]), (i, r["ev"][-6:])
            assert len(asked) == before, "the second run fetched the module again"
        step("a second run takes the texts from OPFS", again)

        def rows(key): return pg.evaluate("k => [...document.querySelectorAll(`.flx-res [data-qck=${k}] tbody tr`)].map(r => [...r.children].map(c => c.textContent))", key)
        def pct(v): return f"{v:,.2f}".rstrip("0").rstrip(".") + "%"

        def lists():
            pg.evaluate("""async () => {
              const S = document.querySelector('.flx-list').__flow, file = new File([await (await fetch('static/dati_flow_drift/gap.mzfeat')).arrayBuffer()], 'gap.mzfeat');
              const item = { type: 'table', label: 'gap.mzfeat', file, text: async () => '' }; S.results = { gap: [item] }; S.samples = { 'samples.json': JSON.parse(S.samplesJson['samples.json']) }; await FLOW.openResult(item);
            }""")
            pg.wait_for_selector(".flx-res [data-qck=drift]", timeout=60000)
            assert not pg.locator(".flx-res .qck[open]").count() and not rows("carryover"), "the lists start closed and empty"
            for k in ("carryover", "drift"): pg.locator(f".flx-res [data-qck={k}] summary").focus(); pg.keyboard.press("Enter")
            pg.wait_for_function("[...document.querySelectorAll('.flx-res .qck')].every(e => e.querySelector('tbody tr'))")
            name = [f["file"] for f in QC["file"]]; peaks = QC["blank_peaks"]; assert len(peaks) >= 4 and any(x["carryover_pct"] for x in peaks), peaks
            want = sorted([str(x["id"]), name[x["column"]], "" if x["previous_column"] is None else name[x["previous_column"]], "no peak before" if x["carryover_pct"] is None else pct(x["carryover_pct"])] for x in peaks)
            seen = rows("carryover"); assert sorted(seen) == want[:200], (seen, want)
            shares = [float(r[3][:-1].replace(",", "")) for r in seen if r[3].endswith("%")]; assert shares == sorted(shares, reverse=True), shares
            words = {"too_few_qc": "Too few QC peaks in this batch", "outside_qc": "Injected outside the QC peaks of this feature", "curve_not_positive": "The QC curve falls to zero or below"}
            un = json.loads(NATIVE["lin"])["uncorrected"]; assert un, "the series has no area without a factor"
            assert rows("drift") == [[str(u["id"]), u["batch"], str(u["files"]), words[u["reason"]]] for u in un][:200]
        step("the feature table lists the blank peaks of `table qc` and the areas table.drift left out", lists)

        def opens():
            b = pg.locator(".flx-res [data-qck=carryover] tbody button").first; row = b.inner_text()
            pg.wait_for_function("document.querySelector('.flx-res [data-fc=blank]').getAttribute('aria-pressed') === 'true' && document.querySelectorAll('.flx-res [data-tg]').length")
            lib.hold(pg, 500); opened = pg.evaluate("[...document.querySelectorAll('.flx-res [data-tg]')].map(e => e.dataset.tg)"); b.focus(); pg.keyboard.press("Enter")
            assert row not in opened, "the filter did not hide the contaminant"
            wait = "id => { const r = document.querySelector(`.flx-res [data-tg=\"${id}\"]`); return r && r.getAttribute('aria-expanded') === 'true'; }"
            pg.wait_for_function(wait, arg=row, timeout=30000)
            assert pg.get_attribute(".flx-res [data-fc=blank]", "aria-pressed") == "false", "the filter that hid the row stays on"
        step("a feature of the list opens its row from the keyboard, also one that «Not in blank» hides", opens)

        def fits():
            for w, h in ((1440, 900), (1280, 900), (1180, 820), (820, 1180)):
                pg.set_viewport_size({"width": w, "height": h})
                wide = pg.evaluate("[...document.querySelectorAll('.flx-res .qck')].filter(e => e.scrollWidth > e.clientWidth + 1 || e.getBoundingClientRect().right > innerWidth).map(e => e.dataset.qck)"); assert not wide, (w, wide)
                small = pg.evaluate("[...document.querySelectorAll('.flx-res .qck button, .flx-res .qck summary')].filter(e => e.offsetParent && Math.min(e.offsetWidth, e.offsetHeight) < 24).length"); assert not small, (w, small)
                if os.environ.get("SHOTS"): pg.locator(".flx-res .qck").first.scroll_into_view_if_needed(); pg.screenshot(path=f"{os.environ['SHOTS']}/drift_{w}.png")
        step("the lists fit the desktop and the tablet in both orientations", fits)

        def alone():
            node = pg.evaluate("""async () => {
              const S = document.querySelector('.flx-list').__flow, slot = FLOW.extraResults.map(f => f(S, { ids: ['lo'] })).find(e => e && e.dataset.drift); document.body.append(slot);
              for (let i = 0; i < 100 && !slot.children.length; i++) await new Promise(r => setTimeout(r, 50));
              slot.querySelector('button').click(); slot.remove();
              for (let i = 0; i < 100 && !document.querySelector('.flx-res [data-qck=drift] tbody tr'); i++) await new Promise(r => setTimeout(r, 50));
              return document.querySelectorAll('.flx-res [data-qck=drift] tbody tr').length;
            }""")
            assert node == min(200, len(json.loads(NATIVE["lo"])["uncorrected"])), node
            old = pg.evaluate("""async () => { const say = [];
              for (const text of ['{"schema":"deriva/1","factor":[]}', '{"schema":"deriva/1","uncorrected":[]}', '{"schema":"other"}']) {
                await FLOW.openResult({ type: 'table', label: 'x.json', text: async () => text }); say.push(document.querySelector('.flx-res-body').textContent); }
              return say; }""")
            assert old == ["", "Every measured area was corrected.", "x.json is not a result of «Correct drift»."], old
            many = pg.evaluate("""async () => {
              const uncorrected = Array.from({ length: 20000 }, (_, k) => ({ id: k + 1, batch: 'A', qc_n: 1, files: 3, reason: 'too_few_qc' })), t0 = performance.now();
              await FLOW.openResult({ type: 'table', label: 'x.json', text: async () => JSON.stringify({ schema: 'deriva/1', uncorrected }) }); await new Promise(r => setTimeout(r, 50));
              const box = document.querySelector('.flx-res .qck'), n = () => box.querySelectorAll('tbody tr').length, first = n(); [...box.querySelectorAll('button')].at(-1).click(); return [first, n(), performance.now() - t0];
            }""")
            assert many[:2] == [200, 400] and many[2] < 5000, many
        step("the step opens its list by itself; a file without the list, an empty list and another document are told apart; 20 000 rows are drawn 200 at a time", alone)

        step("no request was left unserved by the engine", lambda: (lambda m: m == [] or (_ for _ in ()).throw(AssertionError(m)))(pg.evaluate("window.MZLAB_LR_MISS || []")))
        b.close()
finally:
    srv.terminate(); shutil.rmtree(tmp, ignore_errors=True)
for s in steps: print(s)
print("page errors:", errs)
sys.exit(1 if any(s[1] != "ok" for s in steps) or errs else 0)
