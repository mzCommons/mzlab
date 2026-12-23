"""A data file that changes on the disk while the readers module converts it (CONV-SOURCE-CHANGED-WEB, mzlab/web/lettori-worker.js). The row of the loading gives the message of the CLI and the app
(err.file.gone, with the name of the file), no partial mzML stays in the browser storage, the other file of the batch opens, and the changed file opens when it is chosen again, in the same page.
Ways to change it: rewritten in place, rewritten with its old date (a browser that looks only at the date does not notice), cut short, removed. Synthetic mzXML files with invented numbers.
Run from the repo root: python3 tests_e2e/e2e_source_changed.py (MZLAB_PIPE_SITE=<built site> reuses a site; --browser of tools/verifica.py chooses the browser)."""
# covers: mzlab/web/lettori-worker, mzlab/web/lettori-modulo
import base64, os, shutil, struct, subprocess, sys, tempfile
from pathlib import Path
from playwright.sync_api import sync_playwright
HERE = Path(__file__).resolve().parent; ROOT = HERE.parent
sys.path.insert(0, str(HERE)); import lib  # noqa: E402  (patches wait_for_function for the CSP)

tmp = Path(tempfile.mkdtemp(prefix="source_changed_"))
reuse = os.environ.get("MZLAB_PIPE_SITE")
site = Path(reuse) if reuse else tmp / "site"
if not reuse:
    subprocess.run([sys.executable, str(ROOT / "tools" / "build_site.py"), "--out", str(site)], check=True)
    from lib_sito import add_wasm; add_wasm(site)
    shutil.copytree(ROOT / "site" / "static" / "wasm-lettori", site / "static" / "wasm-lettori", dirs_exist_ok=True)

SCANS = 9000   # enough for a conversion of a few seconds: the file changes after the first scans are written


def mzxml(value, n=SCANS):
    peaks = base64.b64encode(b"".join(struct.pack(">dd", 100 + i, value) for i in range(200))).decode()
    scans = "".join(f'<scan num="{i}" msLevel="1" peaksCount="200" polarity="+" scanType="Full" centroided="1" retentionTime="PT{i}S"><peaks precision="64" byteOrder="network" contentType="m/z-int"'
                    f' compressionType="none">{peaks}</peaks></scan>\n' for i in range(1, n + 1))
    return f'<?xml version="1.0"?>\n<mzXML><msRun scanCount="{n}">\n{scans}</msRun></mzXML>\n'.encode()


OLD, NEW = mzxml(1000.0), mzxml(2000.0)
GOOD = mzxml(500.0, 40)


def rewrite(f):
    with open(f, "r+b") as o: o.write(NEW)


def rewrite_same_date(f):
    st = f.stat(); rewrite(f); os.utime(f, ns=(st.st_atime_ns, st.st_mtime_ns))


WAYS = {"rewritten": rewrite, "rewritten with its old date": rewrite_same_date, "cut short": lambda f: os.truncate(f, len(OLD) // 3), "removed": os.remove}

WATCH = """() => { window.SEEN = 0; const M = window.LETTORI_MOD, real = M.toMzml;
  M.toMzml = (fam, mem, c, dest, tell, ...rest) => real.call(M, fam, mem, c, dest, p => { if (mem[0].name === "a.mzXML" && p.scans) window.SEEN = p.scans; if (tell) tell(p); }, ...rest); }"""
STORED = """async () => { const out = []; try { const d = await (await (await navigator.storage.getDirectory()).getDirectoryHandle("mzlab")).getDirectoryHandle("conv");
  for await (const n of d.keys()) out.push(n); } catch (e) { if (e.name !== "NotFoundError") throw e; } return out; }"""
TIC = """async () => { const k = E.files.findIndex(f => f.file === "a.mzML"), x = await (await fetch(`api/chrom?k=${k}&level=1`)).json(); return [...new Set(x.y || x.i || x.tic)]; }"""


def main():
    port = lib.free_port(); srv = subprocess.Popen([sys.executable, str(HERE / "servi.py"), str(port), str(site)], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    failed = []
    try:
        with sync_playwright() as p:
            exe = os.environ.get("MZLAB_CHROMIUM"); b = p.chromium.launch(**({"executable_path": exe} if exe else {}))
            for way, change in WAYS.items():
                try: one(b, port, way, change); print(f"ok   {way}")
                except Exception as e: failed.append(way); print(f"FAIL {way}: {str(e)[:900]}")
            b.close()
    finally:
        srv.kill(); shutil.rmtree(tmp, ignore_errors=True)
    sys.exit(1 if failed else 0)


def one(b, port, way, change):
    d = tmp / way.replace(" ", "_"); d.mkdir(); a = d / "a.mzXML"; a.write_bytes(OLD); (d / "b.mzXML").write_bytes(GOOD)
    pg = b.new_context(viewport={"width": 1280, "height": 900}, reduced_motion="reduce").new_page(); errs = []
    pg.on("pageerror", lambda e: errs.append(str(e)))
    pg.add_init_script("try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}))}catch(_){}")
    pg.goto(f"http://127.0.0.1:{port}/"); pg.wait_for_selector("#drop"); pg.wait_for_function("window.MZLAB_RUST_READY !== undefined && !!window.LETTORI_MOD", timeout=60000)
    pg.evaluate(WATCH)
    pg.set_input_files("#pick", [str(a), str(d / "b.mzXML")])
    pg.wait_for_function("window.SEEN > 0", timeout=60000)
    seen = pg.evaluate("window.SEEN"); assert seen < SCANS, f"the conversion ended before the change ({seen} scans)"
    change(a)
    pg.wait_for_function("UPBUSY === 0 && document.querySelector('#unopen').textContent.includes('a.mzXML')", timeout=120000)
    said = pg.inner_text("#unopen"); want = pg.evaluate("I18N.t('err.file.gone', { name: 'a.mzXML' })")
    assert want in said, (want, said)
    names = pg.evaluate("ST.files.map(f => f.name)"); assert names == ["b.mzML"], names
    left = pg.evaluate(STORED); assert left == [], f"a partial mzML stays in the storage: {left}"
    if not a.exists() or a.stat().st_size != len(NEW): a.write_bytes(NEW)
    pg.set_input_files("#pick", [str(a)])      # chosen again, the page not loaded again
    pg.wait_for_function("UPBUSY === 0 && ST.files.some(f => f.name === 'a.mzML')", timeout=120000)
    pg.click("#opbtn"); pg.wait_for_function("E.files.some(f => f.file === 'a.mzML') && E.pending.length === 0", timeout=60000)
    tic = pg.evaluate(TIC); assert tic == [200 * 2000.0], tic
    assert not errs, errs
    pg.context.close()


main()
