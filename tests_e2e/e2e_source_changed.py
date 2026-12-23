"""A data file that changes on the disk while the site reads it (CONV-SOURCE-CHANGED-WEB, NAT-SOURCE-CHANGED: mzlab/web/steady-source.js). The row of the loading gives the message of the CLI and the app
(err.file.gone, with the name of the file), nothing of it stays in the browser storage, the other file of the batch opens, and the changed file opens when it is chosen again, in the same page.
Ways to change it: rewritten in place, rewritten with its old date (a browser that looks only at the date does not notice), cut short, removed. The mzXML goes through the copy shared by every format
read without a conversion; a .mzXML.gz and an mzML have a copy of their own. Synthetic files with invented numbers.
Run from the repo root: python3 tests_e2e/e2e_source_changed.py (MZLAB_PIPE_SITE=<built site> reuses a site; --browser of tools/verifica.py chooses the browser)."""
# covers: mzlab/web/steady-source, mzlab/web/rust-nativo, mzlab/web/rust-carica, mzlab/web/lettura-sync
import base64, gzip, os, shutil, struct, subprocess, sys, tempfile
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

SCANS = 9000   # about 40 MB, five pieces of the copy


def mzxml(value, n=SCANS):
    peaks = base64.b64encode(b"".join(struct.pack(">dd", 100 + i, value) for i in range(200))).decode()
    scans = "".join(f'<scan num="{i}" msLevel="1" peaksCount="200" polarity="+" scanType="Full" centroided="1" retentionTime="PT{i}S"><peaks precision="64" byteOrder="network" contentType="m/z-int"'
                    f' compressionType="none">{peaks}</peaks></scan>\n' for i in range(1, n + 1))
    return f'<?xml version="1.0"?>\n<mzXML><msRun scanCount="{n}">\n{scans}</msRun></mzXML>\n'.encode()


def mzml(value, n=SCANS):
    def arr(v, name, acc):
        t = base64.b64encode(struct.pack("<200d", *v)).decode()
        return (f'<binaryDataArray encodedLength="{len(t)}"><cvParam accession="MS:1000523" name="64-bit float"/><cvParam accession="MS:1000576" name="no compression"/>'
                f'<cvParam accession="{acc}" name="{name}"/><binary>{t}</binary></binaryDataArray>')
    body = '<binaryDataArrayList count="2">' + arr([100 + i for i in range(200)], "m/z array", "MS:1000514") + arr([value] * 200, "intensity array", "MS:1000515") + "</binaryDataArrayList></spectrum>\n"
    scans = "".join(f'<spectrum index="{i}" id="scan={i + 1}" defaultArrayLength="200"><cvParam accession="MS:1000511" name="ms level" value="1"/><cvParam accession="MS:1000127" name="centroid spectrum"/>'
                    f'<cvParam accession="MS:1000130" name="positive scan"/><cvParam accession="MS:1000285" name="total ion current" value="{200 * value}"/><scanList count="1"><scan>'
                    f'<cvParam accession="MS:1000016" name="scan start time" value="{i + 1}" unitAccession="UO:0000010" unitName="second"/></scan></scanList>{body}' for i in range(n))
    return f'<?xml version="1.0"?>\n<mzML xmlns="http://psi.hupo.org/ms/mzml" version="1.1.0"><run id="r"><spectrumList count="{n}">\n{scans}</spectrumList></run></mzML>\n'.encode()


# the file as chosen, then as another program writes it; the .gz is stored, not packed, so that it is as long as its mzXML
FORMATS = {"mzXML": mzxml, "mzXML.gz": lambda v: gzip.compress(mzxml(v), 0, mtime=0), "mzML": mzml}
GOOD = mzxml(500.0, 40)


def rewrite(f, new):
    with open(f, "r+b") as o: o.write(new)


def rewrite_same_date(f, new):
    st = f.stat(); rewrite(f, new); os.utime(f, ns=(st.st_atime_ns, st.st_mtime_ns))


