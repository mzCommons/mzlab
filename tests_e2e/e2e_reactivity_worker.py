"""The Fukui worker of Draw (mzlab/web/reactivity.js, reactivity-worker.js) in Chromium on the real modules `molkit` (3D gate) and `chem` (GFN2-xTB): an answer of `fukui-view/1` for a water
molfile with its sum rules, the optional volume and its own cache entry, a refused flat record with its key, a newer request making the running one stale, `cancel`, and a module with the
wrong SHA-256 that gives no number. Uses site/static/wasm-feat when built there, else builds both modules (cargo, wasm-bindgen); SKIP without cargo or wasm-bindgen.
Run from the repo root: python3 tests_e2e/e2e_reactivity_worker.py"""
# covers: mzlab/web/reactivity.js, mzlab/web/reactivity-worker.js, mzlab/web/feat-manifesto.js
import hashlib, json, os, shutil, socket, subprocess, sys, tempfile, time
from pathlib import Path
from playwright.sync_api import sync_playwright
HERE = Path(__file__).resolve().parent; ROOT = HERE.parent
sys.path.insert(0, str(HERE)); import lib  # noqa: F401,E402  (patches wait_for_function for the CSP)
from flock_util import lock_exclusive  # noqa: E402

WATER = "w\n  x\n\n  3  2  0  0  0  0  0  0  0  0999 V2000\n    0.0000    0.0000    0.1193 O   0  0  0  0  0  0  0  0  0  0  0  0\n    0.0000    0.7632   -0.4770 H   0  0  0  0  0  0  0  0  0  0  0  0\n    0.0000   -0.7632   -0.4770 H   0  0  0  0  0  0  0  0  0  0  0  0\n  1  2  1  0\n  1  3  1  0\nM  END\n"
FLAT = WATER.replace("0.1193", "0.0000").replace("-0.4770", " 0.0000")
MODS = {"molkit": ("mzlab-mol-wasm", "mzlab_mol_wasm"), "chem": ("mzlab-chem-wasm", "mzlab_chem_wasm")}
from lib import Steps  # noqa: E402
step = steps = Steps()

tmp = Path(tempfile.mkdtemp(prefix="reactivity_worker_"))
feat = tmp / "wasm-feat"; feat.mkdir()
built = ROOT / "site" / "static" / "wasm-feat"
if all((built / k / f"{s}_bg.wasm").exists() for k, (_, s) in MODS.items()):
    for k in MODS: shutil.copytree(built / k, feat / k)
elif not (shutil.which("cargo") and shutil.which("wasm-bindgen")):
    print("SKIP cargo and wasm-bindgen are needed to build the modules"); sys.exit(0)
else:
    with open(os.path.join(tempfile.gettempdir(), "mzlab-build-feat.lock"), "w") as lk:   # shares cargo's target/ with lib.build_feat
        lock_exclusive(lk)
        for k, (crate, stem) in MODS.items():
            subprocess.run(["tools/cargo_wasm.sh", "build", "--locked", "--release", "--target", "wasm32-unknown-unknown", "-p", crate], cwd=ROOT, check=True, capture_output=True, env=dict(os.environ, MZLAB_WASM_CDYLIB="1"))
            subprocess.run(["wasm-bindgen", "--target", "web", "--no-typescript", "--out-dir", str(feat / k), f"target/wasm32-unknown-unknown/release/{stem}.wasm"], cwd=ROOT, check=True)

def manifest(wrong=None):
    m = {}
    for k, (_, s) in MODS.items():
        sha = hashlib.sha256((feat / k / f"{s}_bg.wasm").read_bytes()).hexdigest()
        m[k] = {"js": f"{k}/{s}.js", "wasm": f"{k}/{s}_bg.wasm", "sha256": ("0" * 64) if k == wrong else sha}
    return json.dumps(m)
(feat / "manifest.json").write_text(manifest(), encoding="utf-8")
for f in ("reactivity.js", "reactivity-worker.js", "feat-manifesto.js"): shutil.copy(ROOT / "mzlab" / "web" / f, tmp / f)
(tmp / "index.html").write_text('<!doctype html><meta charset=utf-8><title>fukui</title><script type=module>import * as R from "./reactivity.js"; window.R = R; window.ready = true;</script>', encoding="utf-8")

