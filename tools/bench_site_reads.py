"""Reads, bytes and time of the worker routes of the built site, on synthetic files.

    python3 tools/bench_site_reads.py [--site DIR] [--wd DIR] [--only WORD,...] [--runs N] [--browser chromium|firefox|webkit] [--json]

Every read of a file in a browser worker (FileReaderSync over a Blob, a synchronous OPFS handle) is a round trip to the browser process: a route that asks for
many small pieces, or goes over the same file several times, waits for the reads and not for the engine. The bench puts a counter in front of the script of each
worker (nothing of the product changes), opens an HR DDA file, an MRM file and an MSn infusion, asks each route RUNS times with other numbers, and prints per
request: median ms, ms inside the reads, reads, MB. `sha` is the SHA-256 of all the answers: two sites that answer the same bytes have the same column.
The steps of mzFinder (detect, preview, align, hypotheses) run on their pool with copies of the index. Guide: docs/agenti/site-reads.md."""
import argparse, functools, http.server, json, statistics, subprocess, sys, tempfile, threading
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parent.parent
sys.path[:0] = [str(ROOT), str(ROOT / "tools"), str(ROOT / "TP_Mine/tests")]

PROBE = """if (!self.benchReads) (() => { self.benchReads = 1; const P = { n: 0, b: 0, ms: 0 }, id = Math.random(), c = new BroadcastChannel("bench-reads"), send = self.postMessage; let told = 0;
const count = (o, name, size) => { const f = o.prototype[name]; o.prototype[name] = function (...a) { const t = performance.now(); try { return f.apply(this, a); } finally { P.n++; P.b += size(a); P.ms += performance.now() - t; } }; };
if (self.FileReaderSync) count(FileReaderSync, "readAsArrayBuffer", a => a[0].size);
if (self.FileSystemSyncAccessHandle) count(FileSystemSyncAccessHandle, "read", a => a[0].byteLength);
self.postMessage = function (...a) { if (P.n !== told) { told = P.n; c.postMessage({ id, ...P }); } return send.apply(self, a); }; })();
"""
PAGE = """(() => { const at = new Map(); new BroadcastChannel("bench-reads").onmessage = e => at.set(e.data.id, e.data);
const sum = () => { const s = { n: 0, b: 0, ms: 0 }; for (const x of at.values()) for (const k in s) s[k] += x[k]; return s; };
const hex = async list => { const p = []; for (const b of list) p.push(new Uint8Array(await crypto.subtle.digest("SHA-256", b))); const all = new Uint8Array(p.length * 32); p.forEach((x, i) => all.set(x, i * 32));
  return [...new Uint8Array(await crypto.subtle.digest("SHA-256", all))].map(x => x.toString(16).padStart(2, "0")).join("").slice(0, 12); };
const rest = ms => new Promise(r => setTimeout(r, ms));
window.BENCH = { sum, run: async (jobs) => { const rows = [], out = []; let bad = "";
  for (const job of jobs) { await rest(30); const a = sum(), t = performance.now(), b = await job(), ms = performance.now() - t; await rest(30); const z = sum();
    rows.push([ms, z.ms - a.ms, z.n - a.n, z.b - a.b]); if (b.status && b.status >= 400) bad = new TextDecoder().decode(b.bytes).slice(0, 160); out.push(b.bytes); }
  return { rows, sha: await hex(out), bad, size: out[0].byteLength }; } }; })()"""
FETCH = "urls => BENCH.run(urls.map(u => async () => { const r = await fetch(u); return { status: r.status, bytes: await r.arrayBuffer() }; }))"
POOL = """async names => { const st = new URL("static/", document.baseURI), man = (await (await fetch(new URL("wasm-feat/manifest.json", st))).json()).hr; if (!man) return null;
  const root = await navigator.storage.getDirectory(), from = await (await root.getDirectoryHandle("mzlab")).getDirectoryHandle("idx"), to = await root.getDirectoryHandle("bench", { create: true });
  for (const n of names) { const w = await (await to.getFileHandle(n, { create: true })).createWritable(); await w.write(await (await from.getFileHandle(n)).getFile()); await w.close(); }
  const at = { jsUrl: new URL("wasm-feat/" + man.js, st).href, wasmUrl: new URL("wasm-feat/" + man.wasm, st).href }, { createFeatPool } = await import(new URL("mzfinder/feat-worker.js", st).href);
  window.FP = createFeatPool({ workerUrl: new URL("mzfinder/feat-worker.js", st).href, size: 1, wasm: { feat: at, proofs: at } }); window.FN = names.map(n => ({ name: n, path: "bench/" + n })); return true; }"""