WAYS = {"rewritten": rewrite, "rewritten with its old date": rewrite_same_date, "cut short": lambda f, new: os.truncate(f, len(new) // 3), "removed": lambda f, new: os.remove(f)}
CASES = [("mzXML", w) for w in WAYS] + [(f, w) for f in ("mzXML.gz", "mzML") for w in ("rewritten with its old date", "removed")]

# the engine's worker with a slow disk: a piece of 8 MiB takes 0.4 s to read, so the file always changes in the middle of the copy, on a fast machine too
SLOW = """{ const real = Blob.prototype.arrayBuffer; Blob.prototype.arrayBuffer = async function () { const b = await real.call(this); if (this.size >= 1 << 20) await new Promise(r => setTimeout(r, this.size / (8 << 20) * 400)); return b; }; }
"""
# the first news of the copy of a.* with something already read calls the change: at 0 % a fast disk is rewritten before the first piece, and the copy is then a whole one of the new file
WATCH = """() => { window.SEEN = []; let told = false; addEventListener("mzlab-index", e => { const d = e.detail; if (d.name !== "a.mzML") return; window.SEEN.push([d.phase, d.frac]);
  if (!told && d.frac > 0 && (d.phase === "read" || d.phase === "load")) { told = true; window.changeNow(); } }); }"""
# the row of the file, or the notice under the list
SAID = "[...document.querySelectorAll('#fl-up, #unopen')].map(e => e.textContent).join(' ')"
STORED = """async () => { const out = []; try { const d = await ((await navigator.storage.getDirectory()).getDirectoryHandle("mzlab"));
  for (const k of ["conv", "files", "idx"]) { try { for await (const n of (await d.getDirectoryHandle(k)).keys()) if (/(^|~)a\\.mz/.test(n)) out.push(k + "/" + n); } catch (e) { if (e.name !== "NotFoundError") throw e; } } } catch (e) { if (e.name !== "NotFoundError") throw e; } return out; }"""
TIC = """async () => { const k = E.files.findIndex(f => f.file === "a.mzML"), x = await (await fetch(`api/chrom?k=${k}&level=1`)).json(); return [...new Set(x.y || x.i || x.tic)]; }"""


def main():
    port = lib.free_port(); srv = subprocess.Popen([sys.executable, str(HERE / "servi.py"), str(port), str(site)], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    failed = []
    try:
        with sync_playwright() as p:
            exe = os.environ.get("MZLAB_CHROMIUM"); b = p.chromium.launch(**({"executable_path": exe} if exe else {}))
            for fmt, way in CASES:
                try: one(b, port, fmt, way); print(f"ok   {fmt} {way}")
                except Exception as e: failed.append((fmt, way)); print(f"FAIL {fmt} {way}: {str(e)[:900]}")
            b.close()
    finally:
        srv.kill(); shutil.rmtree(tmp, ignore_errors=True)
    sys.exit(1 if failed else 0)


def one(b, port, fmt, way):
    old, new = (FORMATS[fmt](v) for v in (1000.0, 2000.0)); assert len(old) == len(new)
    d = tmp / f"{fmt}_{way}".replace(" ", "_"); d.mkdir(); a = d / ("a." + fmt); a.write_bytes(old); (d / "b.mzXML").write_bytes(GOOD)
    ctx = b.new_context(viewport={"width": 1280, "height": 900}, reduced_motion="reduce", service_workers="block"); slow = []
    def worker(route): slow.append(1); route.fulfill(body=SLOW + (site / "static" / "rust-worker.js").read_text(encoding="utf-8"), content_type="text/javascript", headers=dict(route.fetch().headers))
    ctx.route("**/static/rust-worker.js*", worker); pg = ctx.new_page(); errs = []
    pg.on("pageerror", lambda e: errs.append(str(e)))
    pg.add_init_script("try{localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}))}catch(_){}")
    pg.expose_function("changeNow", lambda: WAYS[way](a, new))
    pg.goto(f"http://127.0.0.1:{port}/"); pg.wait_for_selector("#drop"); pg.wait_for_function("window.MZLAB_RUST_READY !== undefined && !!window.LETTORI_MOD", timeout=60000)
    pg.evaluate(WATCH)
    pg.set_input_files("#pick", [str(a), str(d / "b.mzXML")])
    pg.wait_for_function(f"name => UPBUSY === 0 && ({SAID}.includes(name) || ST.files.length > 1)", arg=a.name, timeout=120000)
    assert slow, "the worker was not slowed"
    said = pg.evaluate(SAID); want = pg.evaluate("name => I18N.t('err.file.gone', { name })", a.name)
    assert want in said, (want, said, pg.evaluate("window.SEEN.slice(0, 6)"))
    names = pg.evaluate("ST.files.map(f => f.name)"); assert names == ["b.mzML"], names
    left = pg.evaluate(STORED); assert left == [], f"a part of the changed file stays in the storage: {left}"
    if not a.exists() or a.stat().st_size != len(new): a.write_bytes(new)
    pg.set_input_files("#pick", [str(a)])      # chosen again, the page not loaded again
    pg.wait_for_function("UPBUSY === 0 && ST.files.some(f => f.name === 'a.mzML')", timeout=120000)
    pg.click("#opbtn"); pg.wait_for_function("E.files.some(f => f.file === 'a.mzML') && E.pending.length === 0", timeout=60000)
    tic = pg.evaluate(TIC); assert tic == [200 * 2000.0], tic
    assert not errs, errs
    pg.context.close(); shutil.rmtree(d)


main()