PORT = lib.free_port()
srv = subprocess.Popen([sys.executable, str(HERE / "servi.py"), str(PORT), str(tmp)], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
errs = []
end = time.time() + 30
while True:
    try:
        socket.create_connection(("127.0.0.1", PORT), timeout=1).close(); break
    except OSError:
        if time.time() > end: raise
try:
    with sync_playwright() as p:
        b = p.chromium.launch(); pg = b.new_page()
        pg.on("pageerror", lambda e: errs.append(str(e)))
        pg.goto(f"http://127.0.0.1:{PORT}/index.html"); pg.wait_for_function("window.ready === true")
        run = lambda mol, water=False: pg.evaluate("([m, w]) => R.fukuiView({ molfile: m }, { water: w })", [mol, water])
        def first():
            o = run(WATER)
            assert o["ok"] and not o["cached"], o
            r = json.loads(o["text"])
            assert r["schema"] == "fukui-view/1" and r["solvent"] == "none" and len(r["atoms"]) == 3, r
            for k in ("f_plus", "f_zero", "f_minus"): assert abs(sum(a[k] for a in r["atoms"]) - 1) < 1e-3, k
            assert abs(r["atoms"][0]["q"] + 0.5611) < 0.005, r["atoms"][0]
            assert r["geometry"] == "file" and len(r["map"]["f_minus"]) == r["map"]["nx"] * r["map"]["ny"], r["map"]["nx"]
        step("water: the answer of the worker is fukui-view/1 and keeps the sum rules", first)
        def cached():
            o = run(WATER); assert o["ok"] and o["cached"], o
            assert pg.evaluate("R.fukuiCacheSize()") == 1
            o = run(WATER, True); assert o["ok"] and not o["cached"] and json.loads(o["text"])["solvent"] == "water", o
            assert pg.evaluate("R.fukuiCacheSize()") == 2
        step("the same request comes from the cache; water as solvent is another entry", cached)
        def volume():
            default = run(WATER)
            assert default["cached"] and "volume" not in json.loads(default["text"])
            request = "m => R.fukuiView({molfile: m}, {volume: true})"
            answer = pg.evaluate(request, WATER)
            assert answer["ok"] and not answer["cached"]
            result = json.loads(answer["text"])
            grid = result.pop("volume")
            assert result == json.loads(default["text"]), "sampling changed the original geometry, values or maps"
            nx, ny, nz = grid["n"]
            assert grid["unit"] == "e/A3" and grid["step"] == 0.25
            for name in ("f_plus", "f_minus"):
                values = grid[name]
                assert len(values) == nx * ny * nz and min(values) < 0 < max(values), name
                assert abs(sum(values) * grid["step"] ** 3 - 1) < 0.01, name
            again = pg.evaluate(request, WATER)
            assert again["cached"] and again["text"] == answer["text"]
            assert run(WATER) == default
        step("signed volume is opt-in and cached separately from the original view", volume)
        def refused():
            o = run(FLAT); assert not o["ok"] and o["key"] == "error.fukui.notThreeD", o
        step("a flat record is refused by the gate with its key", refused)
        def stale():
            r = pg.evaluate("""async ([a, b]) => { R.clearFukuiCache(); const p1 = R.fukuiView({ molfile: a }, {}); const p2 = R.fukuiView({ molfile: b }, { water: true }); return [await p1, await p2]; }""", [WATER, WATER])
            assert r[0].get("stale") is True and r[1]["ok"], r
        step("a newer request makes the running one stale", stale)
        def cancelled():
            r = pg.evaluate("""async (m) => { R.clearFukuiCache(); const p = R.fukuiView({ molfile: m }, {}); R.cancelFukui(); const a = await p; const c = await R.fukuiView({ molfile: m }, {}); return [a, c]; }""", WATER)
            assert r[0].get("stale") is True and r[1]["ok"], r
        step("cancel ends the request and the next one starts a new worker", cancelled)
        def wrong_sha():
            (feat / "manifest.json").write_text(manifest("chem"), encoding="utf-8")
            pg2 = b.new_page(); pg2.on("pageerror", lambda e: None)
            pg2.goto(f"http://127.0.0.1:{PORT}/index.html"); pg2.wait_for_function("window.ready === true")
            o = pg2.evaluate("([m]) => R.fukuiView({ molfile: m }, {})", [WATER])
            assert o["ok"] is False and "text" not in o, o
        step("a module with the wrong SHA-256 gives no number", wrong_sha)
        b.close()
finally:
    srv.terminate()
    shutil.rmtree(tmp, ignore_errors=True)
for s in steps: print(s)
print("page errors:", errs)
sys.exit(1 if any(s[1] != "ok" for s in steps) or errs else 0)
