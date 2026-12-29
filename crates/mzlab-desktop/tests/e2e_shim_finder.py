"""mzFinder in the desktop shim, in Chromium, without Tauri: the page of the desktop (dist/, made by prepare.py: no Pyodide, no wasm-feat/), mzFinder on, against the real native
engine (`cargo run --example serve`, the mzlab:// protocol over HTTP). A synthetic high-resolution series that the engine opens by its path: the identities of
the ions, the Pipeline panel, the tables of other programs and the cuts of a structure; no request names pyodide or wasm-feat. Run from the repository root:
  python3 tools/build_site.py && python3 crates/mzlab-desktop/prepare.py && python3 crates/mzlab-desktop/tests/e2e_shim_finder.py"""
import json, os, re, shutil, subprocess, sys, tempfile, threading, urllib.error, urllib.request
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from playwright.sync_api import sync_playwright

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "tests_e2e"))
import lib  # noqa: F401,E402  (its wait_for_function polls: the page CSP forbids eval)
DIST = ROOT / "crates" / "mzlab-desktop" / "dist"
ENGINE_PORT = lib.free_port()
PARENT = "C21H32N2O2"
steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + (str(e) or repr(e))[:900]))

if not (DIST / "index.html").exists():
    print("  ", ("dist", "FAIL run tools/build_site.py and crates/mzlab-desktop/prepare.py first")); sys.exit(1)
try:
    import numpy  # noqa: F401
except ImportError:
    print("SKIP numpy is needed for the synthetic series"); sys.exit(0)

tmp = Path(tempfile.mkdtemp(prefix="shim_finder_"))
ser = tmp / "ser"
subprocess.run([sys.executable, "tools/feat_mirato.py", "--seed", "2", "--profile", "piccolo", "--scale", "1.0", "--out", str(ser)], cwd=ROOT, check=True, capture_output=True)
files = [f.with_suffix(".mzML") for f in sorted(ser.glob("*.mzidx"))]
CASES = json.loads((ROOT / "tests" / "golden" / "feat" / "finder.json").read_text(encoding="utf-8"))      # frozen answers of the former Python engine


def close(a, b, at=""):
    """the same JSON, numbers to 1e-9 (relative)"""
    if isinstance(a, dict) and isinstance(b, dict):
        assert set(a) == set(b), (at, sorted(set(a) ^ set(b)))
        for k in a:
            close(a[k], b[k], f"{at}.{k}")
    elif isinstance(a, list) and isinstance(b, list):
        assert len(a) == len(b), (at, len(a), len(b))
        for i, (x, y) in enumerate(zip(a, b)): close(x, y, f"{at}[{i}]")
    elif isinstance(a, (int, float)) and isinstance(b, (int, float)) and not isinstance(a, bool):
        assert abs(a - b) <= 1e-9 * max(1.0, abs(a), abs(b)), (at, a, b)
    else:
        assert a == b, (at, a, b)


subprocess.run(["cargo", "build", "-q", "-p", "mzlab-desktop", "--example", "serve"], cwd=ROOT, check=True)
eng = subprocess.Popen([str(ROOT / "target" / "debug" / "examples" / "serve"), str(ENGINE_PORT), *map(str, files)], stdout=subprocess.PIPE, text=True,
                       env={**os.environ, "MZLAB_LIBDIR": str(tmp / "Librerie"), "MZLAB_APP_DIR": str(tmp / "app")})
fids = {}
for line in eng.stdout:
    if line.startswith("FILE "): _, i, name, _size = line.split(); fids[name] = int(i)
    if line.startswith("READY"): break

class Quiet(SimpleHTTPRequestHandler):
    def log_message(self, *a): pass
page = ThreadingHTTPServer(("127.0.0.1", 0), partial(Quiet, directory=str(DIST)))
PAGE_PORT = page.server_address[1]
threading.Thread(target=page.serve_forever, daemon=True).start()

