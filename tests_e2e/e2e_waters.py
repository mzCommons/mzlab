"""A Waters MassLynx .raw folder (tools/waters_sintetico.py, no laboratory data) loaded with «Load a folder»: waters-raw.js makes it a native sample, its members are copied into OPFS as they are and the
engine reads them through the module `waters` (lettore-esterno.js), with no mzML in OPFS: TIC of the MS function, a spectrum with the three peaks that were encoded, the MRM channels as traces, nothing misses
the engine (MZLAB_LR_MISS empty), only the module `waters` is downloaded, «Download .mzML» writes the mzML on request. Prints the OPFS bytes and the load time. Needs the site and the modules: python tools/build_site.py, tools/build_lettori_wasm.sh site/static (MZLAB_PIPE_SITE=<built site> reuses a site).
Run from the repo root: python3 tests_e2e/e2e_waters.py"""
import json, os, shutil, socket, struct, subprocess, sys, tempfile, threading
from pathlib import Path
from playwright.sync_api import sync_playwright
HERE = Path(__file__).resolve().parent; ROOT = HERE.parent
sys.path.insert(0, str(ROOT / "tools")); sys.path.insert(0, str(HERE)); import lib  # noqa: F401  (patches wait_for_function for the CSP)
import waters_sintetico
from cli_cmd import cli_command

steps = []
def step(name, fn):
    try: fn(); steps.append((name, "ok"))
    except Exception as e: steps.append((name, "FAIL " + str(e)[:900]))

tmp = Path(tempfile.mkdtemp(prefix="waters_"))
reuse = os.environ.get("MZLAB_PIPE_SITE")
site = Path(reuse) if reuse else tmp / "site"
if not reuse:
    subprocess.run([sys.executable, str(ROOT / "tools" / "build_site.py"), "--out", str(site)], check=True)
    from lib_sito import add_wasm; add_wasm(site)
    src = ROOT / "site" / "static" / "wasm-lettori"
    assert (src / "manifest.json").exists(), "build it: tools/build_lettori_wasm.sh site/static"
    shutil.copytree(src, site / "static" / "wasm-lettori", dirs_exist_ok=True)
N = 40
top = tmp / "serie"; waters_sintetico.write(top, "uno.raw", N)
uvd = tmp / "diodes"; waters_sintetico.write_uv(uvd)

