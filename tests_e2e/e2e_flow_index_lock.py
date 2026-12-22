"""Two synthetic HR indexes in the real feature pool. Use stub kernels and, on builds without OPFS, in-memory handles."""
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from threading import Thread

from playwright.sync_api import sync_playwright

WORKER = Path(__file__).resolve().parents[1] / "TP_Mine/files/feat-worker.js"
KERNEL = """
export default async () => ({memory: new WebAssembly.Memory({initial: 1})});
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
  const h = await open.apply(this, args);
  if (this.name === "second.mzidx" && estimating) {
    self.postMessage({held:true});
    await new Promise(resolve => setTimeout(resolve, 9000));
  }
  return h;
};
let estimating = false;
self.addEventListener("message", e => { estimating = e.data.op === "flow_estimate"; });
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
  let held;
  const started = new Promise(resolve => { held = resolve; });
  class Reader extends Worker {
    constructor(...args) {
      super(...args);
      this.addEventListener("message", e => { if (e.data.held) held(); });
    }
  }
  const feat = {jsUrl: location.origin+"/kernel.js", wasmUrl: "/kernel.bin"};
  const pool = createFeatPool({workerUrl: "/pool.js", WorkerClass: Reader, wasm:{feat}, size:2});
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
    return [await cancel, parallel, finished, first[0], second[0], await estimate];
  } finally { pool.cancel(); }
}"""


def run(browser):
    page = browser.new_page()
    routes = {
        "/": ("text/html", "<title>Flow</title>"),
        "/pool.js": ("text/javascript", DELAY + WORKER.read_text(encoding="utf-8")),
        "/kernel.js": ("text/javascript", KERNEL),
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
    assert result == ["tpmine.feat.cancelled", True, True, 1, 2, "2"], result


if __name__ == "__main__":
    with sync_playwright() as pw:
        for engine in (pw.chromium, pw.webkit):
            browser = engine.launch()
            try:
                run(browser)
                print(engine.name, "OK")
            finally:
                browser.close()
