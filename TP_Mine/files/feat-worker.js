// @ts-strict TPMINE-PRIVATE  mzFinder supervisor (createFeatPool) and module worker share this URL.
// Workers read OPFS indexes synchronously and transfer copies of WASM output. The pool shares its memory budget
// across jobs and retries a crashed job once. The archive worker alone writes files, through a temporary .part.
// Messages of the worker: { op, id, ... } -> { id, ok: true, ...result } | { id, error: { key, params, text }, fatal }. Errors of the .wasm are JSON { error_key, params } (a recipe the engine refuses is "error.badRecipe").
import { noSpace, ownName, writeNew, writeWhole } from "./feat-write.js"; import { knownHere, knownStore } from "./feat-known.js"; import { alignHandlers, alignOps } from "./feat-align.js";
const IN_WORKER = typeof WorkerGlobalScope !== "undefined" && self instanceof WorkerGlobalScope;
// ---------------------------------------------------------------- page side
export const poolSize = (small, cores, cap) => { const n = Math.max(1, Math.min((cores || 2) - 1, cap >= 1 ? Math.min(cap, 16) : 4)); return small ? Math.min(n, 2) : n; };   // cap: hidden test knob (flow-web-run.js `workers`), default 4
const HELD_MB = 256, IDLE_MS = 20000;      // the memory of a .wasm never shrinks: a pool idle for this long closes its workers (the next job starts one again, a few tens of ms)
export const budgetOf = o => (typeof o.budgetMb === "function" ? o.budgetMb() : o.budgetMb) || (globalThis.MZLAB_RUST && (globalThis.MZLAB_RUST.budgetMb || (globalThis.MZLAB_RUST.choice && globalThis.MZLAB_RUST.choice.mb))) || 0;   // Working memory of a step in MB: `budgetMb` of the pool (a number or a function), else the safe budget of the engine of the page (`MZLAB_RUST`: its choice, or the level the supervisor lowered it to), else 0 (= 192)
export const shareOf = (mb, n) => (mb > 0 && n > 1 ? Math.max(Math.floor(mb / n), Math.min(mb, 64)) : mb);   // n steps at once share the budget of the page, never under 64 MB (a step the share cannot hold asks for more, `error.featMemory`)
export const holdOf = (mb, n) => Math.min(64, Math.floor((mb > 0 ? mb : 192) / 4 / Math.max(n, 1)));   // MB of index a detection may keep in memory (`openHeld`) when n run at once: a quarter of the budget of the page for all of them, so a computer with 4 GB (budget 512) keeps 128 MB at most
const fail = (key, params, text) => Object.assign(new Error(text || key), { key, params: params || {} });
// nothing queued, nothing running, no call to the archive worker for `idleMs`: the workers go (the state of a job lives in the page, never in an idle worker)
// One structured clone per call: a full-span Uint8Array goes to postMessage as it is (the clone is the snapshot, a retry clones again).
// A subview or a shared buffer is copied first, because the clone takes the WHOLE underlying buffer. The caller's buffer is never transferred.
const own = b => (b instanceof Uint8Array && (b.byteOffset !== 0 || b.byteLength !== b.buffer.byteLength || (typeof SharedArrayBuffer !== "undefined" && b.buffer instanceof SharedArrayBuffer)) ? b.slice() : b);
function idleRest(idleMs, st, slots, queue, kill) {
  let idle = null;
  const rest = () => {
    clearTimeout(idle); if (!idleMs) return;
    idle = setTimeout(() => {
      if (queue.length || [...slots].some(s => s.busy) || (st.archive && st.archive.calls.size)) return rest();
      for (const s of [...slots]) kill(s);
      if (st.archive) { try { st.archive.w.terminate(); } catch (_) { /* gone */ } st.archive = null; }
    }, idleMs);
  };
  return rest;
}