FAKE_TAURI = """try { if (!sessionStorage.getItem("mzlab.run")) sessionStorage.setItem("mzlab.run", "1"); } catch (_) {}    // a running app: no cold start
window.__TAURI__ = { core: { invoke: async () => [] }, event: { listen: async () => () => {} }, window: { getCurrentWindow: () => ({ setTitle: () => {} }) } };"""
def native_route(route):                 # mzlab.localhost -> the engine over HTTP (what the window does with the custom protocol)
    u = route.request.url.replace("http://mzlab.localhost", f"http://127.0.0.1:{ENGINE_PORT}")
    try:
        data = route.request.post_data_buffer if route.request.method == "POST" else None
        with urllib.request.urlopen(urllib.request.Request(u, data=data, method=route.request.method)) as r: status, body, ctype = r.status, r.read(), r.headers["Content-Type"]
    except urllib.error.HTTPError as e: status, body, ctype = e.code, e.read(), e.headers["Content-Type"]
    route.fulfill(status=status, body=body, headers={"Content-Type": ctype, "Access-Control-Allow-Origin": "*"})

errs, reqs = [], []
try:
    with sync_playwright() as p:
        b = p.chromium.launch(executable_path=os.environ.get("MZLAB_CHROMIUM") or None)
        ctx = b.new_context(user_agent="Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/120 Safari/537.36", viewport={"width": 1280, "height": 900}, reduced_motion="reduce")
        ctx.add_init_script(FAKE_TAURI)
        ctx.add_init_script("Object.defineProperty(Navigator.prototype,'hardwareConcurrency',{get:()=>8,configurable:true});")      # few cores turn Light mode on (leggera.js): the package is then loaded on first use, not ahead
        ctx.add_init_script("try{localStorage.setItem('mzlab.mzfinder','1');localStorage.setItem('mzlab.tour.lr',JSON.stringify({stato:'saltato'}));localStorage.setItem('mzlab.bar.hint','1');}catch(_){}")
        ctx.route(re.compile(r"http://mzlab\.localhost/.*"), native_route)
        ctx.on("request", lambda r: reqs.append(r.url))
        pg = ctx.new_page()
        pg.on("pageerror", lambda e: errs.append(str(e)))
        pg.add_init_script("try{localStorage.setItem('mzlab.admin','1');}catch(_){}")      # the mzFinder package loads in the administrator mode
        pg.goto(f"http://127.0.0.1:{PAGE_PORT}/index.html"); pg.wait_for_selector("#drop", timeout=300000)
        pg.wait_for_function("typeof window.TPCALL === 'function' && window.MZLAB_DESKTOP === true", timeout=300000)
        pg.evaluate("() => window.QTOOLS.ensure()")
        def index():
            for f in files:              # as the Data tab does with a file picked in the dialog
                pg.evaluate("""async ([name, fid]) => { for (const body of [{ op: 'lr_put', name, fid }, { op: 'lr_index', name }]) {
                    const r = await fetch('http://mzlab.localhost/rpc', { method: 'POST', body: JSON.stringify(body) }); if (!r.ok) throw new Error(await r.text()); } }""", [f.name, fids[f.name]])
        step("the engine opens the files of the series by their path and builds their indexes", index)
        def identities():
            for fn, key in (("identity_graph", "identity"), ("origin_evidence", "origin")):
                for i, c in enumerate(CASES[key][:5]): close(pg.evaluate("([fn, p]) => window.TPCALL(fn, p)", [fn, c["payload"]]), c["out"], f"{fn} {i}")
            bad = pg.evaluate("() => window.TPCALL('identity_graph', 'not json').then(() => '', e => String(e.message || e))")
            assert bad and "rpc" not in bad, bad
        step("the identities of the ions and the proofs of origin on the native routes (= the frozen answers)", identities)
        def pipeline_pool():
            r = pg.evaluate("""async ([names, rulesUrl, parent]) => {
                const pool = (await import('/static/mzfinder/feat-desktop-pool.js')).createDesktopPool();
                const list = await pool.listIdx(), files = names.map(n => ({ name: n + '.mzidx', path: 'mzlab/idx/' + n + '.mzidx' }));
                const prev = await pool.preview(files[0], ''), stored = await pool.detectAll(files, '');
                const table = await pool.align(stored, files.map(f => f.path), '');
                const rules = new Uint8Array(await (await fetch(rulesUrl)).arrayBuffer());
                const h = await pool.hypotheses({ rules, parent, parentRt: NaN, paths: files.map(f => f.path), recipe: '', structure: '' });
                const e = await pool.evidence({ minutes: files.map(() => NaN), parentMz: NaN, parentRt: NaN, recipe: '' });
                const sha = Array.from(new Uint8Array(await crypto.subtle.digest('SHA-256', e.table))).map(x => x.toString(16).padStart(2, '0')).join('');
                const smp = await pool.table('samples', { files: JSON.stringify({ files: names.map(n => ({ name: n, sha256: '' })) }) });
                const qc = JSON.parse(await pool.table('qc', { samples: smp, spec: '', sha256: sha, polarity: 1 }));
                const csv = await new Blob(await Array.fromAsync(await (await import('/static/mzfinder/feat-desktop-pool.js')).tableFile({ samples: smp, spec: '', sha256: sha, polarity: 1, export_kind: 'full_mzmine' }))).text();
                let wrong = ''; try { await pool.table('qc', { samples: smp, spec: '', sha256: '0'.repeat(64), polarity: 1 }); } catch (x) { wrong = x.key || String(x); }
                return { qc: Array.isArray(qc.file) ? qc.file.length : -1, csv: csv.length, wrong, list, crate: await pool.crateVersion(), prev: Object.keys(prev), n: stored.length, table: table.length, evid: e.table.length, tried: h.tried, reg: !!h.registry };
            }""", [[f.name for f in files], "/static/mzfinder/regole_tp_3.json", PARENT])
            assert all(f.name + ".mzidx" in r["list"] for f in files), r["list"]
            assert r["n"] == len(files) and r["table"] > 100 and r["evid"] >= r["table"] and r["reg"] and r["crate"], r
            assert r["qc"] == len(files) and r["csv"] > 100 and r["wrong"] == "error.featState", (r["qc"], r["csv"], r["wrong"])
            assert "ms" in r["prev"] and "crate" in r["prev"], r["prev"]
        step("Pipeline panel pool: listIdx, preview, detect, align, hypotheses, proofs and the views of the table on the native routes", pipeline_pool)
        def pipeline_panel():
            pg.evaluate("PIPE.open()"); pg.wait_for_function("PIPE.state.crate", timeout=60000); crate = pg.evaluate("PIPE.state.crate")
            gate = {"format": "cancello/2", "crate_version": crate, "data": "2026-10-12", "vista_candidati": True, "vista_tabella": True, "concordanza_mzmine": "passa", "criteri": []}
            pg.evaluate("(c) => { QTOOLS.ctx.files['cancello.json'] = new TextEncoder().encode(JSON.stringify(c)); PIPE.open(); }", gate)
            pg.wait_for_function("document.querySelectorAll('#pr-tab .pr-role').length === %d" % len(files), timeout=60000)
            pg.click("#pr-all"); pg.wait_for_function("PIPER.state.cs.every(c => c.tempo == null || c.tempo_confermato)", timeout=60000)
            try: pg.wait_for_function("!document.querySelector('#pipe-run-go').disabled", timeout=20000)
            except Exception: raise AssertionError(pg.evaluate("[PIPER.state.block, document.querySelector('#pr-warn').textContent, document.querySelector('#pipe-run-msg').textContent, PIPER.state.files]"))
            pg.click("#pipe-run-go")
            pg.wait_for_selector("#pipe-qc .qc #qc-m svg", timeout=600000)
            pg.wait_for_function("(document.querySelector('#ft-n') || {}).textContent && document.querySelector('#ft-n').textContent.includes(' of ')", timeout=120000)
            # the report is saved first: its download must not be taken for the CSV's below
            with pg.expect_download(timeout=60000) as r: pg.click("#px-report")
            assert Path(r.value.path()).read_bytes().startswith(b"<!doctype html>")
            pg.wait_for_function("!document.querySelector('#pipe-exp .err')", timeout=60000)
            # the CSV with `;`: the app writes it in pieces, the page reads them back and saves them after the BOM
            with pg.expect_download(timeout=60000) as d: pg.click("#px-semi")
            got = Path(d.value.path()).read_bytes()
            assert got.startswith("\ufeff".encode()) and b";" in got and got.count(b"\n") > 1, got[:200]
            assert not pg.evaluate("window.MZLAB_LR_MISS && window.MZLAB_LR_MISS.length"), "miss"
        step("Pipeline panel in the app: roles from the native engine, Run, quality control, table, report", pipeline_panel)
        def import_native():
            d = ROOT / "tests" / "data" / "untargeted"
            tab, ann, mgf = ((d / "mzmine" / n).read_text(encoding="utf-8") for n in ("tabella_pos.csv", "annotazioni_pos.csv", "fbmn.mgf"))
            r = pg.evaluate("""async ([tab, ann, mgf]) => {
                await UNT.ready();
                const t = await UNT.build([{ name: 'tabella_pos.csv', text: tab }, { name: 'annotazioni_pos.csv', text: ann }], { pol: 1 });
                await UNT.prime({ features: [{ mz: 184.1332, pol: 1, ann: [{ formula: 'C10H17NO2', adduct: 'M+H' }] }, { mz: 301.1547, pol: 1, ann: [{ formula: 'C10H17NO2', adduct: 'M+H' }] }] }, 20);
                let err = ''; try { await UNT.build([{ name: 'fbmn.mgf', text: mgf }], { pol: 1 }); } catch (e) { err = e.key || String(e); }
                return { n: t.features.length, s: t.samples, mz: t.byId.get('1').mz, has99: t.byId.has('99'), ann: t.features[0].ann[0].cleanName, ok: UNT.checkStructure('C10H17NO2', 184.1332, 'M+H', 1).ok, bad: UNT.checkStructure('C10H17NO2', 301.1547, 'M+H', 1).ok, err };
            }""", [tab, ann, mgf])
            assert r["n"] == 6 and r["s"] == ["Sample_A_pos", "Sample_B_pos"] and r["mz"] == 184.1332 and not r["has99"] and r["ann"] == "Testamine", r
            assert r["ok"] is True and r["bad"] is False and r["err"] == "noTable", r
        step("tables of other programs: mzMine table and annotations read by the native route, structure checks in a batch, a reader error keeps its key", import_native)
        def grafo_native():
            eth = "\n  qqq\n\n  3  2  0  0  0  0  0  0  0  0999 V2000\n    0.0000    0.0000    0.0000 C   0  0  0  0  0  0  0  0  0  0  0  0\n    1.0000    0.0000    0.0000 C   0  0  0  0  0  0  0  0  0  0  0  0\n    2.0000    0.0000    0.0000 O   0  0  0  0  0  0  0  0  0  0  0  0\n  1  2  1  0  0  0  0\n  2  3  1  0  0  0  0\nM  END"
            r = pg.evaluate("""async ([eth]) => {
                const F = await import('/static/disegno-frammenti.js'), pool = (await import('/static/mzfinder/feat-desktop-pool.js')).createDesktopPool();
                const cuts = await F.cutsOf(eth), g = JSON.parse(await pool.analyse('CCO'));
                const part = await (await F.loadWasm()).partial(eth, '+O');
                let bad = ''; try { await (await F.loadWasm()).partial(eth, '-C9H99'); } catch (e) { bad = typeof e === 'string' ? JSON.parse(e).error_key : String(e); }
                return { n: cuts.length, f: cuts[0].sides[0].formula, formula: g.formula, groups: Array.isArray(g.groups), part: JSON.parse(part).formula, bad };
            }""", [eth])
            assert r["n"] == 2 and r["formula"] == "C2H6O" and r["groups"] and r["part"], r
            assert r["bad"].startswith("error.grafo"), r
        step("structure graph: the cuts of a molfile, a partial structure and the SMILES of a parent on the native route", grafo_native)
        def clean():
            bad = [u for u in reqs if re.search(r"pyodide|wasm-feat|mzlab\.zip", u, re.I)]
            assert not bad, bad[:5]
        step("no request names pyodide or wasm-feat", clean)
        b.close()
finally:
    eng.terminate(); page.shutdown()
    shutil.rmtree(tmp, ignore_errors=True)
for s in steps: print(s)
print("page errors:", errs)
sys.exit(1 if any(s[1] != "ok" for s in steps) or errs else 0)
