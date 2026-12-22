"""Flow with the installed libraries (FLOW-LIBSET-E2E, #6285; flow/lazy/flow-web-ident.js `installedSet`, mzlab/web/libreria-flow.js): two synthetic `.mzlib` files, one with only negative
spectra, are added in Libraries, «Use installed libraries (ESI+ / ESI−)» of a match step names the right one in the plan with the SHA-256 of its file, and `spectra.match` and `table.match` write the
bytes of `mzlab-cli flow run` on the same files. Another set of libraries changes the match and not the areas; a changed or removed library is refused by name; with nothing installed the
message says so and nothing is downloaded. The control row is measured on desktop and on a tablet in both orientations.
Builds the site and the .wasm of mzFinder and of the library (needs cargo, wasm-bindgen, python3 and numpy: SKIP without).
Run from the repo root: python3 tests_e2e/e2e_flow_installed_libs.py"""
import base64, hashlib, json, os, shutil, subprocess, sys, tempfile, threading, urllib.request
from pathlib import Path
from playwright.sync_api import sync_playwright
HERE = Path(__file__).resolve().parent; ROOT = HERE.parent
sys.path.insert(0, str(ROOT / "tools")); sys.path.insert(0, str(HERE)); import lib  # noqa: F401  (patches wait_for_function for the CSP)

steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e)[:900]))

try: import numpy  # noqa: F401
except ImportError: print("SKIP numpy is needed for the synthetic series"); sys.exit(0)
if not (shutil.which("cargo") and shutil.which("wasm-bindgen")):
    print("SKIP cargo and wasm-bindgen are needed to build the .wasm"); sys.exit(0)

NAMES = ["SIN_blank", "SIN_t0", "SIN_t10min"]
ONE = "SIN_t10min"
KIND = {"SIN_blank": ("blank", None), "SIN_t0": ("t0", 0), "SIN_t10min": ("sample", 10)}
def sample(n, i):
    kind, t = KIND[n]
    return {"compound": "", "concentration": None, "file": n + ".mzML", "istd": False, "note": "", "injection_order": i + 1, "replicate": 1, "series": "", "sha256": "", "time": t, "time_confirmed": False,
            "time_min": t, "kind": kind, "blank_kind": None, "concentration_unit": None, "time_unit": "min"}
SAMPLES = json.dumps({"samples": [sample(n, i) for i, n in enumerate(NAMES)], "schema": "samples/1"}, separators=(",", ":"))
sha = lambda b: hashlib.sha256(b if isinstance(b, bytes) else b.encode()).hexdigest()

tmp = Path(tempfile.mkdtemp(prefix="flow_installed_"))
site = tmp / "site"; env = dict(os.environ, RUNNER_TEMP=str(tmp / "rt"))
subprocess.run([sys.executable, str(ROOT / "tools" / "build_site.py"), "--out", str(site)], check=True)
from lib_sito import add_wasm; add_wasm(site)
from lib import build_feat; build_feat(site / "static", env)
if not (site / "static" / "wasm-lib" / "mzlab_lib_wasm.js").exists():
    subprocess.run(["cargo", "build", "--locked", "--release", "--target", "wasm32-unknown-unknown", "-p", "mzlab-lib-wasm"], cwd=ROOT, check=True, capture_output=True)
    subprocess.run(["wasm-bindgen", "--target", "web", "--no-typescript", "--out-dir", str(site / "static" / "wasm-lib"), "target/wasm32-unknown-unknown/release/mzlab_lib_wasm.wasm"], cwd=ROOT, check=True)
subprocess.run([sys.executable, "tools/feat_synthetic.py", str(tmp / "ser"), "--only", "identita"], cwd=ROOT, check=True, capture_output=True)
run = tmp / "run"; run.mkdir()
for n in NAMES: shutil.copy2(tmp / "ser" / "identita" / (n + ".mzML"), run / (n + ".mzML"))
(run / "samples.json").write_text(SAMPLES)

def native(plan, name):
    (run / (name + ".json")).write_text(json.dumps(plan)); out = run / ("out_" + name)
    subprocess.run(["cargo", "run", "--release", "-q", "-p", "mzlab-cli", "--", "flow", "run", str(run / (name + ".json")), "--in", str(run), "--out", str(out)], cwd=ROOT, check=True, capture_output=True)
    return out

