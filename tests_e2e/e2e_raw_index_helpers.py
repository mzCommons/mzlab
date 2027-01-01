"""The .mzidx of a Thermo .raw or a Waters folder built with helper workers (idx-scansioni.js: the scans decoded ahead; idx-aiuti.js `rounds`: the peaks put in order) is the
same, byte for byte, as the one built alone: a whole .raw, one with damaged packets (the same losses, counted once), a Waters folder, and one with lock mass read with and without
the correction. Synthetic inputs (crates/mzlab-lettori/examples/thermo_synthetic, tools/waters_sintetico.py), no laboratory data. Build first: python tools/build_site.py.
`--browser firefox` runs it in another engine."""
# covers: mzlab/web/idx, mzlab/web/rust-nativo, crates/mzlab-core/src/mzidx
import http.server, json, shutil, socketserver, subprocess, sys, tempfile, threading
from functools import partial
from pathlib import Path
from playwright.sync_api import sync_playwright
from cli_cmd import raw_command
from lib import ROOT, Steps
sys.path.insert(0, str(ROOT / "tools"))
import waters_sintetico

BROWSER = sys.argv[sys.argv.index("--browser") + 1] if "--browser" in sys.argv else "chromium"
errs = []
step = Steps(show=True, failed=errs)

PAGE = b"""<!doctype html><meta charset="utf-8"><title>idx</title><script type="module">
window.R = { runs: [] };
try {
  const root = await navigator.storage.getDirectory(), home = await root.getDirectoryHandle("mzlab", { create: true });
  const files = await home.getDirectoryHandle("files", { create: true });
  const module = await WebAssembly.compileStreaming(fetch("wasm/mzlab_wasm_bg.wasm"));
  for (const { name, paths, measured } of await (await fetch("sets.json")).json()) {
    const members = [], blobs = [];
    for (const path of paths) {
      const store = name + "-" + path.replaceAll("/", "-"), w = await (await files.getFileHandle(store, { create: true })).createWritable();
      await w.write(await (await fetch(path)).arrayBuffer()); await w.close();
      const blob = await (await files.getFileHandle(store)).getFile();
      blobs.push(blob); members.push({ name: path, store, size: blob.size });
    }
    const st = { mzlab: "nat", ds: name, c: 0, id: 1, centroid: false, members, size: blobs.reduce((a, b) => a + b.size, 0), measured };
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
      R.runs.push({ name, budget, aiuti, op: res.op, text: res.text || "", stats: res.stats, told: JSON.stringify(res.told), ahead: res.ahead, rounds: res.rounds, sha });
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
        body = PAGE if n == "t.html" else (tmp / n).read_bytes() if n == "sets.json" or n in served else None
        if body is None: super().do_GET(); return
        self.send_response(200); self.send_header("Content-Type", "text/html" if n == "t.html" else "application/octet-stream"); self.send_header("Content-Length", str(len(body))); self.end_headers(); self.wfile.write(body)
    def log_message(self, *a): pass

tmp = Path(tempfile.mkdtemp())
try:
    subprocess.run([*raw_command(), str(tmp / "whole.raw"), "--scans", "600", "--peaks", "800", "--ms2", "4", "--dda"],
                   cwd=ROOT, check=True)
    b = bytearray((tmp / "whole.raw").read_bytes())
    # bytes over some packets in the middle of the data: scans that do not decode, beside others that do
    for k in range(6): at = len(b) * (30 + 5 * k) // 100; b[at:at + 4000] = b"\xff" * 4000
    (tmp / "damaged.raw").write_bytes(b)
    sets = [{"name": n, "paths": [n]} for n in ("whole.raw", "damaged.raw")]
    for name, folder, measured in (("waters", waters_sintetico.write(tmp, "w.raw", 200), False), ("lock", waters_sintetico.write_lockmass(tmp, "l.raw", 60), False),
                                   ("measured", tmp / "l.raw", True)):
        sets.append({"name": name, "paths": sorted(f"{folder.name}/{f.name}" for f in folder.iterdir()), "measured": measured})
    served = {p for d in sets for p in d["paths"]}
    (tmp / "sets.json").write_text(json.dumps(sets))
    s = socketserver.ThreadingTCPServer(("127.0.0.1", 0), partial(H, directory=str(ROOT / "site" / "static"))); s.daemon_threads = True
    threading.Thread(target=s.serve_forever, daemon=True).start()
    with sync_playwright() as p:
        br = getattr(p, BROWSER).launch(); pg = br.new_page(); pg.on("pageerror", lambda e: errs.append("pageerror " + str(e)))
        pg.goto(f"http://127.0.0.1:{s.server_address[1]}/t.html"); pg.wait_for_function("window.DONE === true", timeout=300000)
        got = pg.evaluate("window.R"); br.close()
    s.shutdown()
    def of(name): return [r for r in got["runs"] if r["name"] == name]
    def same(name):
        assert not got.get("err"), got.get("err")
        rs = of(name); assert len(rs) == 6 and all(r["op"] == "done" for r in rs), rs
        for budget in (64, 1):
            alone, *helped = [r for r in rs if r["budget"] == budget]
            for r in helped: assert (r["sha"], r["stats"], r["told"]) == (alone["sha"], alone["stats"], alone["told"]), (alone, r)
        assert all(r["ahead"] == 0 for r in rs if not r["aiuti"]), rs
    step("a whole .raw: the same index, statistics and traces with 1 and 4 helpers", lambda: same("whole.raw"))
    step("a .raw with damaged packets: the same index and the same losses", lambda: same("damaged.raw"))
    step("a Waters folder: the same index with 1 and 4 helpers", lambda: same("waters"))
    def lock():
        same("lock"); same("measured")
        assert of("lock")[0]["sha"] != of("measured")[0]["sha"], "the correction changed nothing"
    step("a Waters folder with lock mass, corrected and as measured: the same index as alone, and the two differ", lock)
    def used():
        for r in of("whole.raw") + of("damaged.raw"): assert (r["rounds"] > 1) == (r["budget"] == 1 and r["aiuti"] > 0), r      # a budget of 1 MB needs the scratch file
        for r in of("waters") + of("lock") + of("measured"): assert not r["aiuti"] or r["ahead"] > 0, r
        for r in of("whole.raw"): assert not r["aiuti"] or r["ahead"] == r["stats"]["scans"], r
        for r in of("damaged.raw"): assert not r["aiuti"] or 0 < r["ahead"] < r["stats"]["scans"], r
    step("the helpers order the rounds, decode every scan of the whole file and those of the folders, and leave the damaged ones to the builder", used)
finally:
    shutil.rmtree(tmp, ignore_errors=True)
print("FAILED:", errs) if errs else print("ALL OK")
sys.exit(1 if errs else 0)