// opts: { workerUrl, wasm: { feat: { jsUrl, wasmUrl, sha256? }, proofs: { ... }, table: { ... } }, size, budgetMb (working memory of a step of the .wasm, MB, a number or a function; 0 = the safe budget of the engine of the page, else 192; `setBudget(mb)` changes it and returns the old one), together (a promise: can two workers have one index open? false until it says so), idleMs (a pool with nothing to do for this long closes its workers, 0 = never; IDLE_MS), notify(key, params), onProgress(info), WorkerClass }
// The recipe is a JSON string: {"polarity": 1 | -1 | null, "mode": "ion" | "family"}.
// the supervisor: the workers alive, the queue of jobs, the replacement of a worker that dies
function createCore(opts) {
  const { workerUrl, wasm, notify = () => {}, WorkerClass = Worker } = opts;
  const limit = Math.max(1, opts.size || 1), known = opts.known || knownStore();
  const slots = new Set();                      // every worker alive: { w, busy, loaded:Set, dead }
  const st = /** @type {{ archive: any, cancelled: boolean, together: boolean }} */ ({ archive: null, cancelled: false, together: false }); opts.together?.then(v => { st.together = v; pump(); });
  const queue = [];                             // jobs waiting for a worker: { run(slot), resolve, reject, tried }
  const rest = idleRest(opts.idleMs ?? IDLE_MS, st, slots, queue, s => kill(s));
  function spawn() {
    const slot = { w: /** @type {any} */ (null), busy: false, loaded: new Set(), dead: false, calls: new Map(), seq: 0, held: 0, begun: false, open: () => {}, lost: /** @type {(text: string) => void} */ (() => {}) };
    const answer = ev => { const d = ev.data, c = slot.calls.get(d.id); if (!c) return; if (d.progress) { if (c.step) c.step(d.progress[0], d.progress[1]); return; } slot.calls.delete(d.id); if (d.held) slot.held = d.held; c(d); };
    const lost = text => { if (slot.dead) return; slot.dead = true; const cs = [...slot.calls.values()]; slot.calls.clear(); for (const c of cs) c({ error: { key: "error.featWorker", params: {}, text }, fatal: true }); };
    // a worker of its own; again on a slot that has one, it takes the place of that worker, whose memory goes back
    slot.open = () => { if (slot.w) { slot.w.onerror = slot.w.onmessageerror = null; slot.w.terminate(); slot.loaded.clear(); slot.held = 0; } slot.w = Object.assign(new WorkerClass(workerUrl, { type: "module" }), { onmessage: answer, onerror: e => lost(e && e.message || "worker error"), onmessageerror: () => lost("message error") }); };
    slot.open(); slot.lost = lost; return slot;
  }
  // send a message and wait for the answer; a worker that dies answers with a fatal error. `id` is the number of the message: a field of that name in `msg` is lost
  function call(slot, msg, transfer, step) {
    return new Promise((resolve, reject) => {
      const id = ++slot.seq;
      slot.calls.set(id, Object.assign(r => { known.add(r.known); if (r.error) reject(Object.assign(fail(r.error.key, r.error.params, r.error.text), { fatal: !!r.fatal })); else resolve(r); }, { step }));
      if (slot.dead) { slot.calls.delete(id); return reject(Object.assign(fail("error.featWorker"), { fatal: true })); }
      try { slot.w.postMessage({ ...msg, id, known: known.next(slot.w) }, transfer || []); } catch (e) { slot.calls.delete(id); reject(Object.assign(fail("error.featWorker", {}, String(e)), { fatal: true })); }
    });
  }
  // the table of chemical classes, a file beside the `.wasm` `attributio_rev` (admin only), fetched once when the first review opens; "" without it
  let classes = null;
  async function classesText() {
    const u = wasm.attributio_rev && wasm.attributio_rev.classesUrl;
    if (!u) return "";
    if (classes === null) classes = await (await fetch(u)).text();
    return classes;
  }
  async function ensure(slot, which) {          // load the .wasm of `which` in the worker once; keys that name the same .wasm (fused module) share the instance
    const first = !slot.begun; slot.begun = true; if (slot.loaded.has(which)) return;
    if (first && slot.held > HELD_MB * 1048576) slot.open();      // the memory of a .wasm only grows: a worker that keeps that much starts again before a step of another .wasm
    const m = wasm[which], twin = [...slot.loaded].find(k => wasm[k].wasmUrl === m.wasmUrl);
    const r = await call(slot, twin ? { op: "alias", which, of: twin } : { op: "init", which, jsUrl: m.jsUrl, wasmUrl: m.wasmUrl, sha256: m.sha256 || "" });
    slot.crate = r.crate || slot.crate;
    slot.loaded.add(which);
  }
  function kill(slot) { slot.dead = true; slots.delete(slot); try { slot.w.terminate(); } catch (_) { /* gone */ } }
  function pump() {
    while (queue.length) {
      const live = [...slots], at = st.together ? 0 : queue.findIndex(j => !live.some(s => s.current && j.paths.some(p => s.current.paths.includes(p))));   // exclusive OPFS handle: wait without occupying a worker; jobs only read an index, so where two readers can open it (`together`) none waits
      if (at < 0) return;
      let slot = live.find(s => !s.busy && !s.dead);
      if (!slot && slots.size < limit) { slot = spawn(); slots.add(slot); }
      if (!slot) return;
      start(slot, queue.splice(at, 1)[0]);
    }
  }
  async function start(slot, job) {
    slot.busy = true; slot.begun = false; slot.job = job.id; slot.current = job;
    try {
      const value = await job.run(slot, which => ensure(slot, which));
      slot.busy = false; slot.job = slot.current = undefined;
      if (slot.recycle) kill(slot);               // a worker of one heavy phase: its memory goes back by closing it
      job.resolve(value);
    } catch (e) {
      slot.busy = false; slot.job = slot.current = undefined;
      if (slot.recycle) kill(slot);
      if (job.cancelled) job.reject(fail("tpmine.feat.cancelled")); else if (e && e.fatal) {   // the worker is lost: a new one, and the job once more
        kill(slot);
        if (!job.tried && !st.cancelled) { job.tried = true; notify("tpmine.feat.restarted", { reason: e.key || "" }); queue.unshift(job); }
        else job.reject(e);
      } else job.reject(e);
    }
    pump(); rest();
  }
  function submit(run, id, path, first) {      // `first`: before the jobs that wait
    if (st.cancelled) return Promise.reject(fail("tpmine.feat.cancelled"));
    return new Promise((resolve, reject) => { queue[first ? "unshift" : "push"]({ run, resolve, reject, tried: false, id, paths: indexPaths(path) }); pump(); });
  }
  const cancelJob = makeCancel({ queue, slots, kill, fail });
  const atOnce = () => Math.min(limit, [...slots].filter(s => s.busy).length + queue.length);
  const copy = list => list.map(own);      // inputs of a job that may run again are copied, never transferred
  return { st, slots, queue, spawn, call, submit, cancelJob, kill, copy, rest, classesText, known, limit, budget: () => shareOf(budgetOf(opts), atOnce()), hold: () => holdOf(budgetOf(opts), atOnce()) };   // budget: a step's share among the jobs running or waiting, all of it alone
}
// the folder of a campaign as the worker reads it
const folder = (root, files) => JSON.stringify({ root, files: files.map(f => ({ path: f.path, size: f.file.size })) });
// cancelJob(id) of a core: a queued job is rejected, a running one loses its worker alone and is not tried again; false when no such job
const makeCancel = ({ queue, slots, kill, fail }) => id => {
  const at = queue.findIndex(j => j.id === id), slot = [...slots].find(s => s.busy && s.job === id);
  if (at >= 0) queue.splice(at, 1)[0].reject(fail("tpmine.feat.cancelled"));
  else if (slot) { slot.current.cancelled = true; slot.lost("cancelled"); kill(slot); }
  return at >= 0 || !!slot;
};
// progress of a detection for `onStep` and `onJob` (`f.id` names the job for `cancelJob`)
const detectStep = (opts, f) => (opts.onStep || opts.onJob) && ((d, t) => { opts.onStep?.({ phase: "detect", name: f.name, id: f.id, done: d, total: t }); if (f.id !== undefined) opts.onJob?.({ job: f.id, frac: t ? Math.min(1, d / t) : 1 }); });
// Runs a .wasm export over the job's files and writes into memory: { bytes }.
function viaFiles(m, run) {
  const out = memSink(), rd = new FileReaderSync();
  run((k, off, len) => new Uint8Array(rd.readAsArrayBuffer(m.files[k].slice(off, off + len))), out.write);
  return { bytes: out.bytes() };
}
// The exports of a campaign folder (admin mode): `kind` = schymanski | publication | quantify | gradient (`.wasm` `attributio_export`) or evidence (`.wasm` `attributio_rev`, it needs the review);
// `extra` = { matrix?, generated? }. Resolves with { files: [{ name, text } | { name, rows: { hojas } }], warnings }.
function exportOps(submit, call) {
  return {
    attributioExport: (files, root, kind, extra = {}) => submit(async (slot, load) => {
      const which = kind === "evidence" ? "attributio_rev" : "attributio_export";
      await load(which);
      const names = JSON.stringify({ ...extra, root, files: files.map(f => ({ path: f.path, size: f.file.size })) });
      return JSON.parse(new TextDecoder().decode((await call(slot, { op: "attributio_export", which, files: files.map(f => f.file), names, kind })).bytes));
    }),
    attributioMs2: (files, root, request) => submit(async (slot, load) => {      // `.wasm` attributio_ms2; request.op = engine | insilico | rearrange | rt | chimeric
      await load("attributio_ms2");
      const names = JSON.stringify({ root, files: files.map(f => ({ path: f.path, size: f.file.size })) });
      return JSON.parse(new TextDecoder().decode((await call(slot, { op: "attributio_ms2", files: files.map(f => f.file), names, request: JSON.stringify(request) })).bytes));
    }),
  };
}
// crateVersion(): the version of the crate mzlab-feat inside the .wasm (compared with cancello.json); preview(file, recipe): the estimates with their proofs, the histograms and three XIC
// of one file (JSON of mzlab_feat::params::preview_json); `recipe` may carry the 6 numbers of the panel; family(file, recipe): the `famiglia/1` record with the proofs of the arcs (family_record).
function previewOps(submit, call, opts, hold) {
  return {
    crateVersion() { return submit(async (slot, load) => { await load("feat"); return slot.crate; }); },
    preview(file, recipe) {
      return submit(async (slot, load) => {
        await load("feat");
        const t0 = performance.now();
        const r = await call(slot, { op: "preview", path: file.path, recipe, holdMb: hold() });
        if (opts.onProgress) opts.onProgress({ phase: "preview", name: file.name, done: 1, total: 1, ms: Math.round(performance.now() - t0), memMB: r.mem / 1048576 });
        return { ...JSON.parse(r.json), ms: Math.round(performance.now() - t0), crate: slot.crate };
      }, undefined, file.path);
    },
    family(file, recipe) { return submit(async (slot, load) => { await load("feat"); return JSON.parse((await call(slot, { op: "family", path: file.path, name: file.name, recipe })).json); }, undefined, file.path); },
  };
}
function proofOps(submit, call, copy, opts, budget) {
  return {
    // L7 (hypotheses of the parent searched in every file) and L8-L9 (graph of the proofs on the table) in two workers of their own: the hypotheses worker is closed
    // when it has answered (its memory goes back) and the state it leaves (small) is loaded by the worker of the proofs. Each can be refused with `error.featMemory`.
    // `structure`: grafo/1 JSON of the SMILES of the parent (optional). `hypotheses(...)` resolves with { state, tried, found, registry, ms }; `evidence(...)` with { table }.
    hypotheses({ stored, paths, rules, parent, parentRt, recipe, structure = "" }) {
      return submit(async (slot, load) => {
        await load("proofs");
        const t0 = performance.now();
        const h = await call(slot, { op: "hypotheses", files: copy(stored), paths, rules: own(rules), parent, parentRt, recipe, structure });
        slot.recycle = true;                    // the memory of the .wasm is not given back: the worker is closed
        if (opts.onProgress) opts.onProgress({ phase: "hypotheses", done: 1, total: 1, ms: Math.round(performance.now() - t0), memMB: h.mem / 1048576 });
        return { state: h.state, tried: h.tried, found: h.found, registry: h.registry, ms: Math.round(performance.now() - t0) };
      }, undefined, paths);
    },
    evidence({ table, state, minutes, parentMz, parentRt, recipe }) {
      return submit(async (slot, load) => {
        await load("proofs");
        const t0 = performance.now();
        const e = await call(slot, { op: "evidence", table: own(table), state: own(state), minutes, parentMz, parentRt, recipe, budgetMb: budget() });
        slot.recycle = true;
        if (opts.onProgress) opts.onProgress({ phase: "proofs", done: 1, total: 1, ms: Math.round(performance.now() - t0), memMB: e.mem / 1048576 });
        return { table: e.bytes };
      });
    },
  };
}