# the libraries are made from the first MS2 of one file of the series: the true pair (positive), a second positive library that repeats it, and a negative one
PLAN0 = {"format": "mzflow/2", "inputs": [{"name": ONE + ".mzML", "sha256": "", "type": "mzml"}], "steps": [{"id": "s", "step": "spectra.ms2@1", "in": {"source": ["file:" + ONE + ".mzML"]}}]}
block = (native(PLAN0, "plan0") / "s.mgf").read_text().split("BEGIN IONS")[1].split("END IONS")[0].strip().splitlines()
prec = float(next(x for x in block if x.startswith("PEPMASS=")).split("=")[1].split()[0])
peaks = [tuple(map(float, x.split()[:2])) for x in block if "=" not in x]
def mzlib(name, entry, mode, adduct, prec=prec):
    (tmp / "x.msp").write_text(f"Name: {entry}\nPrecursorMZ: {prec}\nPrecursor_type: {adduct}\nIon_mode: {mode}\nInChIKey: AAAAAAAAAAAAAA-UHFFFAOYSA-N\nNum Peaks: {len(peaks)}\n" + "\n".join(f"{m:.5f}\t{i:.1f}" for m, i in peaks) + "\n\n")
    subprocess.run(["cargo", "run", "--release", "-q", "-p", "mzlab-lib", "--example", "build", "--", str(tmp / "x.msp"), str(run / name)], cwd=ROOT, check=True, capture_output=True)
    return (run / name).read_bytes()
FILES = {"syn-pos.mzlib": mzlib("syn-pos.mzlib", "TruePair", "Positive", "[M+H]+"), "syn-neg.mzlib": mzlib("syn-neg.mzlib", "OnlyNegative", "Negative", "[M-H]-"),
         "syn-pos2.mzlib": mzlib("syn-pos2.mzlib", "TruePairAgain", "Positive", "[M+H]+")}

PARAMS = {"top_n": 5, "tol_da": 0.02, "precursor_ppm": 10, "min_shared": 1, "min_score": 0.3}
def plan(libs=()):
    port = {"library": ["file:" + n for n in libs]} if libs else {}
    return {"format": "mzflow/2", "inputs": [{"name": n + ".mzML", "sha256": "", "type": "raw"} for n in NAMES] + [{"name": "samples.json", "sha256": "", "type": "samples"}]
            + [{"name": n, "sha256": sha(FILES[n]), "type": "library"} for n in libs],
            "steps": [{"id": "s", "step": "spectra.ms2@1", "in": {"source": ["file:" + ONE + ".mzML"]}},
                      {"id": "m", "step": "spectra.match@1", "in": {"query": "s.spectra", **port}, "params": PARAMS},
                      {"id": "idx", "step": "index.mzidx@1", "in": {"source": ["file:" + n + ".mzML" for n in NAMES]}},
                      {"id": "det", "step": "features.detect@1", "in": {"index": ["idx.index"]}},
                      {"id": "ali", "step": "features.align@1", "in": {"peaks": ["det.peaks"]}},
                      {"id": "t", "step": "table.match@1", "in": {"table": "ali.table", "samples": "file:samples.json", "index": ["idx.index"], **port}, "params": PARAMS}]}
POS, TWO = ["syn-pos.mzlib"], ["syn-pos.mzlib", "syn-pos2.mzlib"]
out1, out2 = native(plan(POS), "one"), native(plan(TWO), "two")
NAT = {k: {f: (o / f).read_text() for f in ("m.json", "t.json")} for k, o in (("one", out1), ("two", out2))}
assert "TruePair" in NAT["one"]["m.json"] and "TruePair" in NAT["one"]["t.json"], "the native run finds the pair"
data = site / "static" / "dati_flow_inst"; data.mkdir()
for n in NAMES: shutil.copy2(out1 / ("idx-" + n + ".mzidx"), data / (n + ".mzidx"))
shutil.copy2(run / (ONE + ".mzML"), data / (ONE + ".mzML"))