RECIPE = '\'{"polarity":1,"mode":"ion"}\''
STEPS = {"mzFinder detect": f"async () => {{ window.FD = await FP.detectAll(FN, {RECIPE}); return {{ bytes: FD[0] }}; }}",
         "mzFinder preview": f"async () => {{ const {{ ms, crate, ...x }} = await FP.preview(FN[0], {RECIPE}); return {{ bytes: new TextEncoder().encode(JSON.stringify(x)) }}; }}",
         "mzFinder align": f"async () => ({{ bytes: await FP.align(FD, FN.map(f => f.path), {RECIPE}) }})"}


def files(wd: Path, scans: int) -> dict:
    """The three inputs, made once: invented numbers."""
    import dati_sintetici as ds
    import msn_synth as ms
    out = {"hr": wd / f"hr{scans}" / "G_000.mzML", "mrm": wd / "mrm.mzML", "msn": wd / "infusion.mzML"}
    if not out["hr"].exists():
        subprocess.run([sys.executable, str(ROOT / "tools/synthetic_data_large.py"), str(out["hr"].parent), "--files", "1", "--scans", str(scans), "--frags", "60"], check=True, stdout=subprocess.DEVNULL)
    if not out["mrm"].exists():
        ds.mrm(out["mrm"], 5.0, np.random.default_rng(3), 1)
    if not out["msn"].exists():
        r = np.random.default_rng(1)
        ms.write_msn(out["msn"], {k: v + [(float(m), float(y)) for m, y in zip(np.sort(r.uniform(60, 199, 100)), r.uniform(.001, .02, 100))] for k, v in ms.caffeine_nodes().items()}, n_scans=200)
    return out


def mrm_routes() -> dict:
    return {"mrm": lambda i: "api/mrm?k=0", "mrm chrom": lambda i: "api/chrom?k=0"}


