"""A Thermo .raw is read by the engine THROUGH the `thermo` readers module (crates/mzlab-lettori-wasm, mzlab/web/lettore-esterno.js, crates/mzlab-wasm/src/external.rs): no mzML in between, the module is downloaded
only when a .raw arrives, and what the page shows is what the engine gave while the Thermo reader was linked in it: the TIC, a scan and «Download .mzML» (byte for byte) against `raw_reference`
(crates/mzlab-core/examples, the reader of the core). Needs the private data repository (the data repository found by tools/dati_percorsi.py, or MZLAB_DATI: the smallest .raw of dati/HRMS; skipped without it), cargo, the site and both .wasm:
python tools/build_site.py, tools/build_lettori_wasm.sh site/static (MZLAB_PIPE_SITE=<built site> reuses a site). Run from the repo root: python3 tests_e2e/e2e_thermo_modulo.py"""
# covers: mzlab/web/rust-nativo, mzlab/web/lettore-esterno, mzlab/web/carica-modulo, mzlab/web/idx-worker, crates/
import hashlib, json, os, shutil, socket, subprocess, sys, tempfile, threading
from pathlib import Path
from playwright.sync_api import sync_playwright
HERE = Path(__file__).resolve().parent; ROOT = HERE.parent
sys.path.insert(0, str(ROOT / "tools")); sys.path.insert(0, str(HERE)); import lib  # noqa: F401  (patches wait_for_function for the CSP)
import agilent_sintetico
from dati_percorsi import percorso

steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e)[:900]))

def find_raw():
    hrms = percorso("dati/HRMS")
    raws = [p for p in hrms.rglob("*.raw") if p.is_file()] if hrms else []
    return min(raws, key=lambda p: p.stat().st_size) if raws else None

raw = find_raw()
if raw is None:
    print("   SKIP e2e_thermo_modulo: no .raw in the data repository (MZLAB_DATI)"); sys.exit(0)
tmp = Path(tempfile.mkdtemp(prefix="thermo_"))
reuse = os.environ.get("MZLAB_PIPE_SITE")
site = Path(reuse) if reuse else tmp / "site"
if not reuse:
    subprocess.run([sys.executable, str(ROOT / "tools" / "build_site.py"), "--out", str(site)], check=True)
    from lib_sito import add_wasm; add_wasm(site)
    src = ROOT / "site" / "static" / "wasm-lettori"
    assert (src / "manifest.json").exists(), "build it: tools/build_lettori_wasm.sh site/static"
    shutil.copytree(src, site / "static" / "wasm-lettori", dirs_exist_ok=True)
# what the reader of the core gives (the engine's path before the reader moved to the module)
ref_mzml = tmp / "ref.mzML"
out = subprocess.run(["cargo", "run", "--release", "-q", "-p", "mzlab-core", "--example", "raw_reference", "--", str(raw), str(ref_mzml)], cwd=ROOT, check=True, capture_output=True, text=True).stdout
ref = json.loads(out); ref_sha = hashlib.sha256(ref_mzml.read_bytes()).hexdigest(); name = raw.stem + ".mzML"
folder = agilent_sintetico.write(tmp / "serie", "uno.D", 40).parent