// Methods of the pool that read one row or one spectrum of the table (MS2 file, traces, compositions).
function rowOps(submit, call) {
  const linkInterp = (m, step, first) => submit(async (slot, load) => { await load("interp"); const r = await call(slot, { op: "tp_link_interp", ...m, table: own(m.table) }, undefined, step); return first ? r : r.bytes; }, undefined, m.paths, first);
  return {
    // MS2 file of the table (FBMN `.mgf`, SIRIUS `.ms`): the best MS2 of each row is read from the .mzidx of its file (OPFS). Resolves with the text. `tableFile`: CSV or mzTab-M in the polarity of the table and its files (as `flow run`).
    ms2File: ({ table, samples, spec, sha, pol, kind, paths }) => submit(async (slot, load) => { await load("table"); return (await call(slot, { op: "ms2file", table: own(table), samples, spec, sha, pol, kind, paths })).file; }, undefined, paths), tableFile: ({ table, samples, sha, kind, view, paths, manifest, blob }) => submit(async (slot, load) => { await load(/^mztab/.test(kind) ? "import" : "table"); return (await call(slot, { op: "table_file", table: own(table), samples, sha, kind, view: view || "", paths, manifest, blob })).file; }, undefined, paths), tableView: ({ table, samples, params }) => submit(async (slot, load) => { await load("table"); return (await call(slot, { op: "table_view", table: own(table), samples, params })).text; }), tableEntry: ({ path, file, name, made }) => submit(async (slot, load) => { await load("table"); return (await call(slot, { op: "table_entry", paths: file ? [] : [path], file, name, made: made || "" })).text; }, undefined, file ? [] : [path]),
    // XIC of every file, MS1 at the best apex and MS2 of one row (`row_traces/2`), read from the .mzidx in OPFS. Resolves with the text.
    rowTraces: ({ table, samples, id, ppm, paths }) => submit(async (slot, load) => { await load("table"); return (await call(slot, { op: "rowtraces", table: own(table), samples, row: id, ppm, paths })).text; }, undefined, paths), rowTracesSet: ({ table, samples, ids, ppm, paths, job }) => submit(async (slot, load) => { await load("table"); return (await call(slot, { op: "rowtracesset", table: own(table), samples, ids, ppm, paths })).text; }, job, paths),   // `row_traces_set/1` of the rows `ids` ([] = every row), the `.mztraces` of a phone; `job` names it for cancelJob
    rowIsoSpectra: ({ table, samples, ids, paths }) => submit(async (slot, load) => { await load("table"); return (await call(slot, { op: "rowisospectra", table: own(table), samples, ids, paths })).text; }, undefined, paths),   // `{"spectra":[..]}`: the MS1 at the apex of each row ([] = every row) in each file, for `ion fit`
    // Candidate elemental compositions of one feature from its MS1 spectrum (`.wasm` `untargeted`, `formula_id/1`): `mz`, `y` the spectrum, `featureMz` the monoisotopic m/z,
    // `params` the JSON text of the options (ion, z, tol_ppm, elements, nitrogen, rdb_min, max_results). Resolves with the JSON text.
    formulaId({ mz, y, featureMz, params }) {
      return submit(async (slot, load) => {
        await load("untargeted");
        return (await call(slot, { op: "formula_id", mz: Float64Array.from(mz), y: Float64Array.from(y), featureMz, params: params || "" })).text;
      });
    },
    crossPolarity: ({ pos, neg, params }) => submit(async (slot, load) => { await load("table"); return (await call(slot, { op: "cross_polarity", pos: own(pos), neg: own(neg), params: params || "" })).text; }),
    interpBuild: m => submit(async (slot, load) => { await load("interp"); return (await call(slot, { op: "interp_build", ...m, table: own(m.table) })).bytes; }, undefined, m.paths),
    interpRow: m => submit(async (slot, load) => { await load("interp"); return (await call(slot, { op: "table_interp", ...m, table: own(m.table) })).text; }, undefined, m.paths),
    // tp.link in two calls: the proofs, then the interpretation. The second is queued before the first lets the indexes go, so that no other step takes them in between; `step(share)` hears how far the two are
    link: (m, params, step) => new Promise((resolve, reject) => {
      submit(async (slot, load) => { await load("proofs");
        const r = await call(slot, { op: "tp_link_evidence", ...m, table: own(m.table), rules: own(m.rules), contaminants: own(m.contaminants || new Uint8Array(0)), peaks: m.peaks.map(own) }, undefined, (d, t) => step?.(d / t));
        slot.recycle = true; linkInterp({ table: r.table, parent: r.parent, registry: r.registry, polarity: r.polarity, infusion: r.infusion, qc: r.qc, params, paths: m.paths }, (d, t) => step?.(0.89 + 0.11 * d / t), true)
          .then(done => resolve({ table: done.bytes, pairing: r.pairing, products: done.products }), reject);      // 0.89: where `link_pace` puts the interpretation
      }, undefined, m.paths).catch(reject); }),
    tpPost: m => submit(async (slot, load) => { await load(m.kind === "network" ? "table" : "interp"); return (await call(slot, { op: "tp_post", ...m, tp: own(m.tp), table: m.table && own(m.table), rules: m.rules && own(m.rules) })).text; }, undefined, m.paths),
    linkInterp,
    digLr: m => submit(async (slot, load) => { await load("proofs"); await load("finder_lr"); return (await call(slot, { op: "dig_lr", ...m, table: own(m.table), rules: own(m.rules), peaks: m.peaks.map(own) })).text; }, undefined, m.paths),
    ident: (mod, op, m, full, step) => submit(async (slot, load) => { await load(mod); const r = await call(slot, { op, ...Object.fromEntries(Object.entries(m).map(([k, v]) => [k, v instanceof Uint8Array || v instanceof ArrayBuffer ? own(v) : v])) }, undefined, step); return full ? r : r.text; }, undefined, m.paths || m.path),   // flow-web-ident.js: flow_ms2 (`proofs`), flow_formula_ms2, flow_level (`attributio_ms2`), table_match_rows (`table`)
  };
}

