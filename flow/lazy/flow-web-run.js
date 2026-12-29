// @ts-check
// Flow (administrator mode): the «This browser» runner of the web. Its helpers (the pool of feat-worker.js with the `feat` .wasm of the site, the .mzidx files of OPFS, the estimate of the alignment,
// the recipe text) are the `kit` the live session uses (flow-live.js, flow-live-jobs.js); `run(S)` starts that session and waits until every step the browser can do is done or reused, reporting each step
// as an event { passo, stato, mb, via, parte, di, modo } (document event `flow:web-step`, and the `onEvent` option): `via` = browser | computer, `parte`/`di` = file k of n for the steps per file,
// `mb` = the memory the step asks for, `modo` = memory | slabs | refused. Docs: docs/agenti/flow-web.md.
(() => {
  "use strict";
  const F = /** @type {any} */ (globalThis).FLOW, G = /** @type {any} */ (window);
  /** the steps this runner knows, and the ones that need a computer */
  const KNOWN = ["spectra.centroid", "index.mzidx", "features.detect", "features.align", "features.gapfill", ...(F.webMsn ? F.webMsn.STEPS : []), ...(F.webTp ? F.webTp.STEPS : []), ...(F.webIdent ? F.webIdent.STEPS : []), ...(F.webQc ? F.webQc.STEPS : []), ...(F.webSuspects ? F.webSuspects.STEPS : []), ...(F.webInsilico ? F.webInsilico.STEPS : []), ...(F.webDrift ? F.webDrift.STEPS : []), ...(F.webPlausible ? F.webPlausible.STEPS : []), ...(F.webRtPredict ? F.webRtPredict.STEPS : []), ...(F.webGroup ? F.webGroup.STEPS : []), ...(F.webCompanions ? F.webCompanions.STEPS : []), ...(F.webUnion ? F.webUnion.STEPS : []), ...(F.webPair ? F.webPair.STEPS : []), ...(F.webTpTable ? F.webTpTable.STEPS : []), ...(F.webStat ? F.webStat.STEPS : []), ...(F.webStruct ? F.webStruct.STEPS : []), ...(F.webEstimate ? F.webEstimate.STEPS : []), ...(F.webTransitions ? F.webTransitions.STEPS : []), ...(F.webQuantTargets ? F.webQuantTargets.STEPS : []), ...(F.webQuant ? F.webQuant.STEPS : []), ...(F.webUv ? F.webUv.STEPS : []), ...(F.webInclusion ? F.webInclusion.STEPS : []), ...(F.webQcReport ? F.webQcReport.STEPS : []), ...(F.webExportAnnot ? F.webExportAnnot.STEPS : []), "export.table_csv", "export.mztab", "table.filter"];
  /** @type {any} */ let pool = null;
  let asked = 0;
  /** @type {Map<string, Promise<string>>} */ const recipes = new Map();

  /** a phone or a tablet: mzFlow and the high-resolution series are made for computers */
  const small = () => { const n = /** @type {any} */ (navigator); return !!G.MZLAB_PHONE || /iPad|iPhone|iPod|Android/i.test(n.userAgent || "") || (n.platform === "MacIntel" && n.maxTouchPoints > 1); };
  /** hidden test knob: the cap of the worker pool (default 4): `?workers=N` in the address or localStorage `mzlab.workers`; the pool is still at most the cores but one */
  const workerCap = () => { try { const v = Number(new URLSearchParams(location.search).get("workers") || localStorage.getItem("mzlab.workers")); return v >= 1 ? v : 0; } catch { return 0; } };
  /** the high budget of the engine of the page in MB (0 = unknown) */
  const highMb = () => { const r = G.MZLAB_RUST; return r ? Number(r.budgetMb || (r.choice && r.choice.high_mb)) || 0 : 0; };
  const available = () => !G.MZLAB_DESKTOP && !!(G.QTOOLS && G.QTOOLS.ctx) && !!(navigator.storage && navigator.storage.getDirectory);

  /** @param {string[]} parts @param {boolean} create */
  const dirOf = async (parts, create) => { let d = await navigator.storage.getDirectory(); for (const p of parts) d = await d.getDirectoryHandle(p, { create }); return d; };

  /** the .mzidx files in OPFS (not the `.cen.mzidx`) with what identifies them: [{ name, path, key, cen }], `cen` = the `.cen.mzidx` of the same file (the index Data keeps for the peaks of a profile file) or null;
   * the ones named by a file open in the Data tab, else all */
  const listIdx = async () => {
    const out = /** @type {any[]} */ ([]), cens = /** @type {Map<string, any>} */ (new Map());
    try {
      const d = await dirOf(["mzlab", "idx"], false);
      for await (const [name, h] of /** @type {any} */ (d).entries()) {
        if (h.kind !== "file" || !name.endsWith(".mzidx")) continue;
        const f = await h.getFile().catch(() => null);      // gone since it was listed: the temporary index of a centroid copy
        if (!f) continue;
        const one = { name, path: "mzlab/idx/" + name, key: `${f.size}:${f.lastModified}`, cen: null };
        if (name.endsWith(".cen.mzidx")) cens.set(name.replace(/\.cen\.mzidx$/, ".mzidx"), one); else out.push(one);
      }
    } catch (_) { return []; }
    for (const f of out) f.cen = cens.get(f.name) || null;
    out.sort((a, b) => (a.name < b.name ? -1 : 1));
    const open = typeof E !== "undefined" && Array.isArray(E.files) ? E.files.filter((/** @type {any} */ f) => !f?._pre).map((/** @type {any} */ f) => String(f && f.file || "").split("#")[0]) : [];
    const held = out.filter(f => open.some((/** @type {string} */ n) => n && (f.name === n + ".mzidx" || f.name === n.replace(/\.[^.]+$/, "") + ".mzidx")));
    // A rejected upload may leave an index even before Flow opens. Keep
    // standalone indexes, excluding both naming forms of failed sources.
    if (held.length || !G.MZLAB_LOADFAIL?.size) return held.length ? held : out;
    const rejected = new Set();
    for (const name of G.MZLAB_LOADFAIL) {
      rejected.add(name + ".mzidx");
      rejected.add(name.replace(/\.[^.]+$/, "") + ".mzidx");
    }
    return out.filter(f => !rejected.has(f.name));
  };

  /** the context of the Tabui package once it holds the data files: the Flow tab runs from the early scripts, before the loader has filled `ctx.files`, so a run started at once would find the rules and the worker missing @param {string} name a file that must be there */
  const tpCtx = async name => {
    for (let i = 0; i < 600; i++) {
      const c = G.QTOOLS && G.QTOOLS.ctx;
      if (c && c.files && c.files[name]) return c;
      await (G.TPLAZY && G.TPLAZY.whenLoaded ? G.TPLAZY.whenLoaded().catch(() => {}) : Promise.resolve());
      await new Promise(r => setTimeout(r, 100));
    }
    return G.QTOOLS && G.QTOOLS.ctx;
  };
  F.tpCtx = tpCtx;

  /** the pool of feat-worker.js with the `feat` .wasm of the site; made once: the first call keeps its promise, so two calls before the first one is ready (the first opening of Flow) share one pool */
  /** @type {Promise<any> | null} */ let making = null;
  const getPool = () => {
    if (pool) return Promise.resolve(pool);
    if (!making) making = makePool().catch(e => { making = null; throw e; });
    return making;
  };
  const makePool = async () => {
    const c = await tpCtx("feat-worker.js"), u = (/** @type {string} */ p) => new URL("wasm-feat/" + p, c.base).href;
    const man = await (await fetch(u("manifest.json"))).json();
    const url = new URL("mzfinder/feat-worker.js", c.base).href;
    const mod = await import(/* webpackIgnore: true */ url);
    const w = (/** @type {any} */ m) => ({ jsUrl: u(m.js), wasmUrl: u(m.wasm), sha256: m.sha256 });
    pool = mod.createFeatPool({ workerUrl: url, together: sharing(), size: mod.poolSize(false, navigator.hardwareConcurrency, workerCap()), wasm: { feat: w(man.feat), proofs: w(man.proofs), ...(man.interp ? { interp: w(man.interp) } : {}), ...(man.table ? { table: w(man.table) } : {}), ...(man.untargeted ? { untargeted: w(man.untargeted) } : {}), ...(man.finder_lr ? { finder_lr: w(man.finder_lr) } : {}), ...(man.attributio_ms2 ? { attributio_ms2: w(man.attributio_ms2) } : {}), ...(man.formula ? { formula: w(man.formula) } : {}), ...(man.flowtab ? { flowtab: w(man.flowtab) } : {}), ...(man.import ? { import: w(man.import) } : {}), ...(man.flowcal ? { flowcal: w(man.flowcal) } : {}), ...(man.chem ? { chem: w(man.chem) } : {}), ...(man.msngrafo ? { msngrafo: w(man.msngrafo) } : {}), ...(man.molkit ? { molkit: w(man.molkit) } : {}) } });
    pool.featWasm = w(man.feat);
    pool.rotteWasm = man.rotte ? w(man.rotte) : null;   // the recipe and the lineage of a job read the plan: the module of the planner (worker-flow-web.js)
    pool.limit = Math.max(1, mod.poolSize(false, navigator.hardwareConcurrency, workerCap()));
    return pool;
  };

  // The facts of the files (worker-flow-web.js) come from a few workers, at most FACT_WORKERS, closed after a while with nothing to do. Where two readers can have an index open together (`shared`) a
  // question goes to the worker with the shortest line. Elsewhere the questions about one file go to one worker in their order, and a question about more files runs alone.
  const FACT_WORKERS = 4, FACT_IDLE_MS = 20000;
  /** @type {{ w: Worker | null, tail: Promise<any>, n: number }[]} */ const lanes = [];
  /** @type {Map<string, number>} */ const laneOf = new Map();
  /** @type {Promise<boolean> | null} */ let shared = null;
  let open = 0, idle = 0;
  const closeFacts = () => { for (const l of lanes) { l.w?.terminate(); l.w = null; } };

  /** `known`: what the workers measured on the files (feat-known.js), shared with the pool @param {{ w: Worker | null }} lane @param {any} m @param {Transferable[]} move @param {any} [known] */
  const send = (lane, m, move, known) => new Promise((resolve, reject) => {
    const w = lane.w ||= new Worker(new URL("mzfinder/lazy/worker-flow-web.js", G.QTOOLS.ctx.base), { type: "module" });
    // each answer carries the id of its question: two questions in flight never take each other's answer
    const id = ++asked, done = (/** @type {MessageEvent} */ ev) => {
      if (ev.data.id !== id) return;
      w.removeEventListener("message", done); w.removeEventListener("error", lost);
      known?.add(ev.data.known);
      if (ev.data.error) reject(Object.assign(new Error(ev.data.error.text), ev.data.error)); else resolve(JSON.parse(ev.data.json));
    };
    const lost = () => { w.terminate(); if (lane.w === w) lane.w = null; reject(Object.assign(new Error("estimator"), { key: "error.featWorker", params: {} })); };
    w.addEventListener("message", done); w.addEventListener("error", lost);
    w.postMessage({ id, ...m, known: known?.next(w) }, move);
  });

  /** the workers a question about `paths` holds (`null`: a job of the pool that opens every index) @param {string[] | null} paths @param {boolean} together */
  const lanesOf = (paths, together) => {
    if (together) return paths ? [lanes.reduce((a, l) => (l.n < a.n ? l : a))] : [];
    const files = [...new Set(paths)];
    if (!paths || files.length > 1) return lanes;
    if (files.length && !laneOf.has(files[0])) laneOf.set(files[0], laneOf.size % lanes.length);
    return [lanes[files.length ? Number(laneOf.get(files[0])) : 0]];
  };

  /** can two workers have one index open together? Asked once, by the lines of the facts and by the pool */
  const sharing = () => {
    if (!lanes.length) lanes.push({ w: null, tail: Promise.resolve(), n: 0 });
    return shared ||= send(lanes[0], { op: "shared", paths: [] }, []).then(Boolean, () => false).finally(() => { if (!open) idle = window.setTimeout(closeFacts, FACT_IDLE_MS); });
  };

  /** runs `fn` when the workers that `paths` holds have done what was asked before @template T @param {string[] | null} paths @param {(lane: any) => Promise<T>} fn @returns {Promise<T>} */
  const inTurn = async (paths, fn) => {
    const p = await getPool();
    while (lanes.length < Math.min(p.limit, FACT_WORKERS)) lanes.push({ w: null, tail: Promise.resolve(), n: 0 });
    const together = await sharing(), mine = lanesOf(paths, together);
    open++; clearTimeout(idle);
    const r = Promise.all(mine.map(l => l.tail)).then(() => fn(mine[0]));
    const end = r.then(() => {}, () => {}).then(() => { for (const l of mine) l.n--; if (!--open) idle = window.setTimeout(closeFacts, FACT_IDLE_MS); });
    for (const l of mine) { l.n++; l.tail = end; }
    return r;
  };

  /** the working memory of the page in MB, which the pool gives whole to a detection and to an alignment (0 = the one of the .wasm) */
  const safeMb = () => { const r = G.MZLAB_RUST; return r ? Number(r.budgetMb || (r.choice && r.choice.mb)) || 0 : 0; };
  /** one answer of worker-flow-web.js: the message `m` with the `feat` .wasm and the budget of the page @param {any} m @param {Transferable[]} [move] */
  const ask = async (m, move = []) => {
    const p = await getPool();
    return inTurn(m.paths || [], lane => send(lane, { wasm: p.featWasm, rotte: p.rotteWasm, budgetMb: safeMb(), ...m }, move, p.known));
  };

  /** what aligning `stored` (.mzfeatf bytes) asks for: { mb, via, files, rows } from the Rust rule @param {Uint8Array[]} stored @param {string} recipe */
  const stima = async (stored, recipe) => {
    const files = stored.map(b => b.slice().buffer);
    return ask({ files, recipe }, files);
  };

  /** @type {Map<string, Promise<any>>} */ const detections = new Map();
  /** what detecting the index `idx` of `listIdx` asks for: { mb, via } from the Rust rule (`trace_stima`). Its answer reads the profile of the file, so it is kept for the same index, recipe and budget: the
   * estimate before Start, the one after a change that does not touch the detection and the run ask it once @param {{ path: string, key: string }} idx @param {string} recipe @param {number} [mb] */
  const stimaDetect = (idx, recipe, mb = safeMb()) => {
    const key = [idx.path, idx.key, mb, recipe].join("\n");
    let r = detections.get(key);
    if (!r) {
      r = ask({ op: "detect", paths: [idx.path], recipe, budgetMb: mb });
      r.catch(() => detections.delete(key));
      if (detections.size >= 2048) detections.clear();
      detections.set(key, r);
    }
    return r;
  };

  /** the SHA-256 of the file a series item is, when the index `src` its steps read holds a copy of it (the centroids of `spectra.centroid`): what `flow run` hands from the
   * centroid step to the detection. Empty for an item read as it is @param {any} it @param {any} src @returns {Promise<string>} */
  const originalOf = async (it, src) => (!it || !it.idx || !src || src === it.idx ? "" : (await ask({ op: "source", paths: [it.idx.path] })).sha256 || "");

  /** the recipe text the pool runs the job of `inst` with (`flow_job_recipe` of the `rotte` .wasm, the recipe `flow run` builds from the lineage of the job: its line of the plan, presets
   * included); with `filled` (the default) an alignment a gap filling reads takes the recipe of that filling, since the pool aligns and fills in one call @param {any} plan @param {any} registry @param {any} inst @param {boolean} [filled] */
  const recipeOf = (plan, registry, inst, filled = true) => {
    const text = JSON.stringify(F.exportPlan(plan)), key = [inst.id, filled, text].join("\n");
    let r = recipes.get(key);
    if (!r) {
      r = ask({ op: "recipe", paths: [], plan: text, registry: JSON.stringify(registry), instance: inst.id, filled });
      r.catch(() => recipes.delete(key));
      if (recipes.size > 64) recipes.clear();
      recipes.set(key, r);
    }
    return r;
  };

  /** runs the plan of S: every plan in the live session (flow-live.js), which starts the jobs the browser can do as soon as the plan allows and
   * here is only waited for. Resolves with { steps, table, llm }, rejects with {key, params}
   * @param {any} S @param {{ onEvent?: (e: any) => void, askMore?: (i: any) => Promise<boolean>, kind?: string }} [opts] `kind` = the page job it counts as (busy.rs kinds) */
  const run = async (S, opts = {}) => {
    const o = { askMore: G.mzlabAskMore, ...opts };
    const L = G.LAVORI, off = L ? L.hold(opts.kind || "flow") : () => {};      // the site's leave prompt while the run works (progresso.js)
    try { if (!F.live) await F.whenLate; return await F.live.run(S, o); } finally { off(); }
  };

  /** the estimate of the alignment when every detection of the live session is kept in OPFS, else null: lets the page refuse a series that no level of memory holds before it starts @param {any} S */
  const preflight = async S => (!available() || !F.live ? null : F.live.preflight(S));

  /** the pieces the live session uses: the pool of workers, the list of the indexes, the estimates, the recipe */
  window.addEventListener?.("mzlab-load-failed", (/** @type {any} */ e) => {
    const name = e.detail?.name, x = F.live?.state();
    if (!x || !name) return;
    x.loading.delete(name.replace(/\.[^.]+$/, ""));
    F.live.change();
  });
  const kit = { getPool, listIdx, ask, inTurn, safeMb, stima, stimaDetect, originalOf, recipeOf, highMb, KNOWN, poolIfAny: () => pool };
  F.runners.web = { name: "This browser", available, run, preflight, small, highMb, recipeOf, kit };
})();
