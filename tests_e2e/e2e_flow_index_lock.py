"""Two synthetic HR indexes in the real feature pool. Use stub kernels and, on builds without OPFS, in-memory handles."""
# covers: TP_Mine/files/feat-worker.js, TP_Mine/files/feat-write.js, TP_Mine/files/feat-known.js, TP_Mine/files/feat-align.js
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from threading import Thread

from lib import BROWSER, sync_playwright

WORKER = Path(__file__).resolve().parents[1] / "TP_Mine/files/feat-worker.js"
KERNEL = """
export default async () => ({memory: new WebAssembly.Memory({initial: 1})});
export function tp_link_interp(table, parent, registry, polarity, params, read, sizes, infusion, qc, write) {
  write(0, Uint8Array.from(sizes, (_, k) => read(k, 0, 1)[0]));
}
export function tp_link_evidence(...args) {
  const [read, sizes, tell] = args.slice(-3);
  sizes.forEach((_, k) => read(k, 0, 1));
  tell(89, 100);
  return {table: () => new Uint8Array(1), registry: () => "", parent: () => "", polarity: () => "", infusion: () => [], qc: () => [], pairing: () => "paired", free() {}};
}
export function flow_estimate(read) { return String(read(0, 0, 1)[0]); }
export function detect_file_to(read, size, name, recipe, write) { write(0, read(0, 0, 1)); }
"""
# Delay after the worker opens the index. Keep its normal retry and error handling.
DELAY = """
if (typeof WorkerGlobalScope !== "undefined") {
if (!navigator.storage?.getDirectory) {
  // Some WebKit ports omit OPFS. Still exercise real module workers and dispatch order.
  self.FileSystemFileHandle = class {
    constructor(name) { this.name = name; }
    async createSyncAccessHandle() {
      return {getSize: () => 1, close() {}, read: b => { b[0] = this.name === "first.mzidx" ? 1 : 2; return 1; }};
    }
  };
  if (!navigator.storage) Object.defineProperty(navigator, "storage", {value: {}});
  navigator.storage.getDirectory = async () => ({getFileHandle: name => new FileSystemFileHandle(name)});
}
const open = FileSystemFileHandle.prototype.createSyncAccessHandle;
FileSystemFileHandle.prototype.createSyncAccessHandle = async function(...args) {
  // Emulate a browser that silently ignores mode, even on Chromium.
  const h = await open.call(this);
  if (link && this.name === "second.mzidx") {
    self.postMessage({series:true, readOnly:args[0]?.mode === "read-only"});
    await new Promise(resolve => setTimeout(resolve, 9000));
  }
  if (this.name === "second.mzidx" && estimating) {
    self.postMessage({held:true});
    await new Promise(resolve => setTimeout(resolve, 9000));
  }
  return h;
};
let estimating = false, link = false;
self.addEventListener("message", e => { link = e.data.op === "tp_link_interp" && e.data.parent === "hold"; estimating = e.data.op === "flow_estimate"; });
}
"""
CHECK = """async () => {
  const {createFeatPool} = await import("/pool.js");
  const files = ["first", "second"].map(name => ({name, path: name+".mzidx", id: name}));
  const dir = await navigator.storage?.getDirectory?.();
  if (dir) for (const [i, file] of files.entries()) {
    const handle = await dir.getFileHandle(file.path, {create:true});
    const out = await handle.createWritable();
    await out.write(new Uint8Array([i+1]));
    await out.close();
  }
  let held, series;
  const opened = new Promise(resolve => { series = resolve; });
  const started = new Promise(resolve => { held = resolve; });
  class Reader extends Worker {
    constructor(...args) {
      super(...args);
      this.addEventListener("message", e => { if (e.data.held) held(); if (e.data.series) series(e.data.readOnly); });
    }
  }
  const feat = {jsUrl: location.origin+"/kernel.js", wasmUrl: "/kernel.bin"};
  const pool = createFeatPool({workerUrl: "/pool.js", WorkerClass: Reader, wasm:{feat,proofs:{...feat,wasmUrl:"/proofs.bin"},interp:{...feat,wasmUrl:"/interp.bin"}}, size:2});
  try {
    let finished = false;
    const estimate = pool.ident("feat","flow_estimate",files[1]).then(v => {finished=true; return v;});
    await Promise.race([started, estimate]);
    const cancel = pool.detectAll([{...files[1], id:"cancel"}], "{}").catch(e => e.key);
    if (!pool.cancelJob("cancel")) throw Error("missing queued job");
    const queued = pool.detectAll([files[1]], "{}");
    const [first] = await pool.detectAll([files[0]], "{}");
    const parallel = !finished;
    const [second] = await queued;
    const products = (parent, paths) => pool.linkInterp({parent,paths,table:new Uint8Array(1)}).then(r=>Array.from(r));
    const pending = products("hold",files.map(f=>f.path));
    const readOnly = await Promise.race([opened,pending]);
    const reversed = products("next",[files[1].path,files[0].path,files[1].path]);
    const single = pool.detectAll([files[0]], "{}");
    const [one,two,again] = await Promise.all([pending,reversed,single]);
    // tp.link is two calls: a job that waits for the same indexes does not get between them
    const order = [], shares = [], link = pool.link({paths:files.map(f=>f.path),table:new Uint8Array(1),rules:new Uint8Array(1),peaks:[]}, "", v => shares.push(v.toFixed(3))).then(r => { order.push("link"); return r; });
    const waits = pool.ident("feat","flow_estimate",files[0]).then(() => order.push("waits"));
    const linked = await link;
    await waits;
    if (order.join() !== "link,waits") throw Error("a job got between the two calls of tp.link");
    if (Array.from(linked.table).join() !== "1,2" || linked.pairing !== "paired") throw Error("tp.link lost its results");
    if (shares.join() !== "0.890,0.890,0.945") throw Error("shares of tp.link: "+shares);
    return [readOnly,one,two,again[0][0],await cancel, parallel, finished, first[0], second[0], await estimate];
  } finally { pool.cancel(); }
}"""