def routes(a: int, b: int, s: int, sid: dict, end: float) -> dict:
    """Name -> the address of request i. `a` and `b` are the Full Scan and the MS2 of the DDA file, `s` the infusion, `end` the last minute."""
    mz = lambda i: 180.05 + 61.37 * i
    rt = lambda i: end * (0.2 + 0.11 * i)
    at = lambda lv, i, n: ",".join(map(str, sid[lv][(len(sid[lv]) // 7) * i:][:n]))
    return {
        "chrom tic": lambda i: f"api/chrom?k={a}&level=1&px={900 + i}", "chrom bpc": lambda i: f"api/chrom?k={a}&level=1&kind=bpc&px={900 + i}",
        "chrom band": lambda i: f"api/chrom?k={a}&level=1&mz0={mz(i)}&mz1={mz(i) + 40}",
        "xic": lambda i: f"api/xic?k={a}&mz={mz(i)}&tol=0.005&level=1", "xicbin": lambda i: f"api/xicbin?k={a}&mz={mz(i) + 1}&tol=0.005&level=1", "xicbin wide": lambda i: f"api/xicbin?k={a}&mz={mz(i) + 2}&tol=0.5&level=1",
        "xicbin MS2": lambda i: f"api/xicbin?k={b}&mz={mz(i)}&tol=0.01&level=2",
        "spectrum one": lambda i: f"api/spectrum?k={a}&rt0={rt(i):.3f}&rt1={rt(i):.3f}&level=1&precursor=&bin=0.1", "spectrum window": lambda i: f"api/spectrum?k={a}&rt0={rt(i):.3f}&rt1={rt(i) + .3:.3f}&level=1&precursor=&bin=0.1",
        "spectrum background": lambda i: f"api/spectrum?k={a}&bgk={a}&rt0={rt(i):.3f}&rt1={rt(i) + .1:.3f}&bgrt0={rt(i) + .4:.3f}&bgrt1={rt(i) + .6:.3f}&level=1&precursor=&bin=0.1",
        "scan": lambda i: f"api/scan?k={a}&sid={sid[1][40 * i + 3]}", "scanavg": lambda i: f"api/scanavg?k={a}&sids={at(1, i, 40)}", "scanavg MS2": lambda i: f"api/scanavg?k={b}&sids={at(2, i, 40)}",
        "scanbin": lambda i: f"api/scanbin?k={a}&i0={60 * i}&i1={60 * i + 59}&level=1", "scanbin MS2": lambda i: f"api/scanbin?k={b}&i0={60 * i}&i1={60 * i + 59}&level=2",
        "scaninfo": lambda i: f"api/scaninfo?k={a}&sid={sid[1][30 * i + 1]}", "scanlist": lambda i: f"api/scanlist?k={b}&level={1 + i % 2}", "nearest_scan": lambda i: f"api/nearest_scan?k={a}&rt={rt(i):.3f}&level=1",
        "filters": lambda i: f"api/filters?k={a}", "channels": lambda i: f"api/channels?k={a}", "scan_axis": lambda i: f"api/scan_axis?k={a}", "scan_stats": lambda i: f"api/scan_stats?k={a}", "fileinfo": lambda i: f"api/fileinfo?k={a}",
        "dda": lambda i: f"api/dda?k={b}", "dda_window": lambda i: f"api/dda_window?k={b}&r0={rt(i):.3f}&r1={rt(i) + 1:.3f}", "dda_window whole": lambda i: f"api/dda_window?k={b}&r0=-1&r1=1e9&parents=0", "msntree": lambda i: f"api/msntree?k={b}",
        "ms2tr": lambda i: f"api/ms2tr?k={b}&level=2", "masscal": lambda i: f"api/masscal?k={a}&min_intensity={1000 + i}", "mdf": lambda i: f"api/mdf?k={a}&md=0.0{i}-0.2&mz0=150&mz1=600&ms_level=1", "rawxic": lambda i: f"api/rawxic?k={a}&mz={mz(i)}&rt={rt(i):.3f},{rt(i) + .4:.3f}&da=0.01",
        "rawchecks": lambda i: f"api/rawchecks?k={a}&precursor={mz(i)}&rt={rt(i):.3f},{rt(i) + .2:.3f}", "rawms2 where": lambda i: f"api/rawms2?k={b}&op=where&mz={mz(i)}", "subxic": lambda i: f"api/subxic?k={a}&f=C1{i}H12N2O3&ppm=5&min=0&z=1",
        "tic_background": lambda i: f"api/tic_background?k={a}&level=1&kind={'bpc' if i % 2 else 'tic'}",
        "map": lambda i: f"api/map?k={a}&level=1&rt0={rt(i) - 1:.3f}&rt1={rt(i) + 1:.3f}&mz0=150&mz1={600 + i}&nrt=300&nmz=300", "maptiles": lambda i: f"api/maptiles?k={a}&level=1&rt0=0&rt1={end:.2f}&mz0=100&mz1={900 + i}&nrt=200&nmz=300",
        "mappunti3d": lambda i: f"api/mappunti3d?k={a}&level=1&rt0={rt(i):.3f}&rt1={rt(i) + 1:.3f}&mz0=150&mz1=500&max=3000", "mapsnap": lambda i: f"api/mapsnap?k={a}&level=1&rt={rt(i):.3f}&mz={mz(i)}&dmz=1&drt=0.2",
        "msn_grafo": lambda i: f"api/msn_grafo?k={s}&formula=C8H11N4O2&tol={5 + i}&ce=0", "msn_grafo export": lambda i: f"api/msn_grafo/export?format=mgf&clean=1&node=&k={s}&formula=C8H11N4O2&tol={5 + i}&ce=0",
    }


class Quiet(http.server.SimpleHTTPRequestHandler):
    def log_message(self, *a): pass


def row(name: str, r: dict) -> dict:
    med = [statistics.median(c) for c in zip(*r["rows"])]
    return {"route": name, "ms": round(med[0], 1), "read_ms": round(med[1], 1), "reads": round(med[2]), "mb": round(med[3] / 1e6, 2), "sha": r["sha"], **({"refused": r["bad"]} if r["bad"] else {})}


def bench(site: Path, wd: Path, runs: int, only: list[str], browser: str, scans: int) -> list[dict]:
    from playwright.sync_api import sync_playwright
    data = files(wd, scans)
    srv = http.server.ThreadingHTTPServer(("127.0.0.1", 0), functools.partial(Quiet, directory=str(site)))
    threading.Thread(target=srv.serve_forever, daemon=True).start()
    rows, want = [], lambda n: not only or any(o in n for o in only)
    with sync_playwright() as p:
        kind = getattr(p, browser)
        b = None if browser == "webkit" else kind.launch()
        new = b.new_context if b else lambda **k: kind.launch_persistent_context(tempfile.mkdtemp(dir=wd), **k)      # WebKit has OPFS only with a profile on disk

        def probed(route):
            got = route.fetch()
            route.fulfill(response=got, body=PROBE + got.text())

        def session(paths, n):
            """A page of its own with these files open: the page and [k, file, kind] of its `n` entries."""
            ctx = new(viewport={"width": 1440, "height": 900}, service_workers="block")
            ctx.route("**/*-worker*.js*", probed)
            ctx.add_init_script("try{sessionStorage.setItem('mzlab.coiReload','1');localStorage.setItem('mzlab.tour.lr',JSON.stringify({state:'skipped'}))}catch(_){}\n" + PAGE)
            pg = ctx.new_page(); pg.goto(f"http://127.0.0.1:{srv.server_port}/"); pg.set_input_files("#pick", [str(x) for x in paths])
            pg.wait_for_function(f"() => typeof E !== 'undefined' && E.files && E.files.length >= {n}", timeout=120000)
            pg.wait_for_function("async () => await MZLAB_RUST.ready(E.files.map(f => f.k))", timeout=60000); pg.wait_for_timeout(2500)      # the panels of the new files ask on their own
            s = pg.evaluate("BENCH.sum()")
            rows.append({"route": "open " + " + ".join(Path(x).stem for x in paths), "ms": None, "read_ms": round(s["ms"], 1), "reads": s["n"], "mb": round(s["b"] / 1e6, 2), "sha": ""})
            return pg, {(Path(f.split("#")[0]).stem, kind): k for k, f, kind in pg.evaluate("E.files.map(f => [f.k, f.file, f.kind])")}

        def ask(pg, names):
            for name, url in names.items():
                if want(name):
                    rows.append(row(name, pg.evaluate(FETCH, [url(j) for j in range(runs)])))

        pg, k = session([data["mrm"]], 1)
        ask(pg, mrm_routes()); pg.context.close()
        pg, k = session([data["hr"], data["msn"]], 3)
        a, c, i = k["G_000", "full"], k["G_000", "ms2"], k["infusion", "infusion"]
        sid = {lv: pg.evaluate("async ([k, lv]) => (await (await fetch(`api/scanlist?k=${k}&level=${lv}`)).json()).sid", [kk, lv]) for kk, lv in ((a, 1), (c, 2))}
        end = pg.evaluate("async k => (await (await fetch(`api/chrom?k=${k}&level=1`)).json()).rt.at(-1)", a)
        ask(pg, routes(a, c, i, sid, end))
        if any(want(n) for n in STEPS) and pg.evaluate(POOL, ["G_000.mzML.mzidx"]):
            for name, js in STEPS.items():
                rows.append(row(name, pg.evaluate(f"n => BENCH.run(Array.from({{ length: n }}, () => {js}))", runs)))
        pg.context.close()
    srv.shutdown()
    return rows


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--site", type=Path, default=ROOT / "site"); ap.add_argument("--wd", type=Path, default=Path("/tmp/bench_site_reads"))
    ap.add_argument("--only", default="", help="routes whose name has one of these words"); ap.add_argument("--runs", type=int, default=5)
    ap.add_argument("--scans", type=int, default=1200); ap.add_argument("--browser", default="chromium", choices=("chromium", "firefox", "webkit")); ap.add_argument("--json", action="store_true")
    o = ap.parse_args(); o.wd.mkdir(parents=True, exist_ok=True)
    rows = bench(o.site, o.wd, o.runs, [w for w in o.only.split(",") if w], o.browser, o.scans)
    if o.json:
        print(json.dumps(rows, indent=1)); return
    print(f"{'route':<22}{'ms':>9}{'in reads':>10}{'reads':>8}{'MB':>9}  sha")
    for r in rows:
        print(f"{r['route']:<22}{r['ms'] if r['ms'] is not None else '-':>9}{r['read_ms']:>10}{r['reads']:>8}{r['mb']:>9}  {r['sha']} {r.get('refused', '')}")


if __name__ == "__main__":
    main()
