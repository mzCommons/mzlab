"""The .mzidx of a timsTOF TDF run built with helper workers (idx-scansioni.js: the frames decoded ahead; idx-aiuti.js `rounds`) is the same, byte for byte, as the one built
alone, and so are its traces: a DDA-PASEF run, a dia-PASEF one and one with a damaged frame (the same losses, counted once). Synthetic runs (fixtures/bruker_pasef,
dia_fixture.py), no laboratory data. Build first: python tools/build_site.py. `--browser firefox` runs it in another engine."""
# covers: mzlab/web/idx, mzlab/web/rust-nativo, mzlab/web/lettore-esterno, crates/mzlab-lettori-wasm/src/reading
import http.server, shutil, socketserver, sys, tempfile, threading
from functools import partial
from pathlib import Path
from playwright.sync_api import sync_playwright
from dia_fixture import make_dia
from lib import ROOT, Steps

BROWSER = sys.argv[sys.argv.index("--browser") + 1] if "--browser" in sys.argv else "chromium"
errs = []
step = Steps(show=True, failed=errs)
RUNS = ("dda.d", "dia.d", "damaged.d")

PAGE = b"""<!doctype html><meta charset="utf-8"><title>idx</title><script type="module">
window.R = { runs: [] };
try {
  const root = await navigator.storage.getDirectory(), home = await root.getDirectoryHandle("mzlab", { create: true });
  const files = await home.getDirectoryHandle("files", { create: true });
  const module = await WebAssembly.compileStreaming(fetch("wasm/mzlab_wasm_bg.wasm"));
  for (const name of ["dda.d", "dia.d", "damaged.d"]) {
    const members = [], blobs = [];
    for (const part of ["analysis.tdf", "analysis.tdf_bin"]) {
      const store = `${name}_${part}`, w = await (await files.getFileHandle(store, { create: true })).createWritable(); await w.write(await (await fetch(`${name}/${part}`)).arrayBuffer()); await w.close();
      const blob = await (await files.getFileHandle(store)).getFile(); members.push({ name: `${name}/${part}`, store, size: blob.size }); blobs.push(blob);
    }
    const st = { mzlab: "nat", ds: name, c: 0, id: 1, centroid: false, members, size: members.reduce((a, m) => a + m.size, 0) };
    for (const budget of [64, 1]) for (const aiuti of [0, 1, 4]) {
      const wk = new Worker("idx-worker.js", { type: "module" }), part = `${name}-${budget}-${aiuti}.mzidx.part`;
      const res = await new Promise(ok => {
        wk.onmessage = e => { const m = e.data; if (m.op === "ready") wk.postMessage({ nat: { st, files: blobs }, part, budget, cap: 0, name: name + ".mzML", aiuti }); else if (m.op === "done" || m.op === "error") ok(m); };
        wk.onerror = e => ok({ op: "error", text: String(e.message) });
        wk.postMessage({ op: "module", module });
      });
      wk.terminate();
      const f = await (await (await home.getDirectoryHandle("idx")).getFileHandle(part)).getFile();
      const sha = Array.from(new Uint8Array(await crypto.subtle.digest("SHA-256", await f.arrayBuffer())), b => b.toString(16).padStart(2, "0")).join("");
      R.runs.push({ name, budget, aiuti, op: res.op, text: res.text || "", stats: res.stats, told: JSON.stringify(res.told), ahead: res.ahead, sha });
    }
  }
} catch (e) { R.err = String(e && e.stack || e); }
window.DONE = true;
</script>"""

class H(http.server.SimpleHTTPRequestHandler):
    extensions_map = {**http.server.SimpleHTTPRequestHandler.extensions_map, ".wasm": "application/wasm", ".js": "text/javascript"}
    def end_headers(self):
        self.send_header("Cross-Origin-Opener-Policy", "same-origin"); self.send_header("Cross-Origin-Embedder-Policy", "require-corp"); super().end_headers()
    def do_GET(self):
        n = self.path.split("?")[0].strip("/")
        body = PAGE if n == "t.html" else (tmp / n).read_bytes() if n.split("/")[0] in RUNS else None
        if body is None: super().do_GET(); return
        self.send_response(200); self.send_header("Content-Type", "text/html" if n == "t.html" else "application/octet-stream"); self.send_header("Content-Length", str(len(body))); self.end_headers(); self.wfile.write(body)
    def log_message(self, *a): pass

tmp = Path(tempfile.mkdtemp())
try:
    shutil.copytree(ROOT / "tests_e2e" / "fixtures" / "bruker_pasef" / "x.d", tmp / "dda.d")
    make_dia(tmp / "dia.d")
    shutil.copytree(tmp / "dda.d", tmp / "damaged.d")
    b = bytearray((tmp / "damaged.d" / "analysis.tdf_bin").read_bytes())
    # bytes over the block of one fragment frame in the middle: its spectra do not decode, beside others that do
    at = len(b) // 2; b[at:at + 300] = b"\xff" * 300
    (tmp / "damaged.d" / "analysis.tdf_bin").write_bytes(b)
    s = socketserver.ThreadingTCPServer(("127.0.0.1", 0), partial(H, directory=str(ROOT / "site" / "static"))); s.daemon_threads = True
    threading.Thread(target=s.serve_forever, daemon=True).start()
    with sync_playwright() as p:
        br = getattr(p, BROWSER).launch(); pg = br.new_page(); pg.on("pageerror", lambda e: errs.append("pageerror " + str(e)))
        pg.goto(f"http://127.0.0.1:{s.server_address[1]}/t.html"); pg.wait_for_function("window.DONE === true", timeout=300000)
        got = pg.evaluate("window.R"); br.close()
    s.shutdown()
    def same(name):
        assert not got.get("err"), got.get("err")
        rs = [r for r in got["runs"] if r["name"] == name]; assert len(rs) == 6 and all(r["op"] == "done" for r in rs), rs
        for budget in (64, 1):
            alone, *helped = [r for r in rs if r["budget"] == budget]
            for r in helped: assert (r["sha"], r["stats"], r["told"]) == (alone["sha"], alone["stats"], alone["told"]), (alone, r)
        assert all(r["ahead"] == 0 for r in rs if not r["aiuti"]), rs
    step("a DDA-PASEF run: the same index, statistics and traces with 1 and 4 helpers", lambda: same("dda.d"))
    step("a dia-PASEF run: the same", lambda: same("dia.d"))
    step("a run with a damaged frame: the same index and the same losses", lambda: same("damaged.d"))
    def used():
        for r in got["runs"]:
            n = r["stats"]["scans"]
            if r["aiuti"] and r["name"] == "damaged.d": assert 0 < r["ahead"] < n and r["stats"]["missing"] > 0, r
            elif r["aiuti"]: assert r["ahead"] == n, r
    step("the helpers decode every scan of a whole run, and leave the damaged ones to the builder", used)
finally:
    shutil.rmtree(tmp, ignore_errors=True)
print("FAILED:", errs) if errs else print("ALL OK")
sys.exit(1 if errs else 0)