export function createFeatPool(opts) {
  const { st, slots, queue, spawn, call, submit, cancelJob, kill, copy, rest, classesText, budget, hold, known, limit } = createCore(opts), weak = new WeakMap();   // weak: .mzfeatf bytes of `detectAll` -> their weak candidates, for `align`
  return {
    // for a page that stores the .mzfeatf and reads it again: `take` gives the weak candidates of the bytes of `detectAll` (or null), `give` puts them beside the bytes read back
    weak: { take: b => { const w = weak.get(b) || null; weak.delete(b); return w; }, give: (b, w) => { weak.set(b, w); } },
    known, notify: (k, p) => (opts.notify || (() => {}))(k, p),
    // L1-L3 of every file, in parallel; `files`: [{ name, path, original }] (path: OPFS path of the .mzidx; `original`: the SHA-256 of the file the index holds a copy of, when it does), `mb` = the budget of this call (else the pool's). Resolves with the .mzfeatf bytes in the order of `files`.
    async detectAll(files, recipe, mb) {
      let done = 0;
      return Promise.all(files.map(f => submit(async (slot, load) => {
        await load("feat");
        const t0 = performance.now();
        const r = await call(slot, { op: "detect", path: f.path, name: f.name, original: f.original || "", recipe, budgetMb: mb || budgetOf(opts), holdMb: hold() }, undefined, detectStep(opts, f));   // `mb` (the high level the user agreed to), else the whole budget of the page, not a share: the Rust estimate of one detection (`trace_stima`) refuses a file it cannot hold
        if (opts.onProgress) opts.onProgress({ phase: "detect", name: f.name, done: ++done, total: files.length, ms: Math.round(performance.now() - t0), memMB: r.mem / 1048576 });
        if (r.weak) weak.set(r.bytes, r.weak); return r.bytes;
      }, f.id, f.path)));
    },
    // The pipeline after mzmine 3.9.0 (admin mode, `.wasm` `untargeted`): the same two steps as `detectAll` and `align`; `params` = JSON string of the recipe {"engine": "untargeted", ...}.
    async detectAllUnt(files, params) {
      let done = 0;
      return Promise.all(files.map(f => submit(async (slot, load) => {
        await load("untargeted");
        const t0 = performance.now();
        const r = await call(slot, { op: "detect_unt", path: f.path, name: f.name, params });
        if (opts.onProgress) opts.onProgress({ phase: "detect", name: f.name, done: ++done, total: files.length, ms: Math.round(performance.now() - t0), memMB: r.mem / 1048576 });
        return r.bytes;
      }, f.id, f.path)));
    },
    alignUnt(stored, paths, params) {
      return submit(async (slot, load) => {
        await load("untargeted");
        const t0 = performance.now();
        const r = await call(slot, { op: "align_unt", files: copy(stored), paths, params, budgetMb: budget() });
        if (opts.onProgress) opts.onProgress({ phase: "align", done: 1, total: 1, ms: Math.round(performance.now() - t0), memMB: r.mem / 1048576 });
        return r.bytes;
      }, undefined, paths);
    },
    // The table of levels of a campaign folder (admin mode, `.wasm` `attributio`): `files` = [{ path, file }] (path relative to the folder, File of the page), `root` = folder name,
    // `kind` = "json" | "csv" | "xlsx". Resolves with { summary (object), bytes (the rendering) }.
    attributioAnnotate(files, root, kind = "json") {
      return submit(async (slot, load) => {
        await load("attributio");
        const r = await call(slot, { op: "attributio_annotate", files: files.map(f => f.file), names: folder(root, files), kind });
        return { summary: JSON.parse(r.summary), bytes: r.bytes };
      });
    },
    // The Banco 2b (admin mode, `.wasm` `attributio_rev`, loaded when the Banco opens): the review of ONE feature of the folder. Resolves with the object of the review (proposal, proofs, checklist, alternatives).
    attributioReview(files, root, pol, id) {
      return submit(async (slot, load) => {
        await load("attributio_rev");
        const r = await call(slot, { op: "attributio_review", files: files.map(f => f.file), names: folder(root, files), pol, feature: id, classes: await classesText() });
        return JSON.parse(new TextDecoder().decode(r.bytes));
      });
    },
    // The decision of the chemist (`decision` = JSON text of the Banco) added to the decisions of the folder. Resolves with { summary: { path, added, replaced, unchanged }, text } (the whole decisions file).
    attributioDecision(files, root, decision) {
      return submit(async (slot, load) => {
        await load("attributio_rev");
        const r = await call(slot, { op: "attributio_decision", files: files.map(f => f.file), names: folder(root, files), decision });
        return { summary: JSON.parse(r.summary), text: new TextDecoder().decode(r.bytes) };
      });
    },
    ...exportOps(submit, call),
    ...previewOps(submit, call, opts, hold),
    ...proofOps(submit, call, copy, opts, budget),
    ...rowOps(submit, call),
    ...alignOps({ submit, call, copy, budget, weak, opts, helpers: () => (st.together ? limit - 1 : 0) }),
    // both phases in a row (hypotheses worker, then proofs worker). Resolves with { table, tried, found, registry, msHypotheses }.
    async proofs({ table, stored, paths, rules, parent, parentRt, minutes, parentMz, recipe }) {
      const h = await this.hypotheses({ stored, paths, rules, parent, parentRt, recipe });
      const e = await this.evidence({ table, state: h.state, minutes, parentMz, parentRt, recipe });
      return { table: e.table, tried: h.tried, found: h.found, registry: h.registry, msHypotheses: h.ms };
    },
    op: (which, msg) => submit(async (slot, load) => { await load(which); return call(slot, { ...msg, which }); }, undefined, msg.paths || msg.path),   // one call of the .wasm `which` in a worker of the pool (the cache of the detections)
    // the archive worker (the only one that writes OPFS): path = "mzlab/feat/<name>"
    fs: {
      async _call(msg, transfer) {
        if (!st.archive || st.archive.dead) st.archive = spawn();
        try { return await call(st.archive, msg, transfer); } finally { rest(); }
      },
      write(path, bytes) { return this._call({ op: "fs.write", path, bytes }, [bytes.buffer]); },
      async read(path) { return (await this._call({ op: "fs.read", path })).bytes; },
      async exists(path) { return (await this.size(path)) >= 0; }, async size(path) { return (await this._call({ op: "fs.stat", path })).size; },   // size: bytes, -1 when the file is not there (nothing is read)
      remove(path) { return this._call({ op: "fs.remove", path }); },
      trim(dir, cap) { return this._call({ op: "fs.trim", dir, cap }); },   // keeps the newest files of the folder within `cap` bytes (0 empties it): { freed }
    },
    cancel() {                                  // everything stops: running jobs are lost with their workers, the queued ones are rejected
      st.cancelled = true;
      for (const j of queue.splice(0)) j.reject(fail("tpmine.feat.cancelled"));
      for (const s of [...slots]) { s.lost("cancelled"); kill(s); }
      if (st.archive) { try { st.archive.w.terminate(); } catch (_) { /* gone */ } st.archive = null; }
    },
    resume() { st.cancelled = false; },
    cancelJob, get onJob() { return opts.onJob; }, set onJob(f) { opts.onJob = f; },
    free() { if (!queue.length) for (const s of [...slots]) if (!s.busy) kill(s); },      // closes the workers with nothing to do before the idle time: a .wasm keeps the memory of its largest job
    setBudget(mb) { const was = opts.budgetMb; opts.budgetMb = mb; return was; },
    get onProgress() { return opts.onProgress; },
    set onProgress(f) { opts.onProgress = f; },
    get workers() { return slots.size; },
    // for the tests: the worker that is working dies as a crashed tab would
    _killBusy() { let n = 0; for (const s of slots) if (s.busy) { n++; s.lost("killed"); try { s.w.terminate(); } catch (_) { /* gone */ } } return n; },
    _die() { return submit(async (slot, load) => { await load("feat"); await call(slot, { op: "die" }); }); },
  };
}