PORT = lib.free_port()
srv = subprocess.Popen([sys.executable, str(HERE / "servi.py"), str(PORT), str(site)], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
for _ in range(100):
    try: socket.create_connection(("127.0.0.1", PORT), 1).close(); break
    except OSError: threading.Event().wait(0.1)
errs = []; asked = []
def page(b, wasm_log):
    pg = b.new_context(viewport={"width": 1280, "height": 900}, reduced_motion="reduce").new_page()
    pg.on("pageerror", lambda e: errs.append(str(e)))
    pg.on("request", lambda r: wasm_log.append(r.url) if "wasm-lettori/" in r.url else None)
    pg.add_init_script("try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');localStorage.setItem('mzlab.panels.side_by_side.hint','1');}catch(_){}")
    pg.goto(f"http://127.0.0.1:{PORT}/"); pg.wait_for_selector("#drop", timeout=120000)
    pg.wait_for_function("window.MZLAB_RUST_READY !== undefined", timeout=60000)
    return pg
J = "async u => { const r = await fetch(u); return await r.json(); }"
SHA = """async n => { const rb = await window.MZLAB_RUST_READY, f = CONV.files.get(n) || await rb.nativeToMzml(n, 1 << 20, undefined, undefined);
  const h = await crypto.subtle.digest("SHA-256", await f.arrayBuffer()); return Array.from(new Uint8Array(h), b => b.toString(16).padStart(2, "0")).join(""); }"""
res = {}
try:
    with sync_playwright() as p:
        b = p.chromium.launch(executable_path=os.environ.get("MZLAB_CHROMIUM") or None, args=["--unlimited-storage"])       # the big .raw is copied into OPFS: a headless browser can have a small quota
        thermo = []; pg = page(b, thermo)
        def opens():
            pg.evaluate("() => { window.__early = null; addEventListener('mzlab-index', e => { const d = e.detail; if (d.early_tic && !window.__early) window.__early = { tic: d.early_tic, at: d.phase }; }); }")
            pg.set_input_files("#pick", str(raw))
            pg.wait_for_function("document.querySelectorAll('#flist input[data-k=use]').length >= 1", timeout=300000)
            names = pg.evaluate("ST.files.map(x => x.name)"); assert names == [name], names
            assert pg.evaluate("async n => (await window.MZLAB_RUST_READY).isNative(n)", name), "the .raw is not read as it is"
            pg.click("#opbtn"); pg.wait_for_function("E.files.length >= 1 && E.pending.length === 0", timeout=300000)
        step("a .raw is listed as an mzML and read as it is (no mzML made)", opens)
        def downloaded():
            fams = {u.split("wasm-lettori/")[1].split("/")[0] for u in thermo}
            assert "thermo" in fams and fams <= {"thermo", "manifest.json"}, thermo
        step("only the module `thermo` is downloaded (with the manifest)", downloaded)
        def tic():
            t = pg.evaluate(J, "api/chrom?k=0&level=1"); y = t.get("y") or t.get("tic")
            assert len(t["rt"]) == len(ref["tic"]["rt"]), (len(t["rt"]), len(ref["tic"]["rt"]))
            assert all(abs(a - c) <= 1e-3 + 1e-3 * abs(c) for a, c in zip(t["rt"], ref["tic"]["rt"])), "rt"
            bad = [(i, a, c) for i, (a, c) in enumerate(zip(y, ref["tic"]["y"])) if abs(a - c) > 0.06 + 1e-4 * abs(c)]
            assert not bad, ("tic", len(bad), bad[:3], list(t.keys()))
        step("the TIC is the one of the reader of the core", tic)
        def early():
            e = pg.evaluate("window.__early"); assert e, "no provisional TIC while the .raw was loaded"
            assert e["at"] == "read", f"the provisional TIC of a .raw comes during the copy, not with the index: {e['at']}"
            # against the reader, whose TIC is the one written in the file: the route of the opened file rounds the time to 4 decimals and gives the sum of the points of each scan
            assert e["tic"]["rt"] == ref["tic"]["rt"], ("rt", len(e["tic"]["rt"]), len(ref["tic"]["rt"]))
            assert e["tic"]["y"] == ref["tic"]["y"], "tic"
            t = pg.evaluate(J, "api/chrom?k=0&level=1")
            assert [round(x, 4) for x in e["tic"]["rt"]] == t["rt"], "rt of the opened file"
        step("the provisional TIC of the .raw, shown during the copy, is the MS1 TIC of the reader, at the times of the opened file", early)
        def scan():
            s = pg.evaluate(J, f"api/scan?k=0&sid={ref['scan']['k']}")
            assert s["mz"] == ref["scan"]["mz"] or all(abs(a - c) < 1e-4 for a, c in zip(s["mz"], ref["scan"]["mz"])), "mz"
            y = s.get("y") or s.get("intensity"); assert len(y) == len(ref["scan"]["y"]), (len(y), len(ref["scan"]["y"]))
            assert all(abs(a - c) <= 0.06 + 1e-4 * abs(c) for a, c in zip(y, ref["scan"]["y"])), "intensity"
        step("a scan has the peaks of the reader of the core", scan)
        def mzml():
            sha = pg.evaluate(SHA, name); assert sha == ref_sha, (sha, ref_sha)
        step("«Download .mzML» is the mzML of the reader of the core, byte for byte", mzml)
        def no_miss():
            miss = [m for m in pg.evaluate("window.MZLAB_LR_MISS || []") if "api/spectrum" not in m]       # the Data view asks the unit-resolution spectrum route when it opens a high-resolution file
            assert not miss, miss
        step("MZLAB_LR_MISS is empty", no_miss)
        def own_module_for_others():
            other = []; pg2 = page(b, other)
            pg2.set_input_files("#pickdir", str(folder))
            pg2.wait_for_function("document.querySelectorAll('#flist input[data-k=use]').length >= 1", timeout=120000)
            pg2.click("#opbtn"); pg2.wait_for_selector(".pnl.chrom canvas", timeout=120000)
            fams = {u.split("wasm-lettori/")[1].split("/")[0] for u in other}
            assert "agilent" in fams and fams <= {"agilent", "manifest.json"}, other
        step("a file that is not a .raw (Agilent .D) downloads its own module and not `thermo`", own_module_for_others)
        def broken():
            import base64
            head = base64.b64encode(raw.read_bytes()[:4096]).decode()
            pg3 = page(b, [])
            r = pg3.evaluate("""async head => { const rb = await window.MZLAB_RUST_READY;
              const blob = new Blob([Uint8Array.from(atob(head), c => c.charCodeAt(0))]);
              try { await rb.nativeSamples([{ name: "broken.raw", blob }]); return { ok: true }; } catch (e) { return { ok: false, key: e.json && e.json.error_key, message: String(e.message) }; } }""", head)
            assert not r["ok"] and str(r["key"]).startswith("err.file."), r
        step("a truncated .raw is refused", broken)
        def baf():
            # the big DDA (595 MB, 56 061 scans) opens in the site and the map appears; skipped when the file is not around
            baf = percorso("dati/formati/thermo/raw/BAF_GEE_37.raw")
            cands = [os.environ.get("MZLAB_RAW_BAF"), str(baf) if baf else None]
            big = next((Path(c) for c in cands if c and Path(c).is_file()), None)
            if big is None:
                print("   SKIP e2e_thermo_modulo BAF: the big .raw is not around (MZLAB_RAW_BAF)"); return
            pg4 = page(b, [])
            room = pg4.evaluate("navigator.storage.estimate().then(e => e.quota - e.usage)")
            if room < 1.8 * big.stat().st_size:       # the page copies the file into OPFS and says «not enough space» (the quota of a headless browser can be small): not a fault of the reader
                print(f"   SKIP e2e_thermo_modulo BAF: the browser has {room >> 20} MB of storage for a file of {big.stat().st_size >> 20} MB"); return
            pg4.set_input_files("#pick", str(big))
            pg4.wait_for_function("document.querySelectorAll('#flist input[data-k=use]').length >= 1", timeout=600000)
            pg4.click("#opbtn"); pg4.wait_for_function("E.files.length >= 1 && E.pending.length === 0", timeout=900000)
            pg4.wait_for_function("(() => { const l = document.querySelector('#loading'); return !l || l.hidden; })()", timeout=600000)
            pg4.click("#np-map", timeout=600000); pg4.wait_for_selector(".pnl.map canvas", timeout=600000)
            pg4.wait_for_function("(() => { const m = E.panels.find(q => q.type === 'map'); return !!m && !!m.cv && m.cv.width > 0; })()", timeout=600000)
            miss = [m for m in pg4.evaluate("window.MZLAB_LR_MISS || []") if "api/spectrum" not in m]
            assert not miss, miss
        step("the big DDA .raw (BAF) opens and the map appears, MZLAB_LR_MISS stays empty", baf)
        b.close()
finally:
    srv.terminate()
    shutil.rmtree(tmp, ignore_errors=True)
for s in steps: print("  ", s)
errs = [e for e in errs if "GL Driver" not in e]
print("   errors:", errs[:5] if errs else "none")
sys.exit(1 if any(s[1] != "ok" for s in steps) else 0)
