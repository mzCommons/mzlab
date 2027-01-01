// @ts-strict
// Page side of the Rust engine: browser.js hands every GET of the routes in RUST_ROUTES to this module first. It answers them from
// rust-worker.js (the same JSON as mzlab/api.py, the reference of the tests); null = the request is not one it answers.
//
// Supervisor: if the worker dies (a trap, a lost memory, a script error) it is terminated, a new one is started, the files of the session
// are opened again and the page shows `error.engineRestarted`; a second death within a minute switches the engine off for the rest of the
// session (`error.engineFallback`: the page asks to be reloaded). A death with the signature of a lack of memory (a trap or `rust_oom` after the memory grew) is not
// retried as it is: once the engine restarts with half the budget, a second time the engine is off with `error.memoryBudget`, never a loop of restarts.
// The .wasm is compiled once here and the same WebAssembly.Module goes to every worker of the engine (null = the worker compiles it).
import { infoRoute } from "./rust-bridge-info.js";
import { hasScan, scanRoutes, refusal, goneRefusal } from "./rust-scans.js";
import { diffRoute } from "./rust-diff.js";
import { makeConvertCentroids, makeFlowCentroid } from "./rust-centroidi.js";
import { wiffApi } from "./rust-convert.js";
import { makeNativo } from "./rust-nativo-pagina.js";
import { makeRecycler } from "./rust-recycle.js";
import { indexXicBin } from "./rust-xicbin.js";
import { ha, stato, nota, serve } from "./capacita.js";
import { SHARES_MODULE, compileOnce, ordered, cancelJob, judgeDeath, forgetFaults, stepDown, takeDown, lowerTo, off } from "./rust-supervisor.js";
import * as BUD from "./rust-budget.js";

// plain Array from doubles (the answer is stringified next): the loop beats Array.from on a typed array
const arr = a => { const o = new Array(a.length); for (let i = 0; i < o.length; i++) o[i] = a[i]; return o; };
// A memory refusal of the engine is told with its numbers (the phase says the way out); true when `error` (the worker's answer) is one.
function refusedMemory(/** @type {unknown} */ error, /** @type {(key: string, params?: any) => void} */ notify) {
  /** @type {any} */ let e = {}; try { e = JSON.parse(String(error)) || {}; } catch (_) { /* not an engine error */ }
  if (e.error_key !== "error.memoryBudget") return false;
  notify(e.error_key, e.params); return true;
}