PORT = lib.free_port()
srv = subprocess.Popen([sys.executable, str(Path(__file__).resolve().with_name("servi.py")), str(PORT), str(site)], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
for _ in range(100):
    try: socket.create_connection(("127.0.0.1", PORT), 1).close(); break
    except OSError: threading.Event().wait(0.1)
errs = []; asked = []
LOAD = """async () => {
  await window.MZLAB_RUST_READY; await new Promise(r => setTimeout(r, 300));
  const tic = await (await fetch("api/chrom?k=0&level=1")).json(), sp = await (await fetch("api/spectrum?k=0&rt0=1.4&rt1=1.6&level=1")).json();
  const rb = await window.MZLAB_RUST_READY, nat = await rb.isNative("uno.mzML"), srm = Array.from(new Uint8Array(await rb.nativeSrm("uno.mzML")));
  return { files: ST.files.map(x => x.name), tic, sp, nat, srm, miss: (window.MZLAB_LR_MISS || []).length, missl: window.MZLAB_LR_MISS };
}"""
WALK = """async () => { const out = {}; const walk = async (h, p) => { for await (const [n, c] of h.entries()) { if (c.kind === 'file') out[p + n] = (await c.getFile()).size; else await walk(c, p + n + '/'); } };
  await walk(await (await navigator.storage.getDirectory()).getDirectoryHandle('mzlab'), ''); return out; }"""
MZML = """async () => { const rb = await window.MZLAB_RUST_READY, f = await rb.nativeToMzml("uno.mzML", 1 << 20, undefined, undefined); return { size: f.size, head: await f.slice(0, 300).text() }; }"""
res = {}
try:
    with sync_playwright() as p:
        b = p.chromium.launch(executable_path=os.environ.get("MZLAB_CHROMIUM") or None)
        pg = b.new_context(viewport={"width": 1280, "height": 900}, reduced_motion="reduce").new_page()
        pg.on("pageerror", lambda e: errs.append(str(e))); pg.on("console", lambda m: print("  console:", m.text[:200]) if m.type in ("error", "warning") else None)
        pg.on("request", lambda r: asked.append(r.url) if "wasm-lettori/" in r.url else None)
        pg.add_init_script("try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}));localStorage.setItem('mzlab.bar.hint','1');localStorage.setItem('mzlab.panels.side_by_side.hint','1');}catch(_){}")
        pg.goto(f"http://127.0.0.1:{PORT}/"); pg.wait_for_selector("#drop", timeout=120000)
        pg.wait_for_function("window.MZLAB_RUST_READY !== undefined", timeout=60000)
        def opens():
            res["t0"] = pg.evaluate("performance.now()")
            pg.set_input_files("#pickdir", str(top))
            pg.wait_for_function("document.querySelectorAll('#flist input[data-k=use]').length >= 1", timeout=120000)
            pg.click("#opbtn"); pg.wait_for_selector(".pnl.chrom canvas", timeout=120000)
            pg.wait_for_function("E.files.length >= 1 && E.pending.length === 0", timeout=120000)
            res["ms"] = int(pg.evaluate("performance.now()") - res["t0"])
            res["r"] = pg.evaluate(LOAD)
            assert res["r"]["files"] == ["uno.mzML"] and res["r"]["nat"], {k: res["r"][k] for k in ("files", "nat")}
        step("the MassLynx folder is listed as uno.mzML and read as it is (native sample)", opens)
        def tic():
            t = res["r"]["tic"]; y = t.get("y"); assert y and len(y) == N, (list(t)[:6], y and len(y))
            assert max(y) > 4 * min(y), y[:5]
        step("its TIC is the MS function (one point per scan, with the peak)", tic)
        def spectrum():
            sp = res["r"]["sp"]; ks = [k for k in sp if isinstance(sp[k], list) and len(sp[k]) >= 3]
            assert ks, sp
            mz = next(sp[k] for k in ks if sp[k] and 100 < sp[k][0] < 1000)
            assert len(mz) == 3 and abs(mz[0] - 150.1) < 0.06 and abs(mz[1] - 300.3) < 0.06 and abs(mz[2] - 450.4) < 0.06, mz
        step("a spectrum has the three encoded peaks", spectrum)
        def traces():
            b = bytes(res["r"]["srm"]); n, q1, q3 = struct.unpack_from("<Idd", b, 0)      # native_srm: the count, then Q1 and Q3 of the first trace (f64)
            assert n == 2 and abs(q1 - 200.1) < 1e-9 and abs(q3 - 100.2) < 1e-9, (n, q1, q3)
        step("the MRM function reaches the page as traces", traces)
        def no_mzml():
            o = pg.evaluate(WALK); total = sum(o.values())
            print(f"   OPFS: {total} B in {len(o)} files, load {res['ms']} ms; source {sum(f.stat().st_size for f in (top / 'uno.raw').iterdir())} B")
            assert not [k for k in o if k.startswith("conv/")], o
            assert not [k for k, v in o.items() if k.startswith("files/") and not k.startswith("files/nat~") and v > 4096], f"an mzML was written into OPFS: {o}"
            assert [k for k in o if k.startswith("files/nat~")], f"the members are not in OPFS: {o}"
        step("no mzML in OPFS: only the members and the small placeholder", no_mzml)
        def download():
            m = pg.evaluate(MZML)
            assert m["head"].startswith("<?xml") and "<indexedmzML" in m["head"], m
            assert m["size"] > 1000, m
        step("«Download .mzML» writes an indexed mzML on request", download)
        def miss():
            assert res["r"]["miss"] == 0, res["r"]["missl"]
        step("MZLAB_LR_MISS is empty", miss)
        def one_module():
            fams = {u.split("wasm-lettori/")[1].split("/")[0] for u in asked}
            assert "waters" in fams and fams <= {"waters", "manifest.json"}, asked
        step("only the module of the family (waters) is downloaded", one_module)
        def uv():
            pg.set_input_files("#pickdir", str(uvd)); pg.wait_for_function("ST.files.some(f => f.name === 'uv.mzML')", timeout=120000)
            got = pg.evaluate("async () => { CONV.uvSpectra = true; return await (await CONV.make('uv.mzML')).text(); }").encode()
            r = subprocess.run([*cli_command(), "file", "convert", str(uvd / "uv.raw"), "--out", str(tmp / "cli"), "--workers", "1", "--set", "conv.dad=true"], capture_output=True, text=True, timeout=600)
            assert r.returncode == 0, r.stderr[-400:]
            assert got.count(b'"MS:1000804"') >= 10 and got == (tmp / "cli" / "uv.mzML").read_bytes(), (len(got), got.count(b'"MS:1000804"'))
        step("«Include DAD spectra» of a run with a diode array: the bytes of `--set conv.dad=true`", uv)
        def scan_number(name, **kw):
            """«Go to scan 2» where the lock mass scan 2 comes first in time: the scan of the sample is shown, the one `spectrum get --scan 2` gives."""
            run = waters_sintetico.write_lockmass(tmp / name, n=6, lead=0.3, **kw); own = b.new_page(); own.goto(pg.url); own.wait_for_selector("#drop", timeout=120000)
            own.set_input_files("#pickdir", str(run.parent)); own.wait_for_function("document.querySelectorAll('#flist input[data-k=use]').length >= 1", timeout=120000)
            own.click("#opbtn"); own.wait_for_function("E.pending.length === 0 && E.panels.some(p => p.type === 'spec' && p._a)", timeout=120000)
            own.click("#tb-search"); own.fill("#pal-in", "scan 2"); own.locator("#pal-l li[role=option]", has_text="Go to scan 2").first.click()
            r = subprocess.run([*cli_command(), "spectrum", "get", str(run), "--scan", "2", "--json"], capture_output=True, text=True, timeout=600)
            assert r.returncode == 0, r.stderr[-400:]
            mz = [p[0] for p in json.loads(r.stdout)["points"]]; assert len(mz) == 1 and abs(mz[0] - 301.0) < 0.05, mz
            at = "E.panels.find(p => p.type === 'chrom').cur"          # sample scan 2 at 0.9 min, lock mass scan 2 at 0.6 min, nearer to sample scan 1
            try: own.wait_for_function(f"Math.abs({at} - 0.9) < 1e-3", timeout=20000)
            except Exception: raise AssertionError(own.evaluate(at)) from None
            shown = "Array.from(E.panels.find(p => p.type === 'spec')._a?.data?.[0]?.d.mz || [])"
            try: own.wait_for_function(f"m => {{ const s = {shown}; return s.length === 1 && Math.abs(s[0] - m) < 1e-4; }}", arg=mz[0], timeout=20000)
            except Exception: raise AssertionError(own.evaluate(shown)) from None
            own.close()
        step("«Go to scan N» passes over the lock mass scan of that number, as the command line does", lambda: scan_number("lockrun"))
        step("the same in a product ion run, where the scans of the sample are MS2 and the lock mass scans MS1", lambda: scan_number("msmsrun", product_of=500.0))
        def opened(folder):
            own = b.new_page(); own.goto(pg.url); own.wait_for_selector("#drop", timeout=120000)
            own.set_input_files("#pickdir", str(folder)); own.wait_for_function("document.querySelectorAll('#flist input[data-k=use]').length >= 1", timeout=120000)
            own.click("#opbtn"); own.wait_for_function("E.pending.length === 0 && E.files.length >= 1 && document.querySelector('.pnl canvas')", timeout=120000)
            return own
        def long_masses():
            """Masses of seven figures: the transition ticked in a list is the one drawn, in the MRM panel and beside the TIC."""
            run = waters_sintetico.write(tmp / "longmass", "long.raw", mrm=((288.9833, 122.9267), (304.9782, 124.9421))); own = opened(run.parent)
            def pick(panel):
                own.click(f"{panel} .canb"); row = own.locator(f'{panel} .can-pop .can-row[data-group^="srm|"]').first; row.click()
            drawn = "async t => { const p = E.panels.find(x => x.type === t); const s = await CANALI.series(p, E.files.filter(f => f.kind === (t === 'mrm' ? 'mrm' : 'full'))); return s.map(x => x.x.length); }"
            own.wait_for_selector(".pnl:not(.chrom) .canb", timeout=120000); pick(".pnl:not(.chrom)")
            shown = "() => { const p = E.panels.find(x => x.type === 'mrm'); return { tr: p.tr, leg: p.leg.innerText }; }"
            try: own.wait_for_function("() => { const p = E.panels.find(x => x.type === 'mrm'); return Array.isArray(p.tr) ? p.tr.length === 1 : !!p.tr; }", timeout=20000)
            except Exception: raise AssertionError(own.evaluate(shown)) from None
            keys = own.evaluate("async () => (await (await fetch('api/mrm?k=' + E.files.find(f => f.kind === 'mrm').k)).json()).files[0].transitions.map(t => trKey(t))")
            tr = own.evaluate("[].concat(E.panels.find(x => x.type === 'mrm').tr)"); assert tr == keys[:1] == ["288.983>122.927"], (tr, keys)
            pick(".pnl.chrom")
            try: own.wait_for_function(f"async () => (await ({drawn})('chrom')).length === 2", timeout=20000)
            except Exception: raise AssertionError(own.evaluate(drawn, "chrom")) from None
            own.close()
        step("a transition with masses of seven figures ticked in a list is the one drawn", long_masses)
        def sir():
            """An SIR folder opens with its ion, as msconvert's file of it does, and the trace is the one `trace chrom` gives."""
            run = waters_sintetico.write_sir(tmp / "sirrun"); own = opened(run.parent)
            try: own.wait_for_function("E.files[0].kind === 'mrm' && E.files[0].sim === 1", timeout=60000)
            except Exception: raise AssertionError(own.evaluate("({ kind: E.files[0].kind, sim: E.files[0].sim })")) from None
            got = own.evaluate("async () => (await (await fetch('api/mrm?k=0')).json()).files[0].transitions.map(t => [t.q1, t.q3, t.y])")
            r = subprocess.run([*cli_command(), "trace", "chrom", str(run), "--id", "sim:SIM SIC Q1=163 polarity=negative function=1 offset=0", "--whole"], capture_output=True, text=True, timeout=600)
            assert r.returncode == 0, r.stderr[-400:]
            assert got == [[163, None, [y for _, y in json.loads(r.stdout)["points"]]]], got
            own.close()
        step("an SIR folder shows the trace of its ion, as the command line does", sir)
        def drift():
            """The mobility map of an ion-mobility folder, read in place through the module `waters`, is the one of the CLI. A page of its own: a high resolution run is set aside in a low resolution session."""
            run = waters_sintetico.write_drift(tmp / "drift"); own = b.new_page(); own.goto(pg.url); own.wait_for_selector("#drop", timeout=120000)
            own.set_input_files("#pickdir", str(run.parent)); own.wait_for_function("E.pending.length === 0 && E.files.some(f => String(f.file).startsWith('drift') && f.ims?.unit === 'ms')", timeout=120000)
            k = own.evaluate("E.files.find(f => String(f.file).startsWith('drift')).k")
            got = own.evaluate("async p => { const r = await fetch(p); return [r.status, await r.text()]; }", f"api/mobility?k={k}&level=1")
            r = subprocess.run([*cli_command(), "trace", "mobility", str(run), "--ms-level", "1", "--polarity", "+"], capture_output=True, text=True, timeout=600)
            assert r.returncode == 0 and got == [200, r.stdout.strip()], (got[0], got[1][:300], r.stderr[-300:])
            own.close()
        step("the mobility map of an ion-mobility folder is the one of the CLI", drift)
        b.close()
finally:
    srv.terminate()
for s in steps: print("  ", s)
errs = [e for e in errs if "GL Driver" not in e]
print("   errors:", errs[:5] if errs else "none")
sys.exit(1 if any(s[1] != "ok" for s in steps) or errs else 0)
