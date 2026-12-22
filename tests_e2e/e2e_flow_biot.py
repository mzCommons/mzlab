"""Flow, BioTransformer by file exchange (flow/lazy/flow-biot.js): the parent card downloads the input file of the tool (the bytes of `mzlab-cli mol biot`, tests/dati/biotransformer.json,
through `tp_biot` of the hr .wasm); the form of tp.generate takes the synthetic output file tests/dati/biotransformer_output.csv on the `imported` input (checked by the engine, kept with
its SHA-256, shown as an imported list and not as a parent); the run in this browser gives the registry of the native `flow run` of the same plan, and its view lists the rows left out.
Builds the site and the .wasm of mzFinder (needs cargo and wasm-bindgen: SKIP without). Run from the repo root: python3 tests_e2e/e2e_flow_biot.py"""
import hashlib, json, os, re, shutil, subprocess, sys, tempfile, threading, urllib.request
from pathlib import Path
from playwright.sync_api import sync_playwright
HERE = Path(__file__).resolve().parent; ROOT = HERE.parent
sys.path.insert(0, str(ROOT / "tools")); sys.path.insert(0, str(HERE)); import lib  # noqa: F401  (patches wait_for_function for the CSP)
from lib import wait_for_js

steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e)[:900]))

if not (shutil.which("cargo") and shutil.which("wasm-bindgen")):
    print("SKIP cargo and wasm-bindgen are needed to build crates/mzlab-feat-wasm"); sys.exit(0)

FX = json.loads((ROOT / "tests" / "dati" / "biotransformer.json").read_text(encoding="utf-8"))
OUT = ROOT / FX["read"]["file"]
SMILES = FX["export"]["cli"][0].split(":", 1)[1]
PLAN = {"format": "mzflow/2", "inputs": [{"name": "parent.txt", "sha256": "", "type": "structure"}, {"name": "s.mzML", "sha256": "", "type": "mzml"}], "steps": [{"id": "g", "step": "tp.generate@1", "in": {"parent": "file:parent.txt"}}]}

tmp = Path(tempfile.mkdtemp(prefix="flow_biot_"))
site = tmp / "site"; env = dict(os.environ, RUNNER_TEMP=str(tmp / "rt"))
subprocess.run([sys.executable, str(ROOT / "tools" / "build_site.py"), "--out", str(site)], check=True)
from lib_sito import add_wasm; add_wasm(site)
from lib import build_feat; build_feat(site / "static", env)

def native():
    """the registry of `mzlab-cli flow run` on the plan with the output file on `imported`"""
    d = tmp / "nat"; d.mkdir()
    plan = dict(PLAN, inputs=[PLAN["inputs"][0], {"name": OUT.name, "sha256": "", "type": "structure"}], steps=[dict(PLAN["steps"][0], **{"in": {"parent": "file:parent.txt", "imported": ["file:" + OUT.name]}})])
    (d / "plan.json").write_text(json.dumps(plan)); (d / "parent.txt").write_text(SMILES); shutil.copy(OUT, d / OUT.name)
    subprocess.run(["cargo", "run", "-q", "-p", "mzlab-cli", "--", "flow", "run", str(d / "plan.json"), "--in", str(d), "--out", str(d / "out")], cwd=ROOT, check=True, capture_output=True)
    return (d / "out" / "g.json").read_text()