export function createBridge({ workerUrl, notify, onBlocked = () => {} }) {
  const blobs = new Map();                 // file name -> Blob of every file uploaded in this page
  let slots = [], order = /** @type {any} */ (null); const settle = () => { if (order) api.noteExplore(order); };     // slots: k -> { name, blob, info, bad, opening }; order: the same files in another order, opened again at the next request (once for many moves)
  let worker = null, seq = 0, peakMem = 0;
  const pending = new Map();               // id -> { res, worker, onp, msg }; `api.waiting` counts them for the restart after an update (update-restart.js)
  const stats = { rust: 0, python: 0, restarts: 0, mzml: 0 };       // mzml: how many times a file was read as an mzML (not from its index)
  const api = BUD.attach({ enabled: true, disabled: false, waiting: () => pending.size, stats, budgetMb: BUD.sessionLevel(), strikes: 0, pendingDown: /** @type {{ current: number, strikes: number } | null} */ (null), lastPanic: /** @type {string | null} */ (null) }); const death = { restarts: /** @type {number[]} */ ([]), ooms: /** @type {number[]} */ ([]), api, stats };       // for judgeDeath
  const base = n => String(n || "").split(/[\\/]/).pop() || "";
  const recycler = api.recycler = makeRecycler({ pending, worker: () => worker, recycleNow: () => { stop(worker, { dead: true }); stats.recycled = (stats.recycled || 0) + 1; respawn(); }, disabled: () => api.disabled, limitMb: () => api.budgetMb || (api.choice && api.choice.mb) || 0, files: () => slots.filter(Boolean).length });
  let upOk = (/** @type {boolean} */ ok) => {}; api.up = new Promise(r => { upOk = ok => r(ok); }); const wasmModule = compileOnce(new URL("wasm/mzlab_wasm_bg.wasm", workerUrl));      // up: true once the .wasm is compiled or a worker has its engine, false when the download failed; browser.js times the reopening of the stored files from it
  function spawn() {
    const w = /** @type {Worker & { send?: any }} */ (new Worker(workerUrl, { type: "module" })); peakMem = 0; wasmModule().then(m => { if (m || SHARES_MODULE) upOk(!!m); }); w.send = ordered(w, wasmModule, () => api.budgetMb, () => ++seq, BUD.policy, BUD.whenProbed, () => takeDown(api));
    w.onmessage = ev => {
      const m = ev.data;
      if (m.op === "ready") { upOk(true); if (m.cap) { nota(m.cap); if (stato("motore") === "no") off(api, slots, notify, "cap.engine"); } return; } if (m.op === "blocked") { onBlocked(); return; }                                                     // the saved files are held by another tab
      if (m.op === "notice") { if (m.key === "error.poolLowered") BUD.poolLowered(api, m.params); notify(m.key, m.params); return; }  if (m.op === "cap-off") { serve(m.fn); return; }  if (m.op === "budget-choice") { BUD.chosen(api, m.choice); return; } if (m.op === "budget-down") { if (lowerTo(api, stats, m, BUD.lowered)) notify("error.engineLowered"); else { stop(worker, { dead: true }); off(api, slots, notify, "error.engineOffMemory"); } return; }   // notice: e.g. error.memoryBudget from the pool of the indexes
      if (m.op === "progress") { const q = pending.get(m.id); if (q && q.onp) q.onp(m); return; }       // a conversion that is still running
      const p = pending.get(m.id);
      if (!p) { if (m.buf) recycle(m.buf); return; }
      pending.delete(m.id); peakMem = Math.max(peakMem, m.mem || 0); recycler.seen(m.mem);
      if (m.fatal) { p.res({ dead: true, error: m.error }); died(w, { text: m.error, panic: m.panic, mem: m.mem }); } else p.res(m);
    };
    w.onerror = e => died(w, { text: e && e.message });
    worker = w;
  }
  function recycle(buf) { if (worker) worker.send({ op: "recycle", bufs: [buf] }, [buf]); }
  function rpc(msg, onp) { settle();
    return new Promise(res => {
      if (!worker || api.disabled) return res({ dead: true });
      const id = ++seq;
      pending.set(id, { res, worker, onp, msg });
      worker.send({ ...msg, id });
    });
  }
  function stop(w, res) {
    worker.terminate(); worker = null;
    for (const [id, p] of pending) if (p.worker === w) { pending.delete(id); p.res(res); }
  }
  function respawn() {
    spawn();
    slots.forEach((s, k) => { if (s) { s.gen = (s.gen || 0) + 1; s.bad = false; s.idx = false; s.mzml = null; s.opening = open(k, s); } });       // the files come back from the session; a bumped generation retires the opens still waiting on the dead worker
  }
  function died(w, info) {
    if (w !== worker) return;
    stop(w, { dead: true });
    const act = judgeDeath(death, info, peakMem);
    if (act === "down") { stepDown(api); respawn(); return; }       // a death for lack of memory: the new worker asks Rust for the level below
    if (act === "restart") { respawn(); notify("error.engineRestarted"); return; }
    off(api, slots, notify, act === "oom" ? "error.engineOffMemory" : "error.engineFallback");
  }
  // A file has ONE reader: its .mzidx (OPFS), which answers TIC, XIC, scan lists and filters without reading the mzML. The mzML itself is opened
  // only for what needs the spectra (single scans), the first time they are asked, or at once when the file has no index (no OPFS).
  function openMzml(k, s) {
    stats.mzml++; (stats.mzmlOf = stats.mzmlOf || []).push(s.name);
    if (!s.blob) { s.bad = true; return Promise.resolve(); }
    const gen = s.gen;
    return rpc({ op: "open", slot: k, blob: s.blob }).then(r => {
      if (s.gen !== gen) return;                                              // answered for a worker that was replaced since: the new open owns the slot
      if (r.dead || r.error) {
        s.bad = true;
        let e = {}; try { e = JSON.parse(r.error) || {}; } catch (_) { /* not an engine error */ }
        if (e.error_key === "error.memoryBudget") notify("error.memoryBudget", e.params);   // this file is not opened: the notice names the phase, the estimate and the budget
        return;
      }
      s.info = JSON.parse(r.info);
    });
  }
  const needMzml = (k, s) => s.mzml || (s.mzml = s.info ? Promise.resolve() : openMzml(k, s));
  function open(k, s) {
    const gen = s.gen;
    return rpc({ op: "idxopen", slot: k, name: s.name, pol: s.pol, part: s.part }).then(r => {
      if (s.gen !== gen || slots[k] !== s) return;                            // the worker died and respawn() started a new open, or the session changed: this stale answer must not touch the slot, nor read a whole file nobody shows
      s.idx = r.dead || r.error ? null : JSON.parse(r.info);                 // { scans, hr1 }
      if (!s.idx) { s.mzml = refusedMemory(r.error, notify) ? (s.bad = true, Promise.resolve()) : openMzml(k, s); return s.mzml; }      // no memory beside the open files (routes_open.rs): the whole mzML would need more, so it is not tried
    });
  }
  api.start = () => { if (!worker && !api.disabled) { if (stato("motore") !== "no") spawn(); else { serve("motore"); off(api, slots, notify, ha("simd128") ? "cap.engine" : "error.noSimd"); } } }; BUD.wire(api, () => worker);
  api.noteUpload = (name, body) => { try { blobs.set(base(name), body instanceof Blob ? body : new Blob([body])); for (const s of slots) if (s && s.name === base(name)) s.blob = blobs.get(base(name)); } catch (_) { /* optional */ } }; api.blobOf = name => blobs.get(base(name)) || null;   // the file as the page was given it (the Export mzML of Flow)
  api.noteRemove = name => { blobs.delete(base(name)); if (api.unmarkNative) api.unmarkNative(name); };
  // a new session keeps the uploaded files (and their blobs) unless it starts afresh
  api.noteNew = (/** @type {boolean} */ fresh) => { if (fresh) blobs.clear(); api.noteExplore(null); }; api.noteOrder = (/** @type {any} */ body) => { order = body; };
  // the session: samples[k].file is the file of item k; a part of a mixed file ("name.mzML#tag") shares the index of its file, the MRM part and a polarity part have their own slot on the same file (a polarity part reads the sections of its polarity)
  api.noteExplore = body => { if (body && body.append) settle(); order = null;
    const more = !!(body && body.append);                           // a file added to the session that is open: the others stay where they are
    if (!more) { slots = []; if (worker && !api.disabled) worker.send({ op: "reset", id: ++seq, keep: ((body && body.samples) || []).map((/** @type {any} */ s) => base(String(s.file || "").split("#")[0])) }); }
    const first = more ? slots.length : 0;
    for (const [i, s] of ((body && body.samples) || []).entries()) {
      const k = first + i;
      const f = String(s.file || ""), blob = blobs.get(base(f));
      const tag = f.includes("#") ? f.slice(f.indexOf("#") + 1) : "";
      if (api.disabled) { slots[k] = null; continue; }
      slots[k] = { name: base(f.split("#")[0]), blob: blobs.get(base(f.split("#")[0])) || blob || null, info: null, bad: false, idx: false, mzml: null, part: tag, pol: /[ _]pos$/i.test(tag) ? 1 : /[ _]neg$/i.test(tag) ? -1 : 0 };
      slots[k].opening = open(k, slots[k]);
    } recycler.check();
  };
  // a worker busy in one long call cannot hear a message: cancelling stops it and starts a new one (not a fault). the files of a maker are read as they are, in the browser and in the desktop app (rust-nativo-pagina.js)
  const cancelable = { rpc, base, current: () => worker, abort: (/** @type {any} */ w, /** @type {string | undefined} */ dest) => { if (dest) { cancelJob(w, dest, { pending, api, respawn, current: () => worker, drop: () => { worker = null; } }); return; } stop(w, { dead: true, cancelled: true }); if (!api.disabled) respawn(); } };
  const convertCentroids = makeConvertCentroids(cancelable);
  Object.assign(api, wiffApi(rpc, base), { convertCentroids, flowCentroid: makeFlowCentroid(cancelable, convertCentroids) }, makeNativo(cancelable));
  // true when the files at these slots have their index open (a part of a mixed file or a file without index: false)
  api.ready = async ks => { settle();
    if (!ks.length || !ks.every(k => Number.isInteger(k) && slots[k])) return false;
    await Promise.all(ks.map(k => slots[k].opening));
    return ks.every(k => slots[k] && slots[k].idx && !slots[k].bad);
  };
  api.crash = grow => rpc({ op: "crash", grow: grow || 0 });
  api.forgetFaults = () => { forgetFaults(death); BUD.forgetLevel(); if (!worker) respawn(); };      // test hook: starts the count of deaths again and brings a stopped engine back
  api.stop = () => { if (worker) { worker.terminate(); worker = null; } };                // reset.js: the worker holds sync handles on the files
  api.rpc = rpc;                                                       // for lr.js (the engine of the page)

  const num = (q, n, d) => { const v = q.get(n); return v === null || v === "" ? d : Number(v); };
  const empty = (q, ...names) => names.every(n => !q.get(n));
  const trace = async (k, op, level, extra, px) => {
    const r = await rpc({ op, slot: k, level, px, ...extra });
    if (r.dead || r.error) return null;
    const a = new Float64Array(r.buf, 0, r.len), n = r.n;
    const out = { rt: arr(a.subarray(0, n)), y: arr(a.subarray(n, 2 * n)) };
    recycle(r.buf);
    return out;
  };

  async function indexRoute(s, k, path, u, t0) {
    let r = path === "/api/spectrum" && s.blob ? await rpc({ op: "specexact", slot: k, query: u.search, blob: s.blob }) : null;   // the op with the file too: one scan of a centroid HR file (exact peaks), the spacing of a single-precision profile level, a short window of a very long index (scan_window.rs); when it cannot be read, the index alone
    if (!r || (!r.dead && !r.info)) r = await rpc(path === "/api/channels" && s.blob ? { op: "canali", slot: k, name: base(s.name).split("#")[0], blob: s.blob } : { op: "route", slot: k, path, query: u.search, blob: path === "/api/ionimage" ? s.blob : undefined });      // the channels also read the chromatograms of the mzML (SRM, UV)
    if (r.dead || r.error || !r.info) return (path === "/api/spectrum" && r.error && u.searchParams.has("mzoff")) || (/^\/api\/(raw(checks|ms2)|ionimage|riladder)$/.test(path) && r.error) ? refusal(r) : goneRefusal(r);   // a bad m/z offset: the engine's worded refusal (err.mz.offset.*), not "unavailable"
    stats.rust++;
    return { status: 200, text: r.info, ms: performance.now() - t0 };
  }
  const INDEX_ROUTES = /^\/api\/(chrom|filters|scanlist|nearest_scan|spectrum|dda|dda_window|scan_axis|msn_tree|channels|scan_stats|rawms2|rawxic|rawchecks|specions|injections|ionimage|mdf|riladder)$/;
  const hasRef = q => !!q.get("ref");
  // Returns { status, text } or null (the route is unavailable: browser.js answers err.route.unavailable).
  api.handle = async (method, url, init) => { settle();
    const u = new URL(url, "http://x/"), q = u.searchParams, path = u.pathname;   // the page asks with a relative url ("api/..."): the checks use the resolved path
    if (!api.enabled || api.disabled || (method !== "GET" && !(method === "POST" && (path === "/api/msnlib/add" || path === "/api/msnlib/search" || path === "/api/mantraces" || path === "/api/mansummary"))) || !worker) return null;
    const level = num(q, "level", 1), px = Math.max(0, num(q, "px", 0) | 0);
    const t0 = performance.now();
    const k0 = num(q, "k", -1);
    if (hasScan(path, q) && slots[k0]) {
      const r = await scanRoutes({ slots, rpc, stats }, k0, path, q, u.search);
      if (r) return { status: 200, ...r, ms: performance.now() - t0 };
    }
    if (hasRef(q) && /^\/api\/(chrom|xic|mrm)$/.test(path)) {
      const r = await diffRoute({ slots, rpc }, path, u);
      if (r) { stats.rust++; return { ...r, ms: performance.now() - t0 }; }
      return null;
    }
    if ((INDEX_ROUTES.test(path) || (path === "/api/xic" && q.get("channel"))) && !hasRef(q)) {       // a trace or a list inside a channel: the engine of the index builds the channels itself
      const s = slots[k0];
      if (!s) return null;
      await s.opening;
      if (s.bad) return null;
      if (s.idx) return path === "/api/chrom" && !s.idx.scans ? infoRoute(path, u, { slots, rpc, base, stats, t0 }) : indexRoute(s, k0, path, u, t0);   // an MRM file has no scans: its chromatograms; a file without index goes on to the TIC/XIC/spectra below
    }
    if (path === "/api/mrm" && !hasRef(q)) {                         // the SRM transitions: chromatograms of the mzML (no scans, no peaks)
      const ks = (q.get("k") || "").split(",").filter(Boolean).map(Number);
      if (!ks.length || !ks.every(k => Number.isInteger(k) && slots[k])) return null;
      await Promise.all(ks.map(k => slots[k].opening));
      if (!ks.every(k => slots[k] && slots[k].idx && !slots[k].bad && slots[k].blob)) return null;
      const rs = await Promise.all(ks.map(k => rpc({ op: "mrm", slot: k, blob: slots[k].blob })));     // all requests in flight at once, the parts keep the order of ks
      if (rs.some(r => r.dead || r.error || !r.info)) return rs.map(goneRefusal).find(Boolean) || null;
      const parts = ks.map((k, i) => `{"k":${k},"transitions":${rs[i].info}}`);
      stats.rust++;
      return { status: 200, text: `{"files":[${parts.join(",")}]}`, ms: performance.now() - t0 };
    }
    if (/^\/api\/(manint|mantraces|mansummary|manvalley|manfollow|manauto|ms2tr|fileinfo|masscal|msn_grafo|msn_grafo\/export|msnlib\/add|msnlib\/search)$/.test(path)) return infoRoute(path, u, { slots, rpc, base, stats, t0, init });
    if (path === "/api/scaninfo") {
      const s = slots[k0], sid = num(q, "sid", NaN);
      if (!s) return null;
      await s.opening;
      if (!s.idx || !s.idx.scans || s.bad || !s.blob || !Number.isInteger(sid) || sid < 0) return null;
      const r = await rpc({ op: "scaninfo", slot: k0, sid, blob: s.blob });
      if (r.dead || r.error || !r.info) return r.error ? refusal(r) : null;  // a scan outside the file: the engine's worded refusal
      stats.rust++;
      return { status: 200, text: r.info, ms: performance.now() - t0 };
    }
    if (path === "/api/xicbin") return indexXicBin({ slots, rpc, recycle, stats, handle: api.handle }, u, level, t0);   // api/xic as doubles (rust-xicbin.js)
    if (path === "/api/xic" && !hasRef(q)) {
      const ks = (q.get("k") || "").split(",").filter(Boolean).map(Number), mz = num(q, "mz", NaN), tol = num(q, "tol", 0.35);
      if (ks.length && isFinite(mz) && ks.every(k => Number.isInteger(k) && slots[k])) {
        await Promise.all(ks.map(k => slots[k].opening));
        if (ks.every(k => slots[k] && slots[k].idx && !slots[k].bad)) {
          const rs = await Promise.all(ks.map(k => rpc({ op: "idxxic", slot: k, level, mz, tol })));
          if (rs.some(r => r.dead || r.error || !r.info)) return null;
          const parts = ks.map((k, i) => `{"k":${k},${rs[i].info.slice(1)}`);
          stats.rust++;
          return { status: 200, text: `{"mz":${JSON.stringify(mz)},"tol":${JSON.stringify(tol)},"traces":[${parts.join(",")}]}`, ms: performance.now() - t0 };
        }
      }
    }
    // the rest needs the spectra of the mzML (or the file has no index): TIC and XIC of a file without index, single scans
    let ks;
    if (path === "/api/chrom") {
      if ((q.get("kind") || "tic") !== "tic" || !empty(q, "mz0", "mz1", "prec", "filt")) return null;
      ks = [k0];
    } else if (path === "/api/xic") ks = (q.get("k") || "").split(",").filter(Boolean).map(Number);
    else if (path === "/api/spectra") {
      if (!empty(q, "prec", "precursor", "filt") || q.get("merge") === "0") return null;      // merge=0 (no merge) is Python's; omitted or 1 = the merge by nominal mass
      ks = [k0];
    } else return null;
    if (!ks.length || ks.some(k => !Number.isInteger(k) || !slots[k])) return null;
    await Promise.all(ks.map(k => slots[k].opening));
    if (ks.some(k => slots[k].idx && !slots[k].idx.scans)) return null;             // an MRM file has no scans: Python's
    await Promise.all(ks.map(k => needMzml(k, slots[k])));
    if (ks.some(k => !slots[k] || slots[k].bad || !slots[k].info || !slots[k].info.spectra)) return null;
    let body;
    if (path === "/api/chrom") {
      const t = await trace(ks[0], "tic", level, {}, px); if (!t) return null; body = t;
    } else if (path === "/api/xic") {
      const mz = num(q, "mz", NaN), tol = num(q, "tol", 0.35);
      if (!isFinite(mz)) return null;
      const traces = [];
      for (const k of ks) { const t = await trace(k, "xic", level, { mz, tol }, px); if (!t) return null; traces.push({ k, ...t }); }
      body = { mz, tol, traces };
    } else {
      const info = slots[ks[0]].info, lv = info.levels[String(level)];
      const i0 = num(q, "i0", NaN), i1 = num(q, "i1", NaN);
      if (!info.unit || !lv || lv[1] || !(i0 >= 0 && i0 <= i1 && i1 - i0 + 1 <= 60 && i0 < lv[0])) return null;      // unit resolution centroids only
      const r = await rpc({ op: "spectra", slot: ks[0], level, i0, i1, bin: num(q, "bin", 0.1) });
      if (r.dead || r.error || !r.n || !r.buf) return null;
      const a = new Float64Array(r.buf, 0, r.len), scans = [];
      let w = 2;
      for (let c = 0; c < a[1]; c++) {
        const sid = a[w], rt = a[w + 1], n = a[w + 2]; w += 3;
        scans.push({ i: i0 + c, sid, rt, mode: "centroid", mz: arr(a.subarray(w, w + n)), y: arr(a.subarray(w + n, w + 2 * n)) });
        w += 2 * n;
      }
      body = { n: a[0], scans };
      recycle(r.buf);
    }
    stats.rust++;
    return { status: 200, text: JSON.stringify(body), ms: performance.now() - t0 };
  };
  return api;
}