def run(browser):
    page = browser.new_page()
    routes = {
        "/": ("text/html", "<title>Flow</title>"),
        "/pool.js": ("text/javascript", DELAY + WORKER.read_text(encoding="utf-8")),
        **{f"/{n}": ("text/javascript", WORKER.with_name(n).read_text(encoding="utf-8")) for n in ("feat-write.js", "feat-known.js", "feat-align.js")},      # the modules it imports
        "/kernel.js": ("text/javascript", KERNEL),
        "/interp.bin": ("application/octet-stream", "stub"),
        "/proofs.bin": ("application/octet-stream", "stub"),
        "/kernel.bin": ("application/octet-stream", "stub"),
    }

    class Handler(BaseHTTPRequestHandler):
        def do_GET(self):
            if self.path not in routes:
                self.send_error(404)
                return
            mime, body = routes[self.path]
            self.send_response(200)
            self.send_header("Content-Type", mime)
            self.end_headers()
            self.wfile.write(body.encode())

    with ThreadingHTTPServer(("127.0.0.1", 0), Handler) as server:
        Thread(target=server.serve_forever, daemon=True).start()
        try:
            page.goto(f"http://127.0.0.1:{server.server_port}/")
            page.evaluate("() => { window.check = (" + CHECK + ")() }")
            page.wait_for_function("() => window.check.then(() => true)", timeout=30000)
            result = page.evaluate("window.check")
        finally:
            server.shutdown()
    assert result == [True, [1, 2], [2, 1, 2], 1, "tpmine.feat.cancelled", True, True, 1, 2, "2"], result


if __name__ == "__main__":
    with sync_playwright() as pw:
        browser = pw.chromium.launch()
        try:
            run(browser)
            print(BROWSER, "OK")
        finally:
            browser.close()