PUT = """async (names) => {
  let d = await navigator.storage.getDirectory();
  for (const p of ["mzlab", "idx"]) d = await d.getDirectoryHandle(p, { create: true });
  for (const n of names) { const w = await (await d.getFileHandle(n + ".mzidx", { create: true })).createWritable(); await (await fetch("static/dati_flow_inst/" + n + ".mzidx")).body.pipeTo(w); }
}"""
HOLD = """async (name) => { const b = await (await fetch("static/dati_flow_inst/" + name + ".mzML")).blob(); window.MZLAB_RUST.noteUpload(name + ".mzML", b); return b.size; }"""
ADD = """async ([name, b64]) => { const u = Uint8Array.from(atob(b64), c => c.charCodeAt(0)); await LIB.call("add", { file: new File([u], name) }); }"""
SET = """([plan, samples]) => { const S = document.querySelector('.flx-list').__flow; S.plan.inputs = plan.inputs; S.plan.steps = plan.steps; S.samplesJson = { 'samples.json': samples }; S.refresh(null, true); }"""
LIBS = """() => { const S = document.querySelector('.flx-list').__flow; return S.plan.inputs.filter(i => i.type === 'library').map(i => [i.name, i.sha256, S.samplesJson[i.name]]); }"""
WIRE = """() => { const S = document.querySelector('.flx-list').__flow, of = id => S.plan.steps.find(s => s.id === id); of('t').in.library = FLOW.refs(of('m'), 'library'); }"""
RUN = """async () => {
  const S = document.querySelector('.flx-list').__flow, ev = [], on = e => ev.push(e.detail);
  document.addEventListener('flow:web-step', on);
  try { await FLOW.runners.web.run(S); return { ev }; }
  catch (e) { return { ev, err: { key: e.key, params: e.params, msg: String(e && e.message || e) } }; }
  finally { document.removeEventListener('flow:web-step', on); }
}"""
KEPT = """async (name) => {
  const d = await (await (await navigator.storage.getDirectory()).getDirectoryHandle('mzlab')).getDirectoryHandle('flow'), msn = await d.getDirectoryHandle('msn');
  const all = [];                                        // the results of an earlier set of libraries stay in the cache: the newest one is the one of this run
  for await (const [n, h] of msn.entries()) if (n !== 'index.json') { const f = await h.getFile(), j = JSON.parse(await f.text()); if (j.name === name) all.push([f.lastModified, j.text]); }
  return all.sort((a, b) => b[0] - a[0]).map(x => x[1]);
}"""
ROW = """() => [...document.querySelectorAll('.fl-results button')].filter(b => /library file|installed/i.test(b.title)).map(b => { const r = b.getBoundingClientRect(); return { t: b.textContent, w: r.width, h: r.height, x: r.left, r: r.right, vw: innerWidth }; })"""
SHOTS = os.environ.get("MZLAB_SHOTS")
PORT = lib.free_port()
srv = subprocess.Popen([sys.executable, str(HERE / "servi.py"), str(PORT), str(site)], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
errs, asked = [], []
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
        pg.on("request", lambda r: asked.append(r.url))
        pg.goto(URL); pg.wait_for_selector("#drop", timeout=120000)
        pg.wait_for_function("!!(window.QTOOLS && window.LIB && window.MZLAB_RUST && window.MZLAB_RUST.noteUpload)", timeout=120000)
        pg.evaluate(HOLD, ONE); pg.evaluate(PUT, NAMES)
        pg.wait_for_selector('#nav button[data-v="flow"]', timeout=120000); pg.click('#nav button[data-v="flow"]')
        pg.wait_for_function("window.FLOW && FLOW.runners && FLOW.runners.web && document.querySelector('.flx-list') && document.querySelector('.flx-list').__flow", timeout=120000)
        button = lambda label: pg.locator(f'button[title*="installed libraries ({label})" i]').first
        say = lambda: pg.locator(".fl-results [role=status]").all_text_contents()
        def select():
            name = pg.evaluate("FLOW.nameOf('spectra.match')[0]")
            pg.locator(".fln", has_text=name).first.click()
            button("ESI+").wait_for(timeout=30000)
        def press(label, text):
            button(label).focus(); pg.keyboard.press("Enter")
            pg.wait_for_function("() => [...document.querySelectorAll('.fl-results [role=status]')].some(e => e.textContent.includes(" + json.dumps(text) + "))", timeout=60000)
        def ran(states):
            r = pg.evaluate(RUN); assert not r.get("err"), (r["err"], r["ev"][-4:])
            for i, want in states.items():
                assert any(e["passo"] == i and e["stato"] == want and e["via"] == "browser" for e in r["ev"]), (i, want, [e for e in r["ev"] if e["passo"] == i][-3:])
            return r["ev"]
        def refused(key, name):
            r = pg.evaluate(RUN); assert (r.get("err") or {}).get("key") == key and r["err"]["params"].get("input") == name, (r.get("err"), r["ev"][-4:])
        def same(kind):
            for f, nat in NAT[kind].items():
                web = pg.evaluate(KEPT, f); assert web and web[0] == nat, (kind, f, "position of the native text", web.index(nat) if nat in web else None, "site", (web or [""])[0][:300], "native", nat[:300])

        pg.evaluate(SET, [plan(), SAMPLES]); select()
        def nothing():
            at = len(asked); press("ESI+", "No library is installed for this ion mode")
            assert pg.evaluate(LIBS) == [], pg.evaluate(LIBS)
            away = [u for u in asked[at:] if "librerie/" in u or not u.startswith((URL, "blob:"))]; assert not away, away
        step("nothing installed: the message says so and nothing is downloaded", nothing)
        def controls():
            for w, h, name in ((1280, 900, "desktop-1280"), (1440, 900, "desktop-1440"), (1180, 820, "tablet-landscape"), (820, 1180, "tablet-portrait")):
                pg.set_viewport_size({"width": w, "height": h}); lib.frames(pg)
                button("ESI+").scroll_into_view_if_needed()
                row = [c for c in pg.evaluate(ROW) if c["w"]]
                assert len(row) == 2 and all(c["w"] >= 24 and c["h"] >= 24 and c["x"] >= 0 and c["r"] <= c["vw"] + 0.5 for c in row), (name, row)
                if SHOTS: pg.screenshot(path=f"{SHOTS}/{name}.png")
            pg.set_viewport_size({"width": 1280, "height": 900})
        step("the control row fits and has targets of 24 px or more on desktop and tablet", controls)
        def esi_pos():
            for n in ("syn-pos.mzlib", "syn-neg.mzlib"): pg.evaluate(ADD, [n, base64.b64encode(FILES[n]).decode()])
            press("ESI+", "syn-pos")
            assert pg.evaluate(LIBS) == [["syn-pos.mzlib", sha(FILES["syn-pos.mzlib"]), "installed:f:syn-pos.mzlib"]], pg.evaluate(LIBS)
            assert pg.evaluate("document.activeElement.title.includes('ESI+')"), "the focus stays on the button"
        step("ESI+ names only the positive library in the plan, with the SHA-256 of its file", esi_pos)
        def run_one(): pg.evaluate(WIRE); ran({"s": "done", "m": "done", "ali": "done", "t": "done"}); same("one")
        step("spectra.match and table.match write the files of the native flow run", run_one)
        def run_two():
            pg.evaluate(ADD, ["syn-pos2.mzlib", base64.b64encode(FILES["syn-pos2.mzlib"]).decode()])
            press("ESI+", "2 installed libraries"); assert [x[0] for x in pg.evaluate(LIBS)] == TWO
            pg.evaluate(WIRE); again = ran({"m": "done", "t": "done"}); same("two")
            assert not [e for e in again if e["passo"] in ("s", "idx", "det", "ali") and e["stato"] not in ("waiting", "reused")], again
        step("another set of libraries runs the matches again and keeps the areas; the bytes are the native ones", run_two)
        def changed():
            pg.evaluate("() => { const S = document.querySelector('.flx-list').__flow; S.plan.steps.find(s => s.id === 'm').params.min_score = 0.31; S.refresh(null); }")   # results already made from the named bytes stay valid: a new parameter makes the step read the library again
            pg.evaluate(ADD, ["syn-pos2.mzlib", base64.b64encode(FILES["syn-pos.mzlib"]).decode()]); refused("err.flow.library.changed", "syn-pos2.mzlib")
            pg.evaluate("LIB.call('remove', { id: 'f:syn-pos2.mzlib' })"); refused("err.flow.library.missing", "syn-pos2.mzlib")
        step("a changed or removed library is refused by name", changed)
        def esi_neg():
            # a file of the user has the name of the library: it stays as it is; the other step keeps its own set
            pg.evaluate("""() => { const S = document.querySelector('.flx-list').__flow; S.plan.inputs.push({ name: 'syn-neg.mzlib', sha256: 'mine', type: 'library' }); S.samplesJson['syn-neg.mzlib'] = 'my own text'; }""")
            select(); press("ESI−", "syn-neg"); libs = {n: (h, c) for n, h, c in pg.evaluate(LIBS)}
            assert libs["syn-neg.mzlib"] == ("mine", "my own text"), libs
            assert libs["syn-neg (2).mzlib"] == (sha(FILES["syn-neg.mzlib"]), "installed:f:syn-neg.mzlib"), libs
            refs = pg.evaluate("() => { const S = document.querySelector('.flx-list').__flow; return ['m', 't'].map(id => FLOW.refs(S.plan.steps.find(s => s.id === id), 'library')); }")
            assert refs == [["file:syn-neg (2).mzlib"], ["file:" + n for n in TWO]], refs
        step("ESI− takes the place of the positive set of its step only, and never the name of a file of the user", esi_neg)
        b.close()
finally:
    srv.terminate(); shutil.rmtree(tmp, ignore_errors=True)
for s in steps: print(s)
print("page errors:", errs)
sys.exit(1 if any(s[1] != "ok" for s in steps) or errs else 0)
