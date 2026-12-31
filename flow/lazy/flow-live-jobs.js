// @ts-check
// Flow (administrator mode): what runs a job of the live Flow in this browser (flow-live.js asks for the jobs, the scheduler of the engine says which). One executor per step: index.mzidx
// observes the index Data builds (never makes a second one), features.detect and features.align go to the pool of feat-worker.js, features.gapfill reuses the table of the alignment when it
// was made with the same recipe. Every result is kept in OPFS under the plan_key of its job (mzlab/flow/live/<plan_key>.*); the scheduler only keeps states and keys. English only.
// An executor reports to the scheduler what it claims (started | cached | block) before it returns, so the next `next` does not offer the job again; the rest runs on its own (`done`).
(() => {
  "use strict";
  const F = /** @type {any} */ (globalThis).FLOW, G = /** @type {any} */ (window);
  const DIR = "mzlab/flow/live/", LATEST = "mzlab/flow/series.mzfeat", LOCK = "mzlab-mem-grande", BIG_MB = 512;
  const kit = () => F.runners.web.kit;
  /** @param {any} o @returns {Record<string, string>} */
  const strings = o => Object.fromEntries(Object.entries(o || {}).map(([k, v]) => [k, String(v)]));
  const job = (/** @type {any} */ spec) => ({ instance: spec.instance, item: spec.item ?? null });
  /** a file of OPFS is there (a folder that is gone is not an error) @param {any} p @param {string} path */
  const has = async (p, path) => { try { return await p.fs.exists(path); } catch (_) { return false; } };

  /** a failed or cancelled job reported to the scheduler: a cancelled one is not an error of the step @param {any} x @param {any} spec @param {any} inst @param {any} e */
  const fail = async (x, spec, inst, e) => {
    if (e && e.held) return;   // held by `permission.memory` (wholeRead): already reported, it goes back in line
    const cancelled = e && e.key === "tpmine.feat.cancelled";
    if (!cancelled) x.errors.set(inst.id, e);
    await x.call("finished", { job: job(spec), result: { error_key: cancelled ? "err.flow.cancelled" : (e && e.key) || "error.featWorker", params: strings(e && e.params) } });
  };

  /** the safe working memory of a step, as the pool gives it (the level of the engine of the page) */
  const safeMb = () => { const r = G.MZLAB_RUST; return r ? Number(r.budgetMb || (r.choice && r.choice.mb)) || 0 : 0; };
  /** the memory a step that reads whole files works in: the high budget once the user said yes, else the safe one @param {any} x @param {any} spec */
  const readBudget = (x, spec) => x.allowed.has(x.jk(spec)) ? kit().highMb() : safeMb();
  /** a refusal of a whole read (`error.memoryBudget` of the .wasm or of `wholeRead`) that fits in the high budget: the job ends refused, waits for the user's yes (`permission.memory`, asked on Run,
   * flow-live.js `answerAsks`) and goes back in line, as features.group does. Any other error is thrown. `claimed` false: the job was not started yet (the hold starts it, as the scheduler wants)
   * @param {any} x @param {any} spec @param {any} err @param {boolean} [claimed] */
  const holdRead = async (x, spec, err, claimed = true) => {
    const q = (err && err.params) || {}, need = Number(q.stima_mb), high = kit().highMb(), jk = x.jk(spec), j = job(spec);
    const key = err && (err.key === "error.memoryBudget" ? "error.featMemory" : err.key);
    // a refusal with its phase is told by the notice of that phase (error.memoryBudgetFase.*), also when the pool handed it on as error.featMemory
    if (key !== "error.featMemory" || x.allowed.has(jk) || !(need <= high && high > Number(q.budget_mb))) throw key === "error.featMemory" && q.fase ? Object.assign(err, { key: "error.memoryBudget" }) : err;
    x.memAsk.set(jk, { spec, est: { mb: need }, err, fase: q.fase || "read" });
    if (!claimed) await x.call("started", { job: j });
    await x.call("finished", { job: j, result: { error_key: "error.featMemory", params: strings(q) } });
    await x.call("block", { job: j, by: "permission.memory" });
    await x.call("retry", { job: j });
  };

  /** the bytes of the OPFS files `paths`, read whole only when they fit the step's memory: the copy the worker reads and the copy the .wasm takes of each file, over the 16 MB of base of the engine's
   * read estimate. Past the budget the job is held (`holdRead`; the error thrown is `held`) or refused with `error.memoryBudget`, phase `readTable`, and its numbers; nothing is read before the check
   * @param {any} x @param {any} spec @param {any} p @param {string[]} paths @param {boolean} [claimed] @param {number} [extraBytes] other inputs the step holds with the files (the MGF and groups text of FBMN) */
  const wholeRead = async (x, spec, p, paths, claimed = true, extraBytes = 0) => {
    const budget = readBudget(x, spec);
    const bytes = (await Promise.all(paths.map(f => p.fs.size(f)))).reduce((a, b) => a + Math.max(0, b), 0) + extraBytes, need = Math.ceil(16 + 2 * bytes / 1048576);
    if (!budget || need <= budget) return Promise.all(paths.map(f => p.fs.read(f)));
    const params = { fase: "readTable", stima_mb: need, budget_mb: budget, libero_mb: budget, eccesso_mb: need - budget };
    await holdRead(x, spec, Object.assign(new Error("error.memoryBudget"), { key: "error.memoryBudget", params }), claimed);
    throw Object.assign(new Error("held"), { held: true });
  };

  /** @param {any} x @param {any} spec @param {any} inst @param {() => Promise<void>} body the work after the claim */
  const detached = (x, spec, inst, body) => ({ done: guard(body).catch((/** @type {any} */ e) => fail(x, spec, inst, e)) });

  // One writer at a time in the run folder (mzlab/flow/): the Web Lock "mzlab-flow-run" is taken without waiting (`ifAvailable`) and held while any run or job of this tab works, as `flow run`
  // holds cache/run.lock. A second tab is refused with err.cli.run.busy, the key and text of the native refusal. Without Web Locks the folder stays as it was.
  const RUN_LOCK = "mzlab-flow-run", RUN_DIR = "mzlab/flow";
  /** @type {Promise<void> | null} */ let holding = null; let users = 0; /** @type {(() => void) | null} */ let letGo = null;
  const enter = async () => {
    const L = navigator.locks;
    if (!L) return;
    if (!holding) holding = new Promise((ok, no) => { L.request(RUN_LOCK, { ifAvailable: true }, l => {
      if (!l) { holding = null; no(Object.assign(new Error("err.cli.run.busy"), { key: "err.cli.run.busy", params: { path: RUN_DIR } })); return undefined; }
      return new Promise(r => { letGo = r; ok(); });
    }).catch(no); });
    users++;
    try { await holding; } catch (e) { users--; throw e; }
  };
  const leave = () => { if (navigator.locks && --users === 0 && letGo) { letGo(); letGo = null; holding = null; } };
  /** runs `fn` while this tab holds the run folder @template T @param {() => Promise<T>} fn @returns {Promise<T>} */
  const guard = async fn => { await enter(); try { return await fn(); } finally { leave(); } };

  /** spectra.centroid: a file of centroids is reused as it is («already centroided»). A profile file has the index of its centroids (`<name>.cen.mzidx`, where features.detect reads its peaks). A maker's file gets it from
   * the engine (nothing is computed here). A profile mzML gets it from the centroid copy of the engine, the call of Settings (`rb.flowCentroid`), reused when its source, parameters and engine are the same.
   * Still with the desktop app: a plan that sets `fwhm` or `threshold` (the engine call has no parameters) */
  const centroid = async (/** @type {any} */ x, /** @type {any} */ spec, /** @type {any} */ inst) => {
    const it = x.item(spec.item), j = job(spec);
    if (!it || !it.idx) { await x.call("block", { job: j, by: "input.missing" }); x.waitingInput.add(x.jk(spec)); return {}; }
    if (!x.profile(it)) { await x.call("cached", { job: j }); return {}; }
    const rb = await G.MZLAB_RUST_READY, native = !!(rb && rb.isNative && rb.isNative(it.file));
    const given = inst.params || {}, custom = given.fwhm != null || given.threshold != null;
    if (it.cen && !custom) { await x.call("cached", { job: j }); return {}; }      // the centroid index Data keeps (the card says «centroided earlier»): the same answer in the browser and in the app
    if (custom || (native ? !rb.nativeCentroidIndex : !rb || !rb.flowCentroid)) { await x.call("block", { job: j, by: "platform.computer" }); return {}; }
    // a profile file whose mzML is not in the session (only its index is) waits for the file; the other files go on
    if (!native && rb.flowCentroid.can && (c => !c.source && !c.have)(await rb.flowCentroid.can(it.file))) { await x.call("block", { job: j, by: "input.missing" }); x.waitingSource.add(x.jk(spec)); return {}; }
    await x.call("started", { job: j });
    const t0 = performance.now();
    return detached(x, spec, inst, async () => {
      if (native) await rb.nativeCentroidIndex(it.file);
      else await rb.flowCentroid(it.file, it.size || 0, "");
      // detection starts as soon as this job ends and must find the new index: without the Flow page (the map's «Feature table») `F.live.change` does not read the files again
      const made = (await kit().listIdx()).find((/** @type {any} */ f) => f.name === it.idx.name), now = x.item(spec.item);
      if (made && now) { now.cen = made.cen; x.made.set(now.stem, made.cen); }      // `made`: for a list of the files being read right now
      await x.call("finished", { job: j, result: { ms: performance.now() - t0 } });
      F.live.change();
    });
  };

  /** index.mzidx: the index of the file is the one Data keeps in OPFS (reused), or the one Data is building now (progress from the event mzlab-index), else the job waits for the file */
  const index = async (/** @type {any} */ x, /** @type {any} */ spec, /** @type {any} */ inst) => {
    const it = x.item(spec.item), j = job(spec), named = it && it.idx ? F.readingsOf(inst.params?.functions, it.input) : "";
    // the plan reads a function of this file as the user said (lock mass or MS2): the index of Data takes that reading, once for a run
    if (named && !(x.read ||= new Set()).has(it.input)) {
      x.read.add(it.input);
      try { if ((await (await fetch("api/functions?name=" + encodeURIComponent(it.file))).json()).functions.some((/** @type {any} */ f) => `,${named},`.includes(`,${f.function}=${f.read === "lock" ? "ms2" : "lock"},`))) {
        const r = await (await fetch("api/functions", { method: "POST", body: JSON.stringify({ name: it.file, set: named }) })).json(); if (r.error_key) throw Object.assign(new Error(r.error), { key: r.error_key, params: r.params });
        E.key = ""; await bootSession(); const now = (await kit().listIdx()).find((/** @type {any} */ f) => f.name === it.idx.name); if (now) it.idx = now; F.live.change();      // the index is another one: the steps after it take new keys
      } } catch (e) { await x.call("started", { job: j }); await fail(x, spec, inst, e); return {}; }
    }
    // the same for the lock mass correction of its reader: the index is made again with the choice of the plan
    const lock = it && it.idx ? F.lockMassOf(inst.params?.lock_mass, it.input) : "", file = lock && E.files.find((/** @type {any} */ f) => fileBase(f.file) === it.file);
    if (file?.lock_mass && (file.lock_mass === "off") !== (lock === "off")) {
      try {
        const r = await (await fetch("api/lock-mass", { method: "POST", body: JSON.stringify({ name: it.file, off: lock === "off" }) })).json(); if (r.error_key) throw Object.assign(new Error(r.error), { key: r.error_key, params: r.params });
        E.key = ""; await bootSession(); const now = (await kit().listIdx()).find((/** @type {any} */ f) => f.name === it.idx.name); if (now) it.idx = now; F.live.change();
      } catch (e) { await x.call("started", { job: j }); await fail(x, spec, inst, e); return {}; }
    }
    if (it && it.idx) { await x.call("cached", { job: j }); return {}; }
    if (it && x.loading.has(it.stem)) { await x.call("started", { job: j }); x.observing.set(x.jk(spec), spec); return {}; }
    await x.call("block", { job: j, by: "input.missing" }); x.waitingInput.add(x.jk(spec));
    return {};
  };

  /** features.detect: one job per file, kept as <plan_key>.mzfeatf; a file already there is reused. The estimate first, with the rules of the alignment below:
   * past the budget the job waits for `permission.memory`, past the high level it is refused with its numbers */
  const detect = async (/** @type {any} */ x, /** @type {any} */ spec, /** @type {any} */ inst) => {
    const k = kit(), p = await k.getPool(), it = x.item(spec.item), path = DIR + spec.key + ".mzfeatf", j = job(spec);
    if (it && x.profileHeld(it)) { await x.call("block", { job: j, by: "input.profile" }); x.waitingProfile.add(x.jk(spec)); return {}; }
    const src = x.source(it);
    if (!src) { await x.call("block", { job: j, by: "input.missing" }); x.waitingInput.add(x.jk(spec)); return {}; }
    if (await has(p, path)) { await x.call("cached", { job: j }); return {}; }
    const recipe = await k.recipeOf(x.plan, x.registry, inst), jk = x.jk(spec), high = k.highMb(), budget = safeMb();
    // the estimate of the memory (`trace_stima`) under the budget the pool gives a detection; without it the check of the .wasm still refuses in order
    const est = k.stimaDetect ? await k.stimaDetect(src, recipe).catch(() => null) : null;
    const raise = !!est && est.via === "refused" && x.allowed.has(jk);
    if (est && est.via === "refused" && !raise) {
      const err = refusal(est, budget, "detect");
      x.info.set(inst.id, { mb: est.mb, modo: "refused" });
      if (est.mb <= high && high > budget) { x.memAsk.set(jk, { spec, est, err }); await x.call("block", { job: j, by: "permission.memory" }); return {}; }
      x.errors.set(inst.id, err);
      await x.call("started", { job: j });
      await x.call("finished", { job: j, result: { error_key: "error.featMemory", params: strings(err.params) } });
      return {};
    }
    await x.call("started", { job: j });
    const t0 = performance.now();
    return detached(x, spec, inst, async () => {
      const out = (await p.detectAll([{ name: it.input || src.name, path: src.path, id: jk, original: await k.originalOf(it, src) }], recipe, raise ? high : undefined))[0];
      // the weak candidates of the detection, kept beside it as the app keeps its `.weak`: the alignment (and the record of the run) reads them and does not detect the file again
      const weak = p.weak.take(out);
      if (weak) await p.fs.write(DIR + spec.key + ".weak", weak).catch(() => {});      // no room: the alignment detects them
      await p.fs.write(path, out.slice());
      // the record names the preset the files decided (unit resolution runs `lr`), as `flow run` does
      const seen = ((x.plan.inputs || []).find((/** @type {any} */ i) => i.name === (it.input || src.name)) || {}).observed;
      const unit = !!seen && seen.resolution.length === 1 && seen.resolution[0] === "lr";
      await x.call("finished", { job: j, result: unit ? { ms: performance.now() - t0, preset: "lr" } : { ms: performance.now() - t0 } });
    });
  };

  /** true when the table of the alignment `key` was made with this recipe @param {any} p @param {string} key @param {string} recipe */
  const fresh = async (p, key, recipe) => {
    try { return (await has(p, DIR + key + ".mzfeat")) && new TextDecoder().decode(await p.fs.read(DIR + key + ".recipe")) === recipe; } catch (_) { return false; }
  };

  // `setBudget` of the pool returns the budget it replaced: two alignments raised at once would put it back in the wrong order and leave the high budget on for good.
  // The first raise keeps the real budget, the last release puts it back; every release counts once.
  /** @type {WeakMap<any, { n: number, base: number }>} */ const raises = new WeakMap();
  /** @param {any} p the pool @param {number} high @returns {() => void} the release */
  const raiseBudget = (p, high) => {
    let r = raises.get(p);
    if (r) p.setBudget(high); else { r = { n: 0, base: p.setBudget(high) }; raises.set(p, r); }
    r.n++;
    const mine = r; let done = false;
    return () => { if (done) return; done = true; if (--mine.n === 0) { raises.delete(p); p.setBudget(mine.base); } };
  };

  /** the refusal of the budget with the numbers of the phase, as the pipeline reports it @param {any} est @param {number} budget @param {string} [fase] */
  const refusal = (est, budget, fase = "align") => Object.assign(new Error("error.featMemory"), { key: "error.featMemory", params: { fase, stima_mb: est.mb, budget_mb: budget, libero_mb: budget } });

  /** the stored detections `keys`, each with the weak candidates kept beside it (one without them is detected again by the alignment, with the same result) @param {any} p @param {string[]} keys @returns {Promise<Uint8Array[]>} */
  const detections = (p, keys) => Promise.all(keys.map(async key => {
    const bytes = await p.fs.read(DIR + key + ".mzfeatf"), at = DIR + key + ".weak";
    if (await has(p, at)) p.weak.give(bytes, await p.fs.read(at));
    return bytes;
  }));

  /** features.align and features.gapfill, each into its own table (the pool aligns and fills the gaps in one call): the estimate first; past the budget
   * the job is blocked by `permission.memory` until the user agrees (flow-live.js asks on Run), past the high level it is refused with its numbers @param {any} x @param {any} spec @param {any} inst */
  const align = async (x, spec, inst) => {
    const k = kit(), p = await k.getPool(), j = job(spec), al = x.alignOf(inst);
    // every table step keeps its own table; an alignment only gap fillings read makes the table of the first of them, which then finds it ready
    const filled = x.onlyFilled(inst), into = filled ? x.fillers(inst)[0] : inst, recipe = await k.recipeOf(x.plan, x.registry, inst, filled);
    const alKey = into === inst ? spec.key : x.keys.get(x.jk({ instance: into.id, item: null }));
    if (!alKey) { await fail(x, spec, inst, Object.assign(new Error("err.flow.lineage"), { key: "err.flow.lineage", params: { step: inst.step } })); return {}; }
    if (await fresh(p, alKey, recipe)) { await x.call("cached", { job: j }); return {}; }
    const up = x.upstream(al);
    let stored;
    try { stored = await detections(p, up.map(u => u.key)); } catch (_) { stored = []; }
    if (!stored.length || stored.length !== up.length) { await x.call("started", { job: j }); await fail(x, spec, inst, Object.assign(new Error("err.flow.lineage"), { key: "err.flow.lineage", params: { step: inst.step } })); return {}; }
    const est = await k.stima(stored, recipe), jk = x.jk(spec), high = k.highMb(), budget = safeMb();
    x.info.set(inst.id, { mb: est.mb, modo: est.via });
    const raise = est.via === "refused" && x.allowed.has(jk);
    if (est.via === "refused" && !raise) {
      const err = refusal(est, budget);
      if (est.mb <= high && high > budget) { x.memAsk.set(jk, { spec, est, err }); await x.call("block", { job: j, by: "permission.memory" }); return {}; }
      x.errors.set(inst.id, err);
      await x.call("started", { job: j });
      await x.call("finished", { job: j, result: { error_key: "error.featMemory", params: strings(err.params) } });
      return {};
    }
    await x.call("started", { job: j });
    const t0 = performance.now();
    return detached(x, spec, inst, async () => {
      const release = raise ? raiseBudget(p, high) : null;
      try {
        // a session retired while this alignment waited for the memory lock submits nothing and writes nothing
        const gone = () => Object.assign(new Error("err.flow.cancelled"), { key: "tpmine.feat.cancelled", params: {} });
        const run = () => { if (x.retired) throw gone(); return p.align(stored, up.map(u => u.path), recipe, jk, est.mb > BIG_MB); };
        const table = est.mb > BIG_MB && navigator.locks ? await navigator.locks.request(LOCK, run) : await run();
        if (x.retired) throw gone();
        // the old recipe goes first: a page closed between the two writes leaves a table without a recipe (made again), never a new table under the old recipe
        await p.fs.remove(DIR + alKey + ".recipe").catch(() => {});
        await p.fs.write(DIR + alKey + ".mzfeat", table.slice());
        await p.fs.write(LATEST, table.slice());
        await p.fs.write(DIR + alKey + ".recipe", new TextEncoder().encode(recipe));
        await x.call("finished", { job: j, result: { ms: performance.now() - t0 } });
      } finally { if (release) release(); }
    });
  };

  // results of the MSn steps kept in OPFS (mzlab/flow/msn/<key>.json = {name, text}), the newest MSN_KEEP of them; index.json lists the keys, oldest first
  const MSN_DIR = "mzlab/flow/msn/", MSN_KEEP = 32;
  /** SHA-256 hex of a text @param {string} s */
  const sha = async s => [...new Uint8Array(await crypto.subtle.digest("SHA-256", new TextEncoder().encode(s)))].map(b => b.toString(16).padStart(2, "0")).join("");
  // changes when the page reads the same parameters another way, so a text kept by an older version of the page is not taken again
  const MSN_RULE = "\nroot-adduct,every-option,match-step";
  /** the key of an MSn job: its plan_key (step, parameters, program version, the open infusion, the jobs upstream) and, for the search, the library of the user, which the plan does not hold @param {any} spec @param {any} inst */
  const msnKey = async (spec, inst) => sha(spec.key + MSN_RULE + (base(inst) === "spectra.match" ? "\n" + await F.webMsn.library() : ""));
  /** the {name, text} kept under `key`, or null. The key does not hold the id of the step: a renamed step, a twin of the same settings or an older version of this page left the text under another name, so
   * `stem` (the id, or `<id>.<output>` of a second output) gives it the one of the step that asks @param {any} p @param {string} key @param {string} [stem] */
  const recall = async (p, key, stem = "") => {
    try {
      const r = await has(p, MSN_DIR + key + ".json") ? JSON.parse(new TextDecoder().decode(await p.fs.read(MSN_DIR + key + ".json"))) : null;
      return r && stem ? { ...r, name: stem + r.name.slice(r.name.lastIndexOf(".")) } : r;
    } catch (_) { return null; }
  };
  /** the writes of index.json one after the other: jobs that end together read and write it in turn, so none drops the key of another (a key not listed is never trimmed) */
  let kept = Promise.resolve();
  /** keeps a result (and its warnings, when it has any) and forgets the oldest ones past MSN_KEEP @param {any} p @param {string} key @param {{ name: string, text: string, warnings?: string[] }} r */
  const remember = (p, key, r) => (kept = kept.then(() => keep(p, key, r)));
  /** @param {any} p @param {string} key @param {{ name: string, text: string, warnings?: string[], bundle?: any }} r */
  const keep = async (p, key, r) => {
    try {
      await p.fs.write(MSN_DIR + key + ".json", new TextEncoder().encode(JSON.stringify({ name: r.name, text: r.text, ...(r.warnings && r.warnings.length ? { warnings: r.warnings } : {}), ...(r.bundle ? { bundle: r.bundle } : {}) })));
      let list = [];
      try { list = JSON.parse(new TextDecoder().decode(await p.fs.read(MSN_DIR + "index.json"))); } catch (_) { /* no index yet */ }
      list = [...list.filter((/** @type {string} */ k) => k !== key), key];
      for (const old of list.splice(0, Math.max(0, list.length - MSN_KEEP))) await p.fs.remove(MSN_DIR + old + ".json").catch(() => {});
      await p.fs.write(MSN_DIR + "index.json", new TextEncoder().encode(JSON.stringify(list)));
    } catch (_) { /* the cache is a convenience: the result is still given */ }
  };

  /** the MSn steps (flow-web-msn.js): one job for the step, on the infusion open in Data; the text is kept in OPFS by the runner of the MSn steps and given back with the other results (`x.files`).
   * A result already kept under the key of the job (same plan_key, same library for the search) is taken from OPFS without asking the engine: the job is `cached`.
   * The routes of the engine are the ones of the runner of an MSn plan, so the bytes are the same; spectra.match with another algorithm stays with the computer */
  const msn = async (/** @type {any} */ x, /** @type {any} */ spec, /** @type {any} */ inst) => {
    const j = job(spec), M = F.webMsn;
    if (!M || (base(inst) === "spectra.match" && inst.algorithm !== "tree")) { await x.call("block", { job: j, by: "platform.computer" }); return {}; }
    const p = await kit().getPool(), key = await msnKey(spec, inst);
    // a closed infusion is an error to show, never a result to take from the cache
    let open = true;
    try { M.infusion(x.S); } catch (_) { open = false; }
    const hit = open ? await recall(p, key, inst.id) : null;
    if (hit) {
      x.files.set(inst.id, { id: inst.id, name: hit.name, text: hit.text });
      await M.keep(hit.name, hit.text);
      F.webMsnAfterRun(x.S, [x.files.get(inst.id)]);
      await x.call("cached", { job: j });
      return {};
    }
    await x.call("started", { job: j });
    const t0 = performance.now();
    return detached(x, spec, inst, async () => {
      const r = await M.one(inst, { plan: x.plan, k: M.infusion(x.S), reg: x.S.reg, phase: (/** @type {number} */ frac) => { x.call("progress", { job: j, frac }).catch(() => {}); } });
      await remember(p, key, r);
      x.files.set(inst.id, { id: inst.id, ...r });
      F.webMsnAfterRun(x.S, [x.files.get(inst.id)]);
      await x.call("finished", { job: j, result: { ms: performance.now() - t0 } });
    });
  };
  const base = (/** @type {any} */ inst) => String(inst.step).split("@")[0];

  /** tp.generate (flow-web-tp.js): the registry of the hypotheses of the parent the plan holds; kept like the MSn results, under the key of the job (the plan_key has the SHA-256 of the parent) */
  const tpGenerate = async (/** @type {any} */ x, /** @type {any} */ spec, /** @type {any} */ inst) => {
    const j = job(spec), p = await kit().getPool(), key = await sha(spec.key), hit = await recall(p, key, inst.id);
    if (hit) { x.files.set(inst.id, { id: inst.id, name: hit.name, text: hit.text }); await F.webMsn.keep(hit.name, hit.text); await x.call("cached", { job: j }); return {}; }
    await x.call("started", { job: j });
    const t0 = performance.now();
    return detached(x, spec, inst, async () => {
      const est = await F.webTp.estimates(p, inst, F.webTp.indexPaths(x)), r = await F.webTp.generate(x.S, inst, est);
      await F.webMsn.keep(r.name, r.text); await remember(p, key, r);
      x.files.set(inst.id, { id: inst.id, ...r, estimates: est });
      await x.call("finished", { job: j, result: { ms: performance.now() - t0 } });
    });
  };

  /** tp.filter@2, tp.position, tp.network, tp.review, tp.pillars, tp.scheme, tp.chains (flow-web-tp.js `post`): a text made by the pool from the `.tp.mzfeat` of the tp.link they follow (tp.chains: from the texts of its inputs), kept like the MSn results under the key of the
   * job; keep the outputs of a step with more than one together so a partial or older entry is always recomputed */
  const tpPost = async (/** @type {any} */ x, /** @type {any} */ spec, /** @type {any} */ inst) => {
    const j = job(spec), p = await kit().getPool(), key = await sha(spec.key), more = F.webTp?.parts[base(inst)];
    const show = async (/** @type {any} */ r, /** @type {string} */ id) => { x.files.set(id, { id: inst.id, name: r.name, text: r.text }); await F.webMsn.keep(r.name, r.text); };
    const publish = async (/** @type {any} */ r) => {
      await show(r, inst.id);
      if (!more) return;
      for (const file of F.webTp.siblings(inst, r.bundle)) if (file.text) await show(file, inst.id + "." + file.port);
    };
    const hit = await recall(p, key, inst.id);
    if (hit && (!more || (hit.text && more.every((/** @type {string} */ n) => hit.bundle?.[n])))) {
      await publish(hit); await x.call("cached", { job: j }); return {};
    }
    const t0 = performance.now();
    /** @type {any} */ let r = null;
    try { r = F.webTp ? await F.webTp.post({ x, p, dir: DIR }, inst) : null; } catch (e) { if (!(e && e.held)) { await x.call("started", { job: j }); await fail(x, spec, inst, e); } return {}; }
    if (!r) { await x.call("block", { job: j, by: "platform.computer" }); return {}; }
    await x.call("started", { job: j });
    return detached(x, spec, inst, async () => {
      await publish(r); await remember(p, key, r);
      await x.call("finished", { job: j, result: { ms: performance.now() - t0 } });
    });
  };

  /** tp.dig_lr (flow-web-tp.js `digInputs`): the Dig of a unit-resolution series over the table of its alignment, the stored peaks and the indexes of the files (one call to the pool, the same Rust as `flow run`);
   * the JSON is kept like the MSn results under the key of the job. A parent or samples that are not this plan's stay with the computer @param {any} x @param {any} spec @param {any} inst */
  const tpDig = async (x, spec, inst) => {
    const j = job(spec), k = kit(), p = await k.getPool(), key = await sha(spec.key), hit = await recall(p, key, inst.id);
    if (hit) { x.files.set(inst.id, { id: inst.id, name: hit.name, text: hit.text }); await F.webMsn.keep(hit.name, hit.text); await x.call("cached", { job: j }); return {}; }
    const t = x.inst(String(F.refs(inst, "table")[0] || "").split(".")[0]) || inst, al = x.alignOf(t), alKey = x.tableKey(t), up = x.upstream(al);
    /** @type {any} */ let inp = null;
    try { inp = F.webTp ? await F.webTp.digInputs(x.S, inst) : null; } catch (e) { await x.call("started", { job: j }); await fail(x, spec, inst, e); return {}; }
    if (!inp || !alKey || !up.length || !await has(p, DIR + alKey + ".mzfeat")) { await x.call("block", { job: j, by: "platform.computer" }); return {}; }
    await x.call("started", { job: j });
    const t0 = performance.now();
    return detached(x, spec, inst, async () => {
      const [table, ...peaks] = await wholeRead(x, spec, p, [DIR + alKey + ".mzfeat", ...up.map(u => DIR + u.key + ".mzfeatf")]);
      const text = await p.digLr({ table, rules: inp.rules, parent: inp.text, structure: inp.structure, samples: inp.samples, names: x.items.map((/** @type {any} */ i) => i.input), recipe: await k.recipeOf(x.plan, x.registry, t, false), settings: JSON.stringify(inst.params || {}), peaks, paths: up.map(u => u.path) });
      const r = { name: inst.id + ".json", text };
      await F.webMsn.keep(r.name, r.text); await remember(p, key, r);
      x.files.set(inst.id, { id: inst.id, ...r });
      await x.call("finished", { job: j, result: { ms: performance.now() - t0 } });
    });
  };

  /** the steps whose table is kept in OPFS under the key of their job (`x.tableKey`) */
  const TABLES = ["features.align", "features.gapfill", "features.mrm"];
  /** the table on port `table` of a filter or an export: one of TABLES, or the one of a tp.link (the same series with the products it adds); `series`: the step its files are read from @param {any} x @param {any} inst */
  const tableOn = (x, inst) => {
    const of = (/** @type {any} */ i) => x.inst(String(F.refs(i, "table")[0] || "").split(".")[0]), step = of(inst), link = !!step && base(step) === "tp.link";
    const key = link ? x.keys.get(x.jk({ instance: step.id, item: null })) : x.tableKey(step);
    return { step, series: link ? of(step) : step, file: key ? key + (link ? ".tp.mzfeat" : ".mzfeat") : "" };
  };
  /** the table on port `port` of `inst`: the alignment (or gap filling, or MRM table) of the plan kept in OPFS, or the table a `table.filter` view of it stands for (`flow_table_of_view` of the `table` .wasm, the Rust
   * `flow run` calls before a step that reads a table); `key` names it for the cache, `read` gives its bytes. null when this browser does not hold it @param {any} x @param {any} p @param {any} inst @param {string} port @param {number} [nth] which of the tables wired to a many port (the first by default) */
  const tableOf = async (x, p, inst, port, nth = 0) => {
    let up0 = x.inst(String(F.refs(inst, port)[nth] || "").split(".")[0]), view = "";
    // tp.suspects: the table its job wrote to OPFS under its own key (flow-web-tptable.js)
    if (up0 && base(up0) === "tp.suspects") { const k = (x.files.get(up0.id) || {}).key; return k && await has(p, DIR + k + ".mzfeat") ? { key: k, read: () => p.fs.read(DIR + k + ".mzfeat"), name: up0.id + ".mzfeat" } : null; }
    // table.kinetic_class (columns on): the table with the class columns under the key of its job (flow-web-stat.js)
    if (up0 && base(up0) === "table.kinetic_class") { const k = (x.files.get(up0.id + ".features") || {}).key; return k && await has(p, DIR + k + ".mzfeat") ? { key: k, read: () => p.fs.read(DIR + k + ".mzfeat"), name: up0.id + ".features.mzfeat" } : null; }
    if (up0 && base(up0) === "table.filter") { const f = x.files.get(up0.id); if (!f) return null; view = f.text; up0 = x.inst(String(F.refs(up0, "table")[0] || "").split(".")[0]); }
    // tp.link: its table is the one of the series with the products it adds
    const link = !!up0 && base(up0) === "tp.link", isTable = !!up0 && TABLES.includes(base(up0));
    const alKey = link ? x.keys.get(x.jk({ instance: up0.id, item: null })) : isTable ? x.tableKey(up0) : null, path = DIR + alKey + (link ? ".tp.mzfeat" : ".mzfeat");
    if (!alKey || !await has(p, path)) return null;
    const read = async () => { const t = await p.fs.read(path); return view ? (await p.ident("table", "flow_table_of_view", { table: t, view }, true)).bytes : t; };
    // `name`: the file the native run reads for this table (`view-<16 hex of the view's SHA-256>.mzfeat`, or `<id>.mzfeat` of the alignment), the `table.path` of compare/1
    return { key: view ? alKey + "\n" + await sha(view) : alKey, read, name: view ? "view-" + (await sha(view)).slice(0, 16) + ".mzfeat" : up0.id + ".mzfeat" };
  };

  /** the kind the `table` .wasm writes for the parameters of export.table_csv: `na_state`, `blank_fold` and `qc_rsd` are the suffixes `csv_job` of flow_export.rs adds to the two full tables @param {any} v @returns {string} */
  const csvKind = v => { const k = v.kind || "full"; return k === "full" || k === "full_mzmine" ? k + (v.na_state === true ? "_na" : "") + (v.blank_fold === true ? "_fold" : "") + (v.qc_rsd === true ? "_qc" : "") : k; };

  /** the texts of the ports of a step, results of this plan or files of it; null when one is not in this page @param {any} x @param {any} p @param {any} inst @param {string[]} ports @returns {Promise<{ port: string, name: string, text: string }[] | null>} */
  const portTexts = async (x, p, inst, ports) => {
    const out = [];
    for (const port of ports) {
      for (let k = 0; k < F.refs(inst, port).length; k++) { const t = await F.webIdent.textOf(x, p, inst, port, k); if (!t) return null; out.push({ port, name: t.name, text: t.text }); }
    }
    return out;
  };
  /** files as `flow_export_annot::unpack` reads them: a list of names and lengths over their bytes @param {{ port: string, name: string, text: string }[]} files */
  const pack = files => {
    const bytes = files.map(f => new TextEncoder().encode(f.text)), blob = new Uint8Array(bytes.reduce((n, b) => n + b.length, 0));
    let at = 0; for (const b of bytes) { blob.set(b, at); at += b.length; }
    return { manifest: JSON.stringify(files.map((f, i) => ({ port: f.port, name: f.name, len: bytes[i].length }))), blob };
  };

  /** export.table_csv, export.mztab: the table file of the alignment (the table of a gap filling is the alignment's) with the polarity its recipe and its files give and the roles of the samples, from the `table` .wasm
   * (`export_table_auto`, the Rust `flow run` calls); an mzTab-M with the levels or the library candidates of the plan comes from the `import` .wasm. Kept like the MSn results under the key of the job. A table that is not this plan's alignment (or its filter view) or without samples stays with the computer
   * @param {any} x @param {any} spec @param {any} inst */
  const tableExport = async (x, spec, inst) => {
    const par = { ...F.defaults(inst, F.stepOf(x.S.reg, inst)), ...(inst.params || {}) }, csv = base(inst) === "export.table_csv", kind = csv ? csvKind(par) : par.cell_state === true ? "mztab_state" : "mztab";
    // the kind joins the key of a table with opt-in columns: the files kept before they were written do not come back
    const j = job(spec), p = await kit().getPool(), key = await sha(spec.key + (csv && kind !== (par.kind || "full") ? "\n" + kind : "")), hit = await recall(p, key, inst.id);
    if (hit) { x.files.set(inst.id, { id: inst.id, name: hit.name, text: hit.text }); await F.webMsn.keep(hit.name, hit.text); await x.call("cached", { job: j }); return {}; }
    let on = tableOn(x, inst), view = "";
    // a `table.filter` view: the rows it keeps are exported (its text names the rules and the table it was made from)
    if (on.step && base(on.step) === "table.filter" && x.files.get(on.step.id)) { view = x.files.get(on.step.id).text; on = tableOn(x, on.step); }
    const up = on.file && base(on.series) !== "features.mrm" ? x.upstream(x.alignOf(on.series)) : [];
    const sref = (F.refs(inst, "samples")[0] || "").replace(/^file:/, ""), samples = x.S.samplesJson && x.S.samplesJson[sref];
    const files = csv ? [] : await portTexts(x, p, inst, ["annot", "candidates"]);
    if (!on.file || !samples || !files || !await has(p, DIR + on.file)) { await x.call("block", { job: j, by: "platform.computer" }); return {}; }
    await x.call("started", { job: j });
    const t0 = performance.now();
    return detached(x, spec, inst, async () => {
      const [table] = await wholeRead(x, spec, p, [DIR + on.file]), hex = [...new Uint8Array(await crypto.subtle.digest("SHA-256", table))].map(b => b.toString(16).padStart(2, "0")).join("");
      const r = { name: inst.id + (csv ? ".csv" : ".mzTab"), text: await (await p.tableFile({ table, samples, sha: hex, kind, view, paths: up.map((/** @type {any} */ u) => u.path), ...(files.length ? pack(files) : {}) })).text() };
      await F.webMsn.keep(r.name, r.text); await remember(p, key, r);
      x.files.set(inst.id, { id: inst.id, ...r });
      await x.call("finished", { job: j, result: { ms: performance.now() - t0 } });
    });
  };

  /** table.filter: the view of the table of the alignment under the rules the step spells (`table_view_auto` of the `table` .wasm, the Rust `flow run` calls), kept like the MSn results under the key of the job.
   * A table that is not this plan's alignment, or without samples, stays with the computer @param {any} x @param {any} spec @param {any} inst */
  const tableFilter = async (x, spec, inst) => {
    const j = job(spec), p = await kit().getPool(), key = await sha(spec.key), hit = await recall(p, key, inst.id);
    const note = (/** @type {string[]} */ w) => { if (w.length) x.notes.set(inst.id, w.map(k => F.message({ key: k, params: {} })).join(" ")); else x.notes.delete(inst.id); };
    if (hit) { x.files.set(inst.id, { id: inst.id, name: hit.name, text: hit.text }); note(hit.warnings || []); await F.webMsn.keep(hit.name, hit.text); await x.call("cached", { job: j }); return {}; }
    const on = tableOn(x, inst);
    const sref = (F.refs(inst, "samples")[0] || "").replace(/^file:/, ""), samples = x.S.samplesJson && x.S.samplesJson[sref];
    if (!on.file || !samples || !await has(p, DIR + on.file)) { await x.call("block", { job: j, by: "platform.computer" }); return {}; }
    await x.call("started", { job: j });
    const t0 = performance.now(), params = JSON.stringify({ ...F.defaults(inst, F.stepOf(x.S.reg, inst)), ...(inst.params || {}) });
    return detached(x, spec, inst, async () => {
      const r = { name: inst.id + ".json", text: await p.tableView({ table: (await wholeRead(x, spec, p, [DIR + on.file]))[0], samples, params }) };
      // a standard that is only gap filled: the keys `flow run` records (`norm::filled::warnings`)
      const warnings = JSON.parse(await p.ident("table", "table_view_warnings", { text: r.text }));
      await F.webMsn.keep(r.name, r.text); await remember(p, key, { ...r, warnings }); note(warnings);
      x.files.set(inst.id, { id: inst.id, ...r });
      await x.call("finished", { job: j, result: { ms: performance.now() - t0, ...(warnings.length ? { warnings } : {}) } });
    });
  };

  /** the lab list of background ions the calibration check of `tp.link` reads, as the site serves it; empty when it cannot be had (the run then goes without that check) @type {Promise<Uint8Array> | null} */
  let listsP = null;
  const lists = () => listsP || (listsP = fetch(new URL("static/contaminanti.json", document.baseURI)).then(r => (r.ok ? r.arrayBuffer() : Promise.reject(new Error("contaminanti.json")))).then(b => new Uint8Array(b)).catch(() => new Uint8Array(0)));

  /** tp.link@2 (flow-web-tp.js): the hypotheses searched in the series, the proofs on the table of the alignment and the interpretation of the rows, in two calls to the pool (the same Rust as `flow run`); the `.mzfeat`
   * is kept in OPFS under the plan_key of the job. A file of hypotheses or a table that is not this plan's stays with the computer @param {any} x @param {any} spec @param {any} inst */
  const tpLink = async (x, spec, inst) => {
    const j = job(spec), k = kit(), p = await k.getPool(), path = DIR + spec.key + ".tp.mzfeat", notes = DIR + spec.key + ".tp.pairing.json";
    // where each change can be (tp-hypotheses/1), the file `flow run` writes beside the table; empty without a structure of the molecule
    const places = DIR + spec.key + ".tp.hypotheses.json", keepPlaces = (/** @type {string} */ text) => { const id = inst.id === "tpl" ? "" : inst.id + "."; if (text) x.files.set(inst.id + ".hypotheses", { id: inst.id, name: id + "tp-hypotheses.json", text }); };
    // the pairing notes (tp-pairing/1, the `pairing` output) cannot live in the binary `.mzfeat`: a document of their own, shown like the second output of quant.targets
    const keepNotes = (/** @type {string} */ text) => x.files.set(inst.id + ".pairing", { id: inst.id, name: inst.id + ".pairing.json", text });
    if (await has(p, path) && await has(p, notes) && await has(p, places)) { keepNotes(new TextDecoder().decode(await p.fs.read(notes))); keepPlaces(new TextDecoder().decode(await p.fs.read(places))); await x.call("cached", { job: j }); return {}; }
    const t = x.inst(String(F.refs(inst, "table")[0] || "").split(".")[0]) || inst, al = x.alignOf(t), alKey = x.tableKey(t), up = x.upstream(al);
    const inp = F.webTp ? await F.webTp.linkInputs(x, p, inst).catch(/** @param {any} e */ e => { x.errors.set(inst.id, e); return e; }) : null;
    if (inp instanceof Error) { await x.call("started", { job: j }); await fail(x, spec, inst, inp); return {}; }
    if (!inp || !alKey || !up.length) { await x.call("block", { job: j, by: "platform.computer" }); return {}; }
    await x.call("started", { job: j });
    const t0 = performance.now();
    return detached(x, spec, inst, async () => {
      const paths = up.map(u => u.path), [table, ...peaks] = await wholeRead(x, spec, p, [DIR + alKey + ".mzfeat", ...up.map(u => DIR + u.key + ".mzfeatf")]);
      const given = (inst.params || {}).polarity, step = F.stepOf(x.S.reg, inst);
      const made = await p.link({ table, rules: inp.rules, parent: inp.text, structure: inp.structure, hypotheses: inp.hypotheses, samples: inp.samples, recipe: await k.recipeOf(x.plan, x.registry, t, false), polarity: given == null ? NaN : Number(given), minScore: inst.params?.min_score ?? NaN, parentRt: inst.params?.parent_rt ?? NaN, massUnc: inst.params?.mass_unc ?? NaN, contaminants: inst.params?.mass_unc == null ? await lists() : new Uint8Array(0), budgetMb: safeMb(), peaks, paths },
        JSON.stringify({ ...F.defaults(inst, step), ...(inst.params || {}) }), (/** @type {number} */ frac) => { x.call("progress", { job: j, frac }).catch(() => {}); });
      await p.fs.write(path, made.table.slice());
      await p.fs.write(notes, new TextEncoder().encode(made.pairing));
      keepNotes(made.pairing);
      const found = made.products ? await p.ident("molkit", "flow_tp_hypotheses", { input: made.products }) : "";
      await p.fs.write(places, new TextEncoder().encode(found));
      keepPlaces(found);
      await x.call("finished", { job: j, result: { ms: performance.now() - t0 } });
    });
  };

  F.liveJobs = { detections, msnKey, tableOf, portTexts, pack, "tp.generate": tpGenerate, "tp.link": tpLink, "tp.filter": tpPost, "tp.position": tpPost, "tp.network": tpPost, "tp.review": tpPost, "tp.pillars": tpPost, "tp.scheme": tpPost, "tp.chains": tpPost, "tp.dig_lr": tpDig, "export.table_csv": tableExport, "export.mztab": tableExport, "table.filter": tableFilter, "table.drift": (...a) => F.webDrift.run(...a), "table.plausible": (...a) => F.webPlausible.run(...a), "rt.predict": (...a) => F.webRtPredict.run(...a), "features.group": (...a) => F.webGroup.run(...a), "features.companions": (...a) => F.webCompanions.run(...a), "features.union": (...a) => F.webUnion.run(...a), "features.pair": (...a) => F.webPair.run(...a), "tp.suspects": (...a) => F.webTpTable.run(...a), "table.stats": (...a) => F.webStat.run(...a), "table.pca": (...a) => F.webStat.run(...a), "table.kmd": (...a) => F.webStat.run(...a), "table.halogen": (...a) => F.webStat.run(...a), "table.background": (...a) => F.webStat.run(...a), "table.compare": (...a) => F.webStat.run(...a), "table.kinetic_class": (...a) => F.webStat.run(...a), "table.trend": (...a) => F.webStat.run(...a), "table.conditions": (...a) => F.webStat.run(...a), "table.covariate": (...a) => F.webStat.run(...a), "table.removal": (...a) => F.webStat.run(...a), "structure.render": (...a) => F.webStruct.run(...a), "structure.reactivity": (...a) => F.webStruct.run(...a), "structure.moiety": (...a) => F.webStruct.run(...a), "msn.figure": (...a) => F.webStruct.run(...a), "features.estimate": (...a) => F.webEstimate.run(...a), "chrom.transitions": (...a) => F.webTransitions.run(...a), "features.mrm": (...a) => F.webTransitions.mrm(...a), "quant.targets": (...a) => F.webQuantTargets.run(...a), "quant.calibrate": (...a) => F.webQuant.run(...a), "quant.curve": (...a) => F.webQuant.curve(...a), "quant.kinetics": (...a) => F.webQuant.kinetics(...a), "quant.competition": (...a) => F.webQuant.competition(...a), "chrom.uv_peaks": (...a) => F.webUv.run(...a), "export.annotations": (...a) => F.webExportAnnot.run(...a), "export.fbmn_bundle": (...a) => F.webFbmn.run(...a), "quant.semi_estimate": (...a) => F.webSemi.run(...a), "export.inclusion": (...a) => F.webInclusion.run(...a), "spectra.msn_graph": msn, "msn.library_export": msn, "msn.table_export": msn, "spectra.lookup": (...a) => F.webIdent.lookup(...a), "spectra.match": (x, spec, inst) => (inst.algorithm === "tree" ? msn : F.webIdent.match)(x, spec, inst), "spectra.ms2": (...a) => F.webIdent.ms2(...a), "table.match": (...a) => F.webIdent.tableMatch(...a), "formula.ms2": (...a) => F.webIdent.ms2Formula(...a), "annot.level": (...a) => F.webIdent.level(...a), "qc.mass_accuracy": (...a) => F.webQc.run(...a), "features.ms2_link": (...a) => F.webMs2Links.run(...a), "tp.fragscan": (...a) => F.webFragscan.run(...a), "screen.suspects": (...a) => F.webSuspects.run(...a), "annot.regulatory": (...a) => F.webSuspects.regulatory(...a), "spectra.insilico": (...a) => F.webInsilico.run(...a), job, sha, recall, remember, detached, guard, RUN_LOCK, has, raiseBudget, wholeRead, readBudget, holdRead, "spectra.centroid": centroid, "index.mzidx": index, "features.detect": detect, "features.align": align, "features.gapfill": align, DIR, LATEST, fresh, strings, "qc.run_order": (...a) => F.webQcReport.runOrder(...a), "report.methods": (...a) => F.webQcReport.methods(...a) };
})();
