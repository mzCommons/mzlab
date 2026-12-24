// @ts-check
// Flow web runner, worker side: loads the `feat` .wasm of mzFinder and answers `stima`, the memory that aligning a stored series asks for (Rust `estimate_series`, the
// rule of `slabs::stima`), `detect`, the memory that detecting one index asks for (`estimate_detect`, from its header), and the facts the record of a run (prov/1) asks of the files in OPFS: `meta` (estimates and memory of a job, `flow_job_meta`, on the lineage `flow_job_lineage` of the `rotte` .wasm writes), `sha` (SHA-256 and size of a file, read
// in pieces), `source` (the file an index was made from); `recipe` is `flow_job_recipe` of `rotte`, which holds the planner. Only these live here; the steps run in the pool of feat-worker.js. Used by flow-web-run.js and flow-web-prov.js.
/** @type {any} */ let mod = null;
/** @type {any} */ let rotte = null;
// what this worker and the ones of the pool measured on the files
const known = import(new URL("../feat-known.js", self.location.href).href).then(x => x.knownHere(() => [mod]));

/** the module of the entry `m` of the pool: { jsUrl, wasmUrl, sha256? } @param {any} m */
async function fetchModule(m) {
  if (!m) throw Object.assign(new Error("err.route.unavailable"), { key: "err.route.unavailable" });
  const bytes = await (await fetch(m.wasmUrl)).arrayBuffer();
  if (m.sha256) {
    const h = [...new Uint8Array(await crypto.subtle.digest("SHA-256", bytes))].map(b => b.toString(16).padStart(2, "0")).join("");
    if (h !== m.sha256) throw Object.assign(new Error("error.featWasmHash"), { key: "error.featWasmHash" });
  }
  const g = await import(m.jsUrl);
  await g.default({ module_or_path: bytes });
  return g;
}

/** the `feat` .wasm @param {any} m */
async function load(m) {
  if (!mod) mod = await fetchModule(m);
}

/** the `rotte` .wasm, which holds the planner: the recipe and the lineage of a job read the plan @param {any} m */
async function loadRotte(m) {
  if (!rotte) rotte = await fetchModule(m);
}

/** an error of the .wasm is JSON { error_key, params } @param {any} e */
function describe(e) {
  const text = String(e && e.message || e);
  try { const j = JSON.parse(typeof e === "string" ? e : text); if (j && j.error_key) return { key: j.error_key, params: j.params || {}, text }; } catch (_) { /* not JSON */ }
  return { key: e && e.key || "error.featWorker", params: {}, text };
}

/** OPFS sync handles of the paths (a path twice is one handle) and the reader the .wasm calls: read(k, offset, length) @param {string[]} paths */
async function open(paths) {
  const hs = /** @type {Map<string, any>} */ (new Map());
  let shared = true;      // as `openSync` of feat-worker.js: the readers of an index share it where the browser can
  for (const path of paths) {
    if (hs.has(path)) continue;
    const parts = path.split("/").filter(Boolean), name = /** @type {string} */ (parts.pop());
    let d = await navigator.storage.getDirectory(); for (const p of parts) d = await d.getDirectoryHandle(p);
    const fh = await d.getFileHandle(name);
    for (let i = 0; ; i++) {   // a handle of a worker that has just died is released a moment later (InvalidStateError: WebKit's name for a taken file)
      try { const h = await /** @type {any} */ (fh).createSyncAccessHandle(...(shared ? [{ mode: "read-only" }] : [])); hs.set(path, { h, size: h.getSize() }); break; }
      catch (e) { if (shared && /^(TypeError|NotSupportedError)$/.test(/** @type {any} */ (e).name)) { shared = false; continue; }
        if (i >= 40 || !/^(NoModificationAllowed|InvalidState)Error$/.test(/** @type {any} */ (e).name)) throw e; await new Promise(r => setTimeout(r, 50)); }
    }
  }
  const read = (/** @type {number} */ k, /** @type {number} */ off, /** @type {number} */ len) => { const b = new Uint8Array(len); hs.get(paths[k]).h.read(b, { at: off }); return b; };
  return { read, sizes: paths.map(p => hs.get(p).size), close: () => { for (const x of hs.values()) x.h.close(); } };
}

/** true when two readers can have one file of OPFS open together (`mode: "read-only"`): a browser that ignores the mode refuses the second one */
async function sharing() {
  const d = await navigator.storage.getDirectory(), name = "mzlab-shared-" + crypto.randomUUID(), hs = /** @type {any[]} */ ([]);
  try {
    const fh = /** @type {any} */ (await d.getFileHandle(name, { create: true }));
    for (let i = 0; i < 2; i++) hs.push(await fh.createSyncAccessHandle({ mode: "read-only" }));
    return true;
  } catch (_) { return false; } finally { for (const h of hs) h.close(); await d.removeEntry(name).catch(() => {}); }
}

/** the answer of the facts above @param {any} m */
async function facts(m) {
  if (m.op === "shared") return JSON.stringify(await sharing());
  // the recipe text of a job reads no file: a JSON string, so the page gets the text the engine wrote
  if (m.op === "recipe") { await loadRotte(m.rotte); return JSON.stringify(rotte.flow_job_recipe(m.plan, m.registry, m.instance, m.filled !== false)); }
  await load(m.wasm);
  // the lineage of the job (its step, what the plan writes, the layers of its line) before any file is opened
  if (m.op === "meta") await loadRotte(m.rotte);
  const lineage = m.op === "meta" ? rotte.flow_job_lineage(m.plan, m.registry, m.instance) : "";
  const f = await open(m.paths);
  try {
    if (m.op === "sha") return mod.flow_file_sha(f.read, f.sizes[0]);
    if (m.op === "source") return mod.flow_idx_source(f.read, f.sizes[0]);
    if (m.op === "detect") return mod.estimate_detect(f.read, f.sizes[0], m.recipe || "", m.budgetMb || 0);
    const stored = await Promise.all((m.stored || []).map(async (/** @type {string} */ path) => {
      const parts = path.split("/").filter(Boolean), name = /** @type {string} */ (parts.pop());
      let d = await navigator.storage.getDirectory(); for (const p of parts) d = await d.getDirectoryHandle(p);
      return new Uint8Array(await (await (await d.getFileHandle(name)).getFile()).arrayBuffer());
    }));
    if (m.op === "signals") return mod.flow_signals(stored[0], m.most);
    return mod.flow_job_meta(lineage, f.read, f.sizes, stored, m.budgetMb || 0);
  } finally { f.close(); }
}

self.onmessage = async (/** @type {MessageEvent} */ ev) => {
  const m = ev.data;
  try {
    if (m.op) {
      const r = await (await known).around(m.known, async () => ({ json: await facts(m) }));
      self.postMessage({ id: m.id, ok: true, ...r });
      return;
    }
    await load(m.wasm);
    const files = m.files.map((/** @type {ArrayBuffer} */ b) => new Uint8Array(b));
    self.postMessage({ id: m.id, ok: true, json: mod.estimate_series(files, m.recipe || "", m.budgetMb || 0) });
  } catch (e) { self.postMessage({ id: m.id, error: describe(e) }); }
};
export {};