# the scheduler of the live session needs one file open (an index in OPFS), though tp.generate reads only the parent and the lists
data = site / "static" / "dati_flow_tp"; data.mkdir()
ser = tmp / "ser"
subprocess.run([sys.executable, "tools/feat_mirato.py", "--seed", "2", "--profile", "piccolo", "--scale", "1.0", "--out", str(ser)], cwd=ROOT, check=True, capture_output=True)
shutil.copy2(sorted(ser.glob("*.mzidx"))[0], data / "s.mzidx")
PUT = """async () => {
  let d = await navigator.storage.getDirectory();
  for (const p of ["mzlab", "idx"]) d = await d.getDirectoryHandle(p, { create: true });
  const w = await (await d.getFileHandle("s.mzidx", { create: true })).createWritable(); await (await fetch("static/dati_flow_tp/s.mzidx")).body.pipeTo(w);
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
        b = p.chromium.launch(); pg = b.new_context(viewport={"width": 1400, "height": 1000}, reduced_motion="reduce", accept_downloads=True).new_page()
        pg.add_init_script("try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');localStorage.setItem('mzlab.panels.side_by_side.hint','1');localStorage.setItem('mzlab.admin','1');}catch(_){}")
        pg.on("pageerror", lambda e: errs.append(str(e) + " " + str(getattr(e, "stack", ""))[:400]))
        pg.on("console", lambda m: errs.append(m.text) if m.type == "error" and "GL Driver" not in m.text else None)
        pg.goto(URL); pg.wait_for_selector("#drop", timeout=120000)
        pg.wait_for_function("window.QTOOLS", timeout=120000)
        pg.evaluate(PUT)
        pg.wait_for_selector('#nav button[data-v="flow"]', timeout=120000); pg.click('#nav button[data-v="flow"]')
        pg.wait_for_function("window.FLOW && FLOW.runners && FLOW.runners.web && document.querySelector('.flx-list') && document.querySelector('.flx-list').__flow", timeout=120000)
        pg.evaluate("""async ([plan, smiles]) => { const S = FLOW.current; S.plan = JSON.parse(JSON.stringify(plan)); await FLOW.parentSet(S, S.plan.inputs[0], smiles); S.redraw(); }""", [PLAN, SMILES])

        def input_file():
            pg.click('.fln:has-text("Parent structure")')
            pg.wait_for_selector("[data-biot=input]", timeout=60000)
            with pg.expect_download() as d: pg.click("[data-biot=input]")
            got = Path(d.value.path()).read_text(encoding="utf-8")
            assert d.value.suggested_filename == "biotransformer-input.txt", d.value.suggested_filename
            assert got == FX["export"]["input"], got
        step("the parent card downloads the input file of mol biot", input_file)

        def output_file():
            pg.locator(".fln", has_text=re.compile("Transformation products|Predict transformation products")).first.click()
            pg.wait_for_selector("[data-biot=lists]", timeout=30000)
            pg.set_input_files("[data-biot=pick]", str(OUT))
            wait_for_js(pg, "/rows read|not added/.test((document.querySelector('[data-biot=note]') || {}).textContent || '')")
            said = pg.inner_text("[data-biot=note]")
            assert f"{OUT.name}: 6 rows read, 3 kept, 3 left out." in said, said
            plan = pg.evaluate("() => FLOW.current.plan")
            inp = next(i for i in plan["inputs"] if i["name"] == OUT.name)
            assert inp["type"] == "structure" and inp["sha256"] == hashlib.sha256(OUT.read_bytes()).hexdigest(), inp
            assert plan["steps"][0]["in"]["imported"] == ["file:" + OUT.name], plan["steps"][0]
            assert plan["steps"][0]["in"]["parent"] == "file:parent.txt", plan["steps"][0]
            assert OUT.name in pg.inner_text("[data-biot=lists]")
            assert pg.locator('.fln:has-text("Imported compounds")').count() == 1
        step("tp.generate takes the output file on its imported input", output_file)

        def bad_file():
            pg.set_input_files("[data-biot=pick]", files=[{"name": "wrong.csv", "mimeType": "text/csv", "buffer": b"a,b\n1,2\n"}])
            wait_for_js(pg, "/wrong.csv was not added/.test((document.querySelector('[data-biot=note]') || {}).textContent || '')")
            assert not any(i["name"] == "wrong.csv" for i in pg.evaluate("() => FLOW.current.plan.inputs"))
        step("a file without a formula or mass column is refused with the engine's text", bad_file)

        def run_and_view():
            r = pg.evaluate("""async () => { const S = FLOW.current; try { const r = await FLOW.runners.web.run(S); FLOW.webMsnAfterRun(S, r.files); return { text: (r.files.find(f => f.id === 'g') || {}).text }; }
              catch (e) { return { err: { key: e.key, params: e.params, message: String(e && e.message), stack: String(e && e.stack).slice(0, 600) } }; } }""")
            assert not r.get("err"), r
            assert r["text"] == native(), r["text"][:300]
            assert json.loads(r["text"])["imported"]["skipped"] == [{"list": 0, "line": 2, "reason": "query"}, {"list": 0, "line": 6, "reason": "no_formula_or_mass"}, {"list": 0, "line": 7, "reason": "formula"}]
            pg.evaluate("() => FLOW.openResult(FLOW.current.results.g.find(i => i.type === 'transform'))")
            wait_for_js(pg, "document.querySelector('.flx-res [data-biot=imported]')")
            t = pg.inner_text(".flx-res")
            assert "rows read 6, kept 3, left out 3" in t, t
            assert "the parent itself" in t and "no formula and no mass" in t and "the formula cannot be read" in t and OUT.name in t, t
        step("the run in this browser equals flow run and the view lists the rows left out", run_and_view)
        b.close()
finally:
    srv.terminate(); shutil.rmtree(tmp, ignore_errors=True)
for s in steps: print(s)
print("page errors:", errs)
sys.exit(1 if any(s[1] != "ok" for s in steps) or errs else 0)