// ---------------------------------------------------------------- worker side
const mods = {}, mems = {}, known = knownHere(() => Object.values(mods));                              // { feat, proofs, untargeted, ... }: the wasm-bindgen modules
let hypo = null, scratch = new Uint8Array(1 << 16); const blobReader = blobs => { const rd = new FileReaderSync(); return (k, off, len) => new Uint8Array(rd.readAsArrayBuffer(blobs[k].slice(off, off + len))); };   // read(k, offset, length) over Blobs that stay where they are: whole-file Flow steps read their mzML by blocks after the estimate (no copy in JS or in the .wasm)   // Hypotheses of the last run_hypotheses (kept in the memory of this worker for evidence); buffer reused by the reads of the .mzidx
async function dirOf(parts, create) {
  let d = await navigator.storage.getDirectory(); for (const p of parts) d = await d.getDirectoryHandle(p, { create }); return d;
}
// Reserve the set atomically and open it in order. Keep the original file numbers for WASM.
const indexPath = path => path.split("/").filter(Boolean).join("/");
const indexPaths = paths => [...new Set((Array.isArray(paths) ? paths : [paths]).filter(Boolean).map(indexPath))].sort();
async function openSync(path) {
  const parts = path.split("/").filter(Boolean), name = parts.pop(), fh = await (await dirOf(parts, false)).getFileHandle(name);
  let shared = true;
  for (let i = 0; ; i++) {   // a handle of a worker that has just died, or the Data tab's read lease (parked after 2 s idle, re-armed once: up to ~4 s), is released later; WebKit calls a taken file InvalidStateError
    try { const h = await (shared ? (/** @type {FileSystemFileHandle & {createSyncAccessHandle(options: {mode: "read-only"}): Promise<FileSystemSyncAccessHandle>}} */ (fh)).createSyncAccessHandle({ mode: "read-only" }) : fh.createSyncAccessHandle()); return { h, size: h.getSize() }; }
    catch (e) { if (shared && /^(TypeError|NotSupportedError)$/.test(e.name)) { shared = false; continue; }
      if (i >= 120 || !/^(NoModificationAllowed|InvalidState)Error$/.test(e.name)) throw e; await new Promise(r => setTimeout(r, 50)); }
  }
}
// `told(k, n)`: file `k` of `n` is read for the first time, for the steps that go through the files once
async function openAll(paths, told) {
  const handles = new Map();
  try { for (const path of indexPaths(paths)) handles.set(path, await openSync(path)); }
  catch (e) { for (const x of handles.values()) x.h.close(); throw e; }
  const hs = paths.map(path => handles.get(indexPath(path)));
  let last = -1; const read = (k, off, len) => { if (told && k > last) told(last = k, paths.length);
    if (scratch.length < len) scratch = new Uint8Array(Math.max(len, scratch.length * 2));
    const out = scratch.subarray(0, len);
    if (hs[k].h.read(out, { at: off }) !== len) throw new Error("error.io");
    return out;
  };
  return { read, h: hs[0]?.h, sizes: Float64Array.from(hs, x => x.size), close: () => { for (const x of handles.values()) { try { x.h.close(); } catch (_) { /* closed */ } } } };
}
// Cache an index for repeated passes when it fits the budget and memory.
async function openHeld(path, holdMb) {
  const f = await openAll([path]), size = f.sizes[0];
  let held = /** @type {Uint8Array | null} */ (null), plain = size > (holdMb || 0) * 1048576;
  const read = (k, off, len) => {
    if (!held && !plain) {
      try { const b = new Uint8Array(size); if (f.h.read(b, { at: 0 }) === size) held = b; } catch { /* no memory for the copy */ }
      plain = !held;
    }
    if (!held || off + len > size) return f.read(k, off, len);         // out of the file: the same error as without the copy
    return held.subarray(off, off + len);
  };
  return { ...f, read, close: () => { held = null; f.close(); } };
}
async function writeFile(path, bytes) {
  const parts = path.split("/").filter(Boolean), name = parts.pop();
  await writeWhole(await dirOf(parts, true), name, bytes);
}
const hex = buf => [...new Uint8Array(buf)].map(b => b.toString(16).padStart(2, "0")).join("");
async function init(m) {
  if (mods[m.which]) return;
  const bytes = await (await fetch(m.wasmUrl)).arrayBuffer();
  if (m.sha256 && hex(await crypto.subtle.digest("SHA-256", bytes)) !== m.sha256) throw Object.assign(new Error("error.featWasmHash"), { key: "error.featWasmHash" });
  const mod = await import(m.jsUrl);
  const ex = await mod.default({ module_or_path: bytes });
  mods[m.which] = mod; mems[m.which] = ex.memory;
}
function weakOf(f, recipe) { const o = memSink(); try { mods.feat.detect_weak_file_to(f.read, f.sizes[0], recipe, o.write); return o.bytes(); } catch (e) { if (e instanceof WebAssembly.RuntimeError) throw e; return null; } }   // the weak candidates of the file just detected, as the app's `.weak`: the alignment does not detect it again (without them it does, the same bytes)
const reply = (id, r, transfer) => self.postMessage({ id, ok: true, ...r }, transfer || []), u8 = b => (b instanceof Uint8Array ? b : new Uint8Array(b)), arrays = list => list.map(u8);
const tell = m => (d, t) => self.postMessage({ id: m.id, progress: [d, t] });
const OPS = {
  async init(m) { await init(m); const x = mods[m.which]; return { version: x.version?.(), crate: x.crate_version?.() }; },
  async alias(m) { mods[m.which] = mods[m.of]; mems[m.which] = mems[m.of]; return {}; },
  async detect(m) {
    const f = await openHeld(m.path, m.holdMb), out = memSink();
    try { mods.feat.detect_file_to(f.read, f.sizes[0], m.name, m.recipe, out.write, (d, t) => self.postMessage({ id: m.id, progress: [d, t] }), m.budgetMb || 0, m.original || ""); return { bytes: out.bytes(), weak: weakOf(f, m.recipe) }; } finally { f.close(); }   // the .wasm calls back at most once per 1 %; the pool hands `progress` to the step of the call
  },
  async interp_build(m) { const f = await openAll(m.paths), t = u8(m.table), out = memSink(); try { mods.interp.interp_build((_, off, len) => t.subarray(off, off + len), t.length, m.parent, m.registry, m.polarity, f.read, f.sizes, m.infusion, m.qc || [], out.write); } finally { f.close(); } return { bytes: out.bytes() }; },
  async tp_link_evidence(m) { const f = await openAll(m.paths); try { const r = mods.proofs.tp_link_evidence(m.rules, m.parent, m.structure, m.hypotheses, u8(m.table), m.samples, m.recipe, m.polarity, m.minScore ?? NaN, m.parentRt ?? NaN, m.massUnc ?? NaN, m.contaminants || new Uint8Array(0), m.budgetMb || 0, arrays(m.peaks), f.read, f.sizes, tell(m)), o = { table: r.table(), registry: r.registry(), parent: r.parent(), polarity: r.polarity(), infusion: r.infusion(), qc: r.qc(), pairing: r.pairing() }; r.free(); return o; } finally { f.close(); } },
  async tp_link_interp(m) { const f = await openAll(m.paths, m.infusion?.length || m.qc?.length ? undefined : tell(m)), out = memSink(); try { const products = mods.interp.tp_link_interp(u8(m.table), m.parent, m.registry, m.polarity, m.params, f.read, f.sizes, m.infusion, m.qc || [], out.write); return { bytes: out.bytes(), products }; } finally { f.close(); } },
  async table_interp(m) { const t = u8(m.table); return { text: mods.interp.table_interp((_, off, len) => t.subarray(off, off + len), t.length, m.id) }; },
  async tp_post(m) { const t = u8(m.tp), i = mods.interp; return { text: m.kind === "filter" ? i.tp_refilter(t, m.hypotheses, m.params) : m.kind === "review" ? i.tp_review(t, m.decisions) : m.kind === "position" ? i.tp_position(t, m.smiles, m.formula, m.params) : mods.table.rete_build((_, off, len) => u8(m.table).subarray(off, off + len), m.table.byteLength, (_, off, len) => t.subarray(off, off + len), t.length, m.samples, u8(m.rules), m.ppm, m.minFragments) }; },
  async detect_unt(m) {
    const f = await openAll([m.path]), out = memSink();
    try { mods.untargeted.detect_untargeted_to(f.read, f.sizes[0], m.name, m.params, out.write); return { bytes: out.bytes() }; } finally { f.close(); }
  },
  async formula_id(m) { return { text: mods.untargeted.untargeted_formula_id(m.mz, m.y, m.featureMz, m.params) }; },
  async align_unt(m) {
    const f = await openAll(m.paths), out = memSink();
    try { mods.untargeted.align_untargeted_to(arrays(m.files), f.read, f.sizes, m.params, out.write, m.budgetMb || 0); return { bytes: out.bytes() }; } finally { f.close(); }
  },
  // the table of levels of a campaign folder (admin mode, `.wasm` `attributio`): `files` are the File objects of the folder, read in slices (FileReaderSync); `kind` json | csv | xlsx
  async attributio_annotate(m) {
    const out = memSink(), rd = new FileReaderSync();
    const read = (k, off, len) => new Uint8Array(rd.readAsArrayBuffer(m.files[k].slice(off, off + len)));
    const summary = mods.attributio[{ csv: "table_csv", xlsx: "table_xlsx_rows" }[m.kind] || "annotate_to"](read, m.names, out.write);
    return { summary, bytes: out.bytes() };
  },
  async preview(m) {
    const f = await openHeld(m.path, m.holdMb);
    try { return { json: mods.feat.preview_file(f.read, f.sizes[0], m.recipe || "") }; } finally { f.close(); }
  },
  async family(m) { const f = await openAll([m.path]); try { return { json: mods.feat.family_record(f.read, f.sizes[0], m.name, m.recipe || "") }; } finally { f.close(); } },
  async hypotheses(m) {
    if (hypo) { hypo.free(); hypo = null; }
    const f = await openAll(m.paths);
    try {
      hypo = mods.proofs.run_hypotheses(arrays(m.files), f.read, f.sizes, m.rules, m.structure || "", m.parent, m.parentRt == null ? NaN : m.parentRt, m.recipe);
      return { tried: hypo.tried(), found: hypo.found(), registry: hypo.registry_json(), state: hypo.state() };
    } finally { f.close(); }
  },
  async evidence(m) {
    if (!m.state) throw Object.assign(new Error("error.featNoHypotheses"), { key: "error.featNoHypotheses" });
    if (hypo) hypo.free();
    hypo = mods.proofs.load_hypotheses(u8(m.state));
    const nan = v => (v == null ? NaN : v), table = u8(m.table), out = memSink();
    mods.proofs.build_evidence_to((_, off, len) => table.subarray(off, off + len), table.length, hypo, Float64Array.from(m.minutes, nan), nan(m.parentMz), nan(m.parentRt), m.recipe, out.write, m.budgetMb || 0, m.samples || undefined);
    return { bytes: out.bytes() };
  },
  async ms2file(m) {
    const f = await openAll(m.paths), t = u8(m.table);
    try { return await exportTo("export-" + m.kind + ".tmp", w => mods.table.export_ms2((_, off, len) => t.subarray(off, off + len), t.length, m.samples, m.spec, m.sha, m.pol, m.kind, f.read, f.sizes, w)); } finally { f.close(); }
  },
  async cross_polarity(m) { const p = u8(m.pos), n = u8(m.neg); return { text: mods.table.cross_polarity((_, off, len) => p.subarray(off, off + len), p.length, (_, off, len) => n.subarray(off, off + len), n.length, m.params) }; }, async table_file(m) { const f = await openAll(m.paths), t = u8(m.table); try { return await exportTo("export-" + m.kind + ".tmp", w => /^mztab/.test(m.kind) ? mods.import.export_mztab_evidence(t, m.samples, m.sha, m.kind, m.view || "", f.read, f.sizes, m.manifest || "[]", m.blob || new Uint8Array(), w) : mods.table.export_table_auto((_, off, len) => t.subarray(off, off + len), t.length, m.samples, m.sha, m.kind, m.view || "", f.read, f.sizes, w)); } finally { f.close(); } }, async table_view(m) { const t = u8(m.table); return { text: mods.table.table_view_auto((_, off, len) => t.subarray(off, off + len), t.length, m.samples, m.params) }; }, async table_view_warnings(m) { return { text: mods.table.table_view_warnings(m.text) }; },
  async rowtracesset(m) { const f = await openAll(m.paths), t = u8(m.table); try { return { text: mods.table.table_row_traces_set((_, off, len) => t.subarray(off, off + len), t.length, m.samples, Uint32Array.from(m.ids), f.read, f.sizes, m.ppm) }; } finally { f.close(); } }, async rowtraces(m) { const f = await openAll(m.paths), t = u8(m.table); try { return { text: mods.table.table_row_traces((_, off, len) => t.subarray(off, off + len), t.length, m.samples, m.row, f.read, f.sizes, m.ppm) }; } finally { f.close(); } }, async table_entry(m) { if (m.file) { const rd = new FileReaderSync(); return { text: mods.table.table_entry((_, off, len) => new Uint8Array(rd.readAsArrayBuffer(m.file.slice(off, off + len))), m.file.size, m.name, m.made) }; } const f = await openAll(m.paths); try { return { text: mods.table.table_entry(f.read, f.sizes[0], m.name, m.made) }; } finally { f.close(); } }, async rowisospectra(m) { const f = await openAll(m.paths), t = u8(m.table); try { return { text: mods.table.table_row_iso_spectra((_, off, len) => t.subarray(off, off + len), t.length, m.samples, Uint32Array.from(m.ids), f.read, f.sizes) }; } finally { f.close(); } },
  async "fs.write"(m) { await writeFile(m.path, m.bytes); return {}; },
  async "fs.read"(m) {
    const { h, size } = await openSync(m.path);
    try { const b = new Uint8Array(size); h.read(b, { at: 0 }); return { bytes: b }; } finally { h.close(); }
  },
  async "fs.stat"(m) { try { const { h, size } = await openSync(m.path); h.close(); return { size }; } catch (_) { return { size: -1 }; } },
  async "fs.remove"(m) {
    const parts = m.path.split("/").filter(Boolean), name = parts.pop();
    try { await (await dirOf(parts, false)).removeEntry(name); } catch (_) { /* not there */ }
    return {};
  },
  async die() { throw new WebAssembly.RuntimeError("unreachable"); } };       // for the tests: a trap of the .wasm
OPS.flow_tp_hypotheses = async m => ({ text: mods.molkit.tp_hypotheses(m.input) });   // the tp-hypotheses/1 of the products tp.link told
OPS.flow_suspects = async m => ({ bytes: mods.interp.flow_suspects(m.params, u8(m.hypotheses)) }); OPS.flow_kinetic_block = async m => ({ bytes: mods.flowtab.flow_kinetic_block(m.params, m.name, u8(m.table), u8(m.samples), m.falls) }); OPS.flow_table_with_kin = async m => ({ bytes: mods.flowtab.flow_table_with_kin(u8(m.table), u8(m.kin)) });   Object.assign(OPS, { flow_quant_targets_pass: async m => { const f = await openAll([m.path]); try { return { bytes: mods.flowtab.flow_quant_targets_pass(f.read, f.sizes[0], m.k, m.names, u8(m.targets), m.params, m.workers) }; } finally { f.close(); } }, flow_quant_targets: async m => { const r = mods.flowtab.flow_quant_targets(arrays(m.passes), m.names, u8(m.targets), m.params); try { return { text: r.csv(), log: r.log(), warnings: JSON.parse(r.warnings()), hints: JSON.parse(r.hints()) }; } finally { r.free(); } }, flow_quant: async m => ({ text: mods.flowcal.flow_quant(m.params, u8(m.table), u8(m.curves), u8(m.samples)) }), flow_curve: async m => ({ text: mods.flowcal.flow_curve(m.params, u8(m.responses), u8(m.standards)) }), flow_kinetics_needed: async m => ({ points: mods.flowcal.flow_kinetics_needed(m.params, u8(m.areas), u8(m.samples), u8(m.uv)) }), flow_kinetics_fit: async m => ({ text: mods.flowcal.flow_kinetics_fit(m.params, m.share, tell(m)) }), flow_kinetics: async m => ({ text: mods.flowcal.flow_kinetics(m.params, u8(m.areas), u8(m.samples), u8(m.uv), m.shares) }), flow_competition: async m => ({ text: mods.flowcal.flow_competition(m.params, u8(m.runs), u8(m.areas)) }), flow_uv_peaks: async m => ({ text: mods.flowtab.flow_uv_peaks(m.params, m.manifest, blobReader(m.blobs), m.budgetMb || 0) }), flow_transitions: async m => ({ text: mods.flowtab.flow_transitions(m.params, m.table, m.manifest, blobReader(m.blobs), m.budgetMb || 0) }), flow_export_annot: async m => ({ text: mods.flowtab.flow_export_annot(m.params, u8(m.table), m.manifest, u8(m.blob)) }), flow_fbmn: async m => ({ text: mods.flowtab.flow_fbmn(u8(m.table), u8(m.mgf), u8(m.groups || 0)) }), flow_semi: async m => ({ text: mods.flowtab.flow_semi(u8(m.table), u8(m.standards), m.params || "") }), flow_runorder: async m => ({ text: mods.flowtab.flow_runorder(m.params, u8(m.samples), u8(m.design)) }), flow_methods: async m => ({ text: mods.flowtab.flow_methods(m.params, u8(m.run)) }), flow_methods_facts: async m => ({ text: mods.flowtab.flow_methods_facts(u8(m.run), u8(m.samples)) }), flow_methods_check: async m => ({ text: mods.flowtab.flow_methods_check(u8(m.run), u8(m.samples), m.written) }), flow_inclusion: async m => ({ text: mods.interp.flow_inclusion(m.params, u8(m.products), u8(m.table || 0), u8(m.samples || 0)) }), flow_union_flag: async m => ({ text: mods.interp.flow_union_flag(m.params, m.csv, u8(m.table), u8(m.samples)) }), flow_plausible: async m => ({ text: mods.flowtab.flow_plausible(m.params, u8(m.table)) }), flow_drift: async m => ({ text: mods.flowtab.flow_drift(m.params, u8(m.table), u8(m.samples), u8(m.design)) }), flow_group: async m => { const r = mods.flowtab.flow_group(m.params, u8(m.table), m.budgetMb || 0); try { return { text: r.take_text(), warnings: JSON.parse(r.warnings()) }; } finally { r.free(); } }, flow_table_of_view: async m => { const t = u8(m.table); return { bytes: mods.table.flow_table_of_view((_, off, len) => t.subarray(off, off + len), t.length, m.view) }; }, flow_stats: async m => ({ text: mods.flowtab.flow_stats(m.params, u8(m.table), u8(m.samples), u8(m.design)) }), flow_pca: async m => ({ text: mods.flowtab.flow_pca(m.params, u8(m.table), u8(m.samples)) }), flow_kmd: async m => ({ text: mods.flowtab.flow_kmd(m.params, u8(m.table)) }), flow_halogen: async m => ({ text: mods.flowtab.flow_halogen(m.params, u8(m.table)) }), flow_background: async m => ({ text: mods.flowtab.flow_background(m.params, u8(m.table), u8(m.samples), u8(m.lists), u8(m.hits), u8(m.keys), u8(m.levels), u8(m.spectra)) }), flow_stats_warnings: async m => ({ text: mods.flowtab.flow_stats_warnings(m.text) }), flow_compare: async m => ({ text: mods.flowtab.flow_compare(m.params, m.name, u8(m.table), u8(m.samples)) }), flow_trend: async m => ({ text: mods.flowtab.flow_trend(m.params, m.name, u8(m.table), u8(m.samples), u8(m.levels)) }), flow_kinetic_class: async m => ({ text: mods.flowtab.flow_kinetic_class(m.params, m.name, u8(m.table), u8(m.samples), m.falls) }), flow_kinetic_needed: async m => ({ points: mods.flowtab.flow_kinetic_needed(m.params, m.name, u8(m.table), u8(m.samples)) }), flow_kinetic_falls: async m => ({ falls: mods.flowtab.flow_kinetic_falls(m.share, tell(m)) }), flow_tp_pillars: async m => ({ text: mods.flowtab.flow_tp_pillars(m.params, m.name, u8(m.tp), u8(m.samples), u8(m.rules)) }), flow_tp_chains: async m => ({ text: mods.flowtab.flow_tp_chains(m.params, u8(m.hypotheses), u8(m.union), u8(m.areas)) }), flow_tp_scheme: async m => ({ text: mods.flowtab.flow_tp_scheme(m.params, u8(m.tp), u8(m.network), u8(m.levels), u8(m.rules), u8(m.structure)) }), flow_render: async m => ({ text: mods.interp.flow_render(u8(m.sites), u8(m.parent)) }), flow_reactivity: async m => ({ text: mods.chem.flow_reactivity(m.params, u8(m.parent)) }), flow_figure: async m => ({ text: mods.msngrafo.flow_figure(m.params, u8(m.graph)) }), flow_moiety: async m => ({ text: mods.molkit.flow_moiety(m.params, u8(m.candidates)) }), flow_tp_evidence: async m => ({ text: mods.molkit.flow_tp_evidence(u8(m.tp)) }), flow_estimate: async m => { const f = await openAll([m.path]); try { return { text: mods.feat.flow_estimate(f.read, f.sizes[0], m.name, m.params) }; } finally { f.close(); } }, flow_insilico_pieces: async m => ({ text: mods.attributio_ms2.flow_insilico_pieces(m.params, m.name, u8(m.mgf), u8(m.catalogue)) }), flow_insilico: async m => ({ text: mods.attributio_ms2.flow_insilico(m.algorithm, m.params, m.name, u8(m.mgf), u8(m.suspects), file => { const b = m.pieces && m.pieces[file]; if (!b) throw new Error(file); return new Uint8Array(b); }) }), series_estimates: async m => { const f = await openAll(m.paths); try { return { text: mods.proofs.series_estimates(m.written, f.read, f.sizes) }; } finally { f.close(); } }, series_facets: async m => { const f = await openAll(m.paths); try { return { text: mods.proofs.series_estimates(["?facets"], f.read, f.sizes) }; } finally { f.close(); } }, flow_ms1_rows: async m => ({ text: mods.formula.flow_ms1_rows(m.params, u8(m.features), m.names, m.index, blobReader([m.mzml]), m.mzml.size, m.budgetMb || 0) }), flow_ms1_join: async m => ({ text: mods.formula.flow_ms1_join(m.rows) }), flow_screen_suspects: async m => ({ text: mods.attributio_ms2.flow_screen_suspects(m.params, u8(m.table), m.names, u8(m.lists), u8(m.mgf || 0), u8(m.formulas || 0), u8(m.samples || 0)) }), flow_ms2: async m => ({ text: mods.proofs.flow_ms2(m.params, m.name, blobReader([m.mzml]), m.mzml.size, m.features ? u8(m.features) : undefined, m.budgetMb || 0) }), flow_formula_ms2: async m => ({ text: mods.attributio_ms2.flow_formula_ms2(m.alg, m.params, m.name, u8(m.mgf), u8(m.formulas)) }), flow_rtpredict: async m => ({ text: mods.attributio_ms2.flow_rtpredict(m.params, m.algorithm, u8(m.candidates), u8(m.standards), u8(m.queries)) }), flow_level: async m => ({ text: mods.attributio_ms2.flow_level(m.params, u8(m.hits), u8(m.screen), u8(m.formulas), u8(m.standards), u8(m.spectra)) }), flow_regulatory: async m => ({ text: mods.attributio_ms2.flow_regulatory(m.params, u8(m.annot), u8(m.package), m.importedNames || "[]", u8(m.imported || 0), u8(m.table || 0), u8(m.samples || 0)) }), table_match_rows: async m => { const f = await openAll(m.paths), t = u8(m.table); try { return { text: mods.table.table_match_rows((_, off, len) => t.subarray(off, off + len), t.length, m.samples, m.params, m.sha, f.read, f.sizes) }; } finally { f.close(); } }, mass_accuracy: async m => { const f = await openAll(m.paths), t = m.table ? u8(m.table) : null, u = x => new Uint8Array(x || 0); try { const r = mods.proofs.mass_accuracy(f.read, f.sizes, m.names, u(m.samples), u(m.contaminants), u(m.csv), (_, off, len) => (t ? t.subarray(off, off + len) : u()), t ? t.length : 0, m.params); try { return { text: r.json(), bytes: r.has_table() ? r.table() : null }; } finally { r.free(); } } finally { f.close(); } }, ms2_link: async m => { const f = await openAll(m.paths); try { return { text: mods.proofs.ms2_link(f.read, f.sizes, m.names, u8(m.table), u8(m.decisions || 0), m.params) }; } finally { f.close(); } }, flow_row_noise: async m => { const f = await openAll(m.paths); try { return { text: mods.proofs.flow_row_noise(m.kind, m.params, m.name, u8(m.table), u8(m.samples), m.names, f.read, f.sizes) }; } finally { f.close(); } }, ms2_decide: async m => ({ text: mods.proofs.ms2_decide(u8(m.before || 0), m.decision) }), estimate_opt_plan: async m => ({ text: mods.feat.estimate_opt_plan(m.names, m.n, m.estimate || "") }), estimate_opt_parts: async m => ({ text: mods.feat.estimate_opt_parts(u8(m.table), m.roles) }), estimate_opt_render: async m => ({ text: mods.feat.estimate_opt_render(m.plan, m.parts, m.weights || "", !!m.stopped) }) });   // ms2_link: features.ms2_link (flow-web-ms2links.js), { text: ms2links/1 }; ms2_decide: one manual decision (flow-views-ms2links.js), { text: the decisions file }; estimate_opt_*: «Variants» of the map feature table (mappa-tabella-varianti.js), estimate-opt plan, parts, answer; mass_accuracy: qc.mass_accuracy (flow-web-qc.js), { text: massacc/1, bytes: the table with its m/z corrected | null }; screen.suspects and annot.regulatory (flow-web-suspects.js): { text: screen/1 | annot/1 }; series_estimates: tp.generate (flow-web-tp.js), the polarity and unit mass the indexes decide; series_facets: the check of the Flow page (flow-page.js), the facets of the files (series_estimates asked for «?facets»)   // table.kinetic_class with `columns` on: the class block, then the table with its columns (flow-web-stat.js)
OPS.flow_series_csv = async m => ({ text: mods.flowtab.flow_series_csv(u8(m.table), !!m.aligned, m.pols || "", m.k || 0) });   OPS.flow_table_polarity = async m => ({ text: String(mods.flowtab.flow_table_polarity(u8(m.table))) });   OPS.flow_union_log = async m => ({ text: mods.flowtab.flow_union_log(m.doc, m.names, m.pols) });   OPS.flow_pair = async m => ({ text: mods.flowtab.flow_pair(m.params, m.posName, u8(m.pos), m.negName, u8(m.neg)) });   OPS.flow_companions = async m => { const r = mods.flowtab.flow_companions(m.params, u8(m.table)); try { return { text: r.take_text(), warnings: JSON.parse(r.warnings()) }; } finally { r.free(); } };   OPS.dig_lr = async m => { const f = await openAll(m.paths); try { const p = mods.proofs.tp_dig_inputs(m.rules, m.parent, m.structure, m.samples, m.names, m.recipe, arrays(m.peaks), f.read, f.sizes); try { const d = mods.finder_lr.finder_lr_dig(p.files(), p.who(), m.settings, u8(m.table), p.registry(), f.read, f.sizes); try { return { text: d.summary("{}") + "\n" }; } finally { d.free(); } } finally { p.free(); } } finally { f.close(); } };   // tp.dig_lr: the hypotheses searched in the stored peaks (proofs) and the Dig of the series (finder_lr)
OPS.flow_package = async m => ({ bytes: mods.flowtab.flow_package(m.what, m.params, u8(m.body)) }); OPS.flow_conditions = async m => ({ text: mods.flowtab.flow_conditions(m.params, m.name, u8(m.table), u8(m.samples)) }); OPS.flow_conditions_csv = async m => ({ text: mods.flowtab.flow_conditions_csv(m.report) }); OPS.flow_covariate = async m => ({ text: mods.flowtab.flow_covariate(m.params, m.name, u8(m.table), u8(m.samples)) }); OPS.flow_covariate_sheet = async m => ({ text: mods.flowtab.flow_covariate_sheet(m.report) }); OPS.flow_removal = async m => ({ text: mods.flowtab.flow_removal(m.params, m.name, u8(m.table), u8(m.samples)) }); OPS.flow_removal_sheet = async m => ({ text: mods.flowtab.flow_removal_sheet(m.report) });
OPS.flow_why = async m => { const t = u8(m.table), idx = [], dets = (m.dets || []).map(d => d && u8(d)); for (const path of m.paths) idx.push(path ? await openSync(indexPath(path)).catch(() => null) : null); const read = (k, off, len) => { const out = new Uint8Array(len); if (idx[k].h.read(out, { at: off }) !== len) throw new Error("error.io"); return out; }; try { return { text: mods.feat.flow_why(t, m.samples, m.request, read, Float64Array.from(idx, x => x ? x.size : 0), (k, off, len) => dets[k].subarray(off, off + len), Float64Array.from(dets, d => d ? d.length : 0)) }; } finally { for (const x of idx) { try { x?.h.close(); } catch (_) { /* closed */ } } } }; OPS.flow_mrm = async m => { const r = mods.flowtab.flow_mrm(m.params, m.manifest, blobReader(m.blobs), m.budgetMb || 0); try { return { bytes: r.take_bytes(), warnings: JSON.parse(r.warnings()) }; } finally { r.free(); } };   // features.mrm (flow-web-transitions.js)
OPS.flow_formula_classes = async m => ({ text: mods.formula.flow_formula_classes(m.params, u8(m.table), u8(m.formulas)) });   OPS.flow_formula_classes_xlsx = async m => { const out = memSink(); mods.formula.flow_formula_classes_xlsx(m.params, u8(m.table), u8(m.formulas), out.write); return { bytes: out.bytes() }; };   // formula.classes (flow-web-ident.js): the two CSV tables, the workbook
// the sink of a step of the .wasm: write(offset, bytes) into one growing buffer (JavaScript memory, not the 256 MB of the .wasm); the step answers { bytes, sha256 }
// an export .wasm writes pieces at offset to a file of its own in mzlab/out (never a whole text); the page gets the File
async function exportTo(kind, run) { const dir = await dirOf(["mzlab", "out"], true), name = await ownName(dir, kind), summary = await writeNew(dir, name, run); return { file: await (await dir.getFileHandle(name)).getFile(), summary }; }
function memSink() {
  let buf = new Uint8Array(1 << 20), n = 0;
  return {
    write: (off, b) => {
      if (off + b.length > buf.length) { const g = new Uint8Array(Math.max(off + b.length, buf.length * 2)); g.set(buf.subarray(0, n)); buf = g; }
      buf.set(b, off); n = Math.max(n, off + b.length);
    }, bytes: () => buf.slice(0, n),
  };
}
// JSON { error_key, params } of the .wasm, or a JavaScript error
function describe(e) {
  if (e && e.name === "QuotaExceededError") e = noSpace();      // a full disk can also refuse the folder or the move of a file (outside writeNew)
  const text = String(e && e.message || e);
  try { const j = JSON.parse(typeof e === "string" ? e : text); if (j && j.error_key) return { key: j.error_key === "error.memoryBudget" ? "error.featMemory" : j.error_key, params: j.params || {}, text }; } catch (_) { /* not JSON */ }
  return { key: (e && e.key) || (e instanceof WebAssembly.RuntimeError ? "error.featWorker" : "error.featFailed"), params: (e && e.params) || {}, text };
}
// the Banco 2b (`.wasm` `attributio_rev`): the review of one feature, and the decisions file after a decision
Object.assign(OPS, alignHandlers({ mods, openAll, memSink, u8 }), {
  async file_key(m) { const f = await openAll([m.path]), w = mods[m.which]; try { return { text: (m.which === "untargeted" ? w.file_key_untargeted : w.file_key)(f.read, f.sizes[0], m.name, m.recipe) }; } finally { f.close(); } },
  async check_stored(m) { return { text: mods[m.which].check_stored(u8(m.bytes), m.key) }; },
  async "fs.trim"(m) { const dir = await dirOf(m.dir.split("/").filter(Boolean), true), all = []; let freed = 0;
    for await (const [n, h] of /** @type {any} */ (dir).entries()) if (h.kind === "file") all.push({ n, f: await h.getFile() });
    let size = all.reduce((a, x) => a + x.f.size, 0); for (const x of all.sort((a, b) => a.f.lastModified - b.f.lastModified)) if (size > m.cap) { await dir.removeEntry(x.n); size -= x.f.size; freed += x.f.size; } return { freed }; },
  attributio_review: m => viaFiles(m, (read, write) => mods.attributio_rev.review_to(read, m.names, m.feature, m.pol, m.classes || "", write)),
  attributio_export: m => viaFiles(m, (read, write) => mods[m.which].export_to(read, m.names, m.kind, write)),
  attributio_ms2: m => viaFiles(m, (read, write) => mods.attributio_ms2.ms2_to(read, m.names, m.request, write)),
  async attributio_decision(m) {
    const out = memSink(), rd = new FileReaderSync();
    const read = (k, off, len) => new Uint8Array(rd.readAsArrayBuffer(m.files[k].slice(off, off + len)));
    const summary = mods.attributio_rev.decision_to(read, m.names, m.decision, out.write);
    return { summary, bytes: out.bytes() };
  },
});
if (IN_WORKER) self.onmessage = async ev => {
  const m = ev.data;
  try {
    const r = await known.around(m.known, () => OPS[m.op](m));
    const each = [...new Set(Object.values(mems))].map(x => x.buffer.byteLength); r.mem = Math.max(0, ...each); r.held = each.reduce((a, b) => a + b, 0);   // linear memory of the .wasm (it only grows): the peak of one, and what this worker keeps
    const transfer = [r.bytes, r.weak].filter(b => b && b.buffer instanceof ArrayBuffer).map(b => b.buffer);
    reply(m.id, r, transfer);
  } catch (e) {
    const trap = e instanceof WebAssembly.RuntimeError;      // a trap (or an abort for lack of memory) leaves the .wasm unusable: the supervisor replaces this worker
    self.postMessage({ id: m.id, error: describe(e), fatal: trap });
  }
};
