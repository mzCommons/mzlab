// @ts-check
// Flow (administrator mode): the live run of «This browser». While the plan is built, the jobs the browser can do start by themselves, file by file, and only the ones a change touches are made again.
// The choice of the jobs is the scheduler of the engine (api/flow/sched/<op>: plan_key, states, `next`); this file sends it the plan on every change (debounce 300 ms), runs the jobs it hands out
// (flow-live-jobs.js), reports started / progress / finished, and derives the events `flow:web-step` of flow-web-run.js from the events of the scheduler. The outputs stay in OPFS, never in
// the scheduler. Loaded late (LATE of flow-tool.js), never on the way to the first draw. English only. Docs: docs/agenti/flow-web.md.
(() => {
  "use strict";
  const F = /** @type {any} */ (globalThis).FLOW, G = /** @type {any} */ (window);
  const TERMINAL = new Set(["done", "reused", "error", "refused", "blocked", "skipped", "cancelled"]);
  const WEB = /** @type {Record<string, string>} */ ({ waiting: "waiting", ready: "waiting", paused: "waiting", stale: "waiting", running: "running", done: "done", reused: "reused", error: "error", refused: "refused", blocked: "skipped", skipped: "skipped", cancelled: "skipped" });
  const kit = () => F.runners.web.kit;
  const base = (/** @type {any} */ inst) => String(inst.step).split("@")[0];
  /** true when this browser does the step (the MSn search in a library is for the `tree` algorithm only) */
  const here = (/** @type {any} */ inst) => kit().KNOWN.includes(base(inst)) && (base(inst) !== "spectra.match" || inst.algorithm === "tree" || !!F.webIdent);
  const budgetMb = () => Number(G.MZLAB_RUST && G.MZLAB_RUST.budgetMb) || 0;
  /** @type {any} */ let x = null;
  // the two switches of the bar: Live (the plan is followed and its jobs start by themselves, on by default) and the user's Pause
  const LIVE_KEY = "mzlab.flow.live";
  let following = true, held = false;
  try { following = localStorage.getItem(LIVE_KEY) !== "0"; } catch (_) { /* private mode: Live stays on */ }

  /** one live session: the plan sent, the items (one per .mzidx), the keys and the states the scheduler reported @param {any} S */
  const session = S => ({
    S, plan: S.plan, items: /** @type {any[]} */ ([]), ok: false, q: Promise.resolve(), seq: 0, sent: "", keys: new Map(), nodes: new Map(), info: new Map(), errors: new Map(), notes: new Map(), last: new Map(),
    running: new Map(), observing: new Map(), waitingInput: new Set(), made: new Map(), memAsk: new Map(), allowed: new Set(), loading: new Map(), listeners: new Set(), log: /** @type {any[]} */ ([]), logFrom: 0,
    waitingProfile: new Set(), waitingSource: new Set(), files: new Map(), pooled: 0, peak: 0, pumping: /** @type {any} */ (null), again: false, waiters: /** @type {(() => void)[]} */ ([]), started: 0, starting: /** @type {Promise<void> | null} */ (null), turn: Promise.resolve(), tick: new Map(), registry: null, drainSoon: 0,
  });

  /** one request to the scheduler; an `{error_key, params}` reply is thrown @param {string} op @param {any} [body] */
  const raw = async (op, body) => {
    const t = await (await fetch("api/flow/sched/" + op, { method: "POST", body: JSON.stringify(body || {}) })).text(), v = t ? JSON.parse(t) : null;
    if (v && typeof v === "object" && !Array.isArray(v) && v.error_key) throw Object.assign(new Error(v.error_key), { key: v.error_key, params: v.params || {} });
    return v;
  };
  /** a new scheduler for the plan `text` when the engine worker was replaced: the old jobs stop, the states are read from 0, OPFS is found again by plan_key; inside the queue, so `raw` @param {any} x @param {string} text */
  const relive = async (x, text) => {
    for (const key of x.running.keys()) kit().poolIfAny()?.cancelJob(key);
    for (const m of [x.running, x.memAsk, x.observing, x.keys, x.nodes, x.waitingInput, x.waitingProfile, x.waitingSource, x.allowed]) m.clear();
    Object.assign(x, { seq: 0, pooled: 0, sent: text }); view()?.clear();
    await raw("new", { plan: JSON.parse(text), registry: x.registry, version: String(G.MZLAB_VERSION || ""), identities: x.ids });
    if (!following || held) await raw("pause");
  };
  /** @param {any} x @param {string} op @param {any} [body] one call to the scheduler; the calls go one after the other, and a change is followed by a read of the events */
  const call = (x, op, body) => {
    // a retired session never speaks to the scheduler again: the one of the new plan answers on the same address
    const gone = () => Object.assign(new Error("err.flow.cancelled"), { key: "err.flow.cancelled", params: {} });
    if (x.retired) return Promise.reject(gone());
    const go = x.q.then(async () => {
      if (x.retired) throw gone();      // retired while this call waited behind another one
      try { return await raw(op, body); }
      catch (/** @type {any} */ e) {
        // the engine worker was replaced (recycler, cancel of a copy, fault): its scheduler is gone and `new` was sent once; make it again and go on
        if (e.key !== "err.flow.sched" || !x.started || op === "new" || op === "drop") throw e;
        await relive(x, op === "update" ? JSON.stringify(body.plan) : x.sent);
        return op === "update" ? [] : raw(op, body);
      }
    });
    x.q = go.catch(() => {});
    if (!["events", "nodes", "jobs", "next", "rev"].includes(op)) { clearTimeout(x.drainSoon); x.drainSoon = setTimeout(() => drain(x).catch(() => {}), 0); }
    return go;
  };

  const jk = (/** @type {any} */ j) => `${j.instance}|${j.item ?? ""}`;
  const jobOf = (/** @type {string} */ k) => { const at = k.indexOf("|"), item = k.slice(at + 1); return { instance: k.slice(0, at), item: item === "" ? null : item }; };
  const instOf = (/** @type {any} */ x, /** @type {string} */ id) => x.plan.steps.find((/** @type {any} */ s) => s.id === id);

  /** the event `flow:web-step` of the runner, kept in the log of the session too @param {any} x @param {any} ev */
  const emitWeb = (x, ev) => {
    x.log.push(ev);
    for (const f of x.listeners) f(ev);
    document.dispatchEvent(new CustomEvent("flow:web-step", { detail: ev }));
  };

  /** an event of the scheduler for a card becomes the event of the runner of the page: the same words, the memory the step asks for and the file k of n @param {any} x @param {any} n */
  const fromNode = (x, n) => {
    const inst = instOf(x, n.instance);
    // a plan just replaced (a template over the default plan) keeps its session until `replan`: its late events are not news of the plan on the screen
    if (!inst || x.retired || !x.S.plan.steps.some((/** @type {any} */ s) => s.id === n.instance)) return;
    const known = here(inst), memory = n.state === "blocked" && [...x.memAsk.values()].some((/** @type {any} */ a) => a.spec.instance === n.instance);
    const stato = memory ? "blocked" : WEB[n.state] || "waiting", info = x.info.get(n.instance) || {};
    const note = n.note;
    const ev = { passo: n.instance, stato, via: known ? "browser" : "computer", parte: n.parte || 0, di: n.di || 0, mb: base(inst) === "features.detect" ? x.peak || null : info.mb ?? null, modo: info.modo ?? null, ...(note ? { note } : {}) };
    const was = x.last.get(n.instance), frac = stato === "running" && typeof n.frac === "number" ? n.frac : null;
    // the part of a file already read moves only the page that waits for the run: the log and the document keep one event for each change of state
    if (frac !== null) for (const f of x.listeners) f({ ...ev, frac });
    if (was && was.stato === ev.stato && was.parte === ev.parte && was.di === ev.di && was.mb === ev.mb && was.note === ev.note) return;
    // the last file counted before the end, as the runner of a plan has always reported
    if (stato === "done" && was && was.stato === "running" && was.parte < ev.di) { const last = { ...was, parte: ev.di }; x.last.set(n.instance, last); emitWeb(x, last); }
    x.last.set(n.instance, ev);
    if (ev.mb) view()?.memory(n.instance, ev.mb);
    emitWeb(x, ev);
  };

  /** @param {any} x @param {any} e one event flowlive/1 */
  const onEvent = (x, e) => {
    if (e.kind === "job" && e.key) x.keys.set(jk(e), e.key);
    if (e.kind === "job" && (e.state === "done" || e.state === "reused" || e.state === "error")) { x.allowed.delete(jk(e)); if (e.state !== "error" && F.webProv && F.webProv.warm) F.webProv.warm(x, e); }
    // the warnings of a step that ended (`x.notes`, set by its executor) go with its card: the scheduler keeps only the state
    if (e.kind === "node" && (e.state === "done" || e.state === "reused") && x.notes.has(e.instance)) e.note = x.notes.get(e.instance);
    if (e.kind === "node") { x.nodes.set(e.instance, e); fromNode(x, e); }
  };
  const view = () => F.liveView;
  const wake = (/** @type {any} */ x) => { const w = x.waiters.splice(0); for (const f of w) f(); };
  /** the events of the scheduler since the last read @param {any} x */
  const drain = async x => {
    const list = await call(x, "events", { since: x.seq });
    for (const e of list) { x.seq = Math.max(x.seq, e.seq); onEvent(x, e); }
    if (list.length) { view()?.ingest(list); wake(x); }
  };

  /** the plan the scheduler works on: the plan of the page with the placeholder scan input replaced by one input per .mzidx of OPFS (or loading in Data), as `runPlanFromData` does for the app;
   * `ids` = what identifies each input (size and date of its index) @param {any} S @param {any} x */
  const build = async (S, x) => {
    // `S.only`: the files of a group of a batch (flow-web-batch.js), whose plan already names them; `left`: the open files the page kept out of the group on the canvas
    const left = S.only ? [] : F.leftOut(S).map(F.inData), stemOf = (/** @type {string} */ n) => n.replace(/\.[^.]+$/, "");
    const mine = (/** @type {string} */ stem) => { const is = (/** @type {string} */ n) => { const d = F.inData(n); return d === stem || stemOf(d) === stem; }; return S.only ? S.only.some(is) : !left.some(is) && !F.isRefused(stem); };
    const files = (await kit().listIdx()).filter((/** @type {any} */ f) => mine(f.name.replace(/\.mzidx$/, ""))), plan = JSON.parse(JSON.stringify(S.plan)), open = S.only ? S.only.map(F.inData) : typeof E !== "undefined" && Array.isArray(E.files) ? E.files.filter((/** @type {any} */ f) => !f?._pre).map((/** @type {any} */ f) => String(f && f.file || "").split("#")[0]) : []; const given = [...S.only || [], ...plan.inputs.map((/** @type {any} */ i) => i.name)], called = (/** @type {string} */ file) => given.find(n => F.inData(n) === file) || F.diskOf(file);      // the name the plan has for the file
    // `mode`: how Data classed the file (profile | centroid | mixed), the base of the choice of the centroid step; `cen`: the index of its centroids, when Data holds one
    const modeOf = (/** @type {string} */ n) => { const f = (typeof ST !== "undefined" && Array.isArray(ST.files) ? ST.files : []).find((/** @type {any} */ g) => g.name === n); return f && f.spectrum_mode ? String(f.spectrum_mode) : ""; };
    // `size`: its bytes, for the room the centroid copy needs
    const sizeOf = (/** @type {string} */ n) => { const f = (typeof ST !== "undefined" && Array.isArray(ST.files) ? ST.files : []).find((/** @type {any} */ g) => g.name === n); return { size: f && f.size || 0 }; };
    const items = files.map((/** @type {any} */ f) => { const stem = f.name.replace(/\.mzidx$/, ""), file = open.find((/** @type {string} */ n) => n && (n === stem || stemOf(n) === stem)) || stem + ".mzML"; return { input: called(file), file, stem, idx: f, cen: f.cen || null, mode: modeOf(file), ...sizeOf(file) }; });
    for (const stem of x.loading.keys()) if (mine(stem) && !items.some((/** @type {any} */ i) => i.stem === stem)) items.push({ input: called(stem + ".mzML"), file: stem + ".mzML", stem, idx: null, cen: null, mode: modeOf(stem + ".mzML"), ...sizeOf(stem + ".mzML") });
    // the files in the order of the plan's scan inputs, the order `flow run` aligns them in (a file the plan does not name follows, by name: the sort is stable)
    const named = plan.inputs.filter((/** @type {any} */ i) => i.type === "raw" || i.type === "mzml").map((/** @type {any} */ i) => i.name);
    // a file is the plan's input by its name, or by its stem (the index of a file is named after the file with or without its extension)
    const rank = (/** @type {any} */ i) => { const k = named.findIndex((/** @type {string} */ n) => n === i.input || n === i.stem || stemOf(n) === i.stem || stemOf(n) === stemOf(i.stem)); return k < 0 ? named.length : k; };
    items.sort((a, b) => rank(a) - rank(b));
    // an MSn step reads the infusion open in Data, not the first file of the series: its key follows that file
    const infusion = (() => { try { return F.runPlanFromData(S).names[0]; } catch (_) { return ""; } })(), msnSteps = F.webMsn ? F.webMsn.STEPS : [];
    const scan = plan.inputs.filter((/** @type {any} */ i) => i.type === "raw" || i.type === "mzml"), first = scan[0];
    if (items.length && first && !S.only) {
      const refs = items.map((/** @type {any} */ i) => "file:" + i.input);
      plan.inputs.splice(plan.inputs.indexOf(first), 1, ...items.map((/** @type {any} */ i) => ({ name: i.input, sha256: "", type: first.type })));
      // the other scan inputs the plan already names are among the items now: each file once
      plan.inputs = plan.inputs.filter((/** @type {any} */ i, /** @type {number} */ k, /** @type {any[]} */ all) => !(i.type === first.type && all.findIndex((/** @type {any} */ j) => j.name === i.name && j.type === i.type) !== k));
      for (const s of plan.steps) for (const [port, v] of Object.entries(s.in || {})) {
        const list = [].concat(/** @type {any} */ (v)), at = list.indexOf("file:" + first.name);
        if (at < 0) continue;
        const many = (F.stepOf(S.reg, s) || { in: {} }).in[port]?.many;
        s.in[port] = many ? [...new Set([...list.slice(0, at), ...refs, ...list.slice(at + 1)])] : msnSteps.includes(base(s)) && refs.includes("file:" + infusion) ? "file:" + infusion : refs[0];
      }
    }
    F.withReadings(plan);
    return { plan, items, ids: Object.fromEntries(items.map((/** @type {any} */ i) => [i.input, i.idx ? `${i.idx.key}:${i.mode}` : "loading"])) };
  };

  /** the surface the executors use (flow-live-jobs.js) @param {any} x */
  const surface = x => {
    x.call = (/** @type {string} */ op, /** @type {any} */ body) => call(x, op, body);
    x.jk = jk;
    x.item = (/** @type {string | null} */ name) => x.items.find((/** @type {any} */ i) => i.input === name);
    x.inst = (/** @type {string} */ id) => instOf(x, id);
    // the index a file's peaks are found on: its centroids when the plan centroids and the file is in profile, else the index of Data
    x.profile = (/** @type {any} */ it) => !!it && (it.mode === "profile" || it.mode === "mixed");
    x.hasCentroid = () => x.plan.steps.some((/** @type {any} */ i) => base(i) === "spectra.centroid");
    x.source = (/** @type {any} */ it) => (it && x.profile(it) && x.hasCentroid() ? it.cen : it && it.idx);
    // a profile file with no centroid step and no «run on profile» written in the plan is not detected: the user chooses
    x.profileHeld = (/** @type {any} */ it) => x.profile(it) && !x.hasCentroid() && x.plan.profile !== "as_is";
    x.alignOf = (/** @type {any} */ inst) => {
      if (base(inst) !== "features.gapfill") return inst;
      const ref = [].concat(/** @type {any} */ (inst.in.table || []))[0];
      return instOf(x, String(ref).split(".")[0]) || inst;
    };
    // the steps that read an output of `id`; the gap fillings of an alignment, in the order of the plan
    x.readers = (/** @type {string} */ id) => x.plan.steps.filter((/** @type {any} */ s) => Object.values(s.in || {}).flat().some(r => String(r).split(".")[0] === id));
    x.fillers = (/** @type {any} */ al) => x.readers(al.id).filter((/** @type {any} */ s) => base(s) === "features.gapfill");
    // an alignment only gap fillings read keeps no table of its own: it makes the one of its first filling (the pool aligns and fills in one call)
    x.onlyFilled = (/** @type {any} */ al) => base(al) === "features.align" && x.readers(al.id).length > 0 && x.readers(al.id).every((/** @type {any} */ s) => base(s) === "features.gapfill");
    // the OPFS key of the table an alignment, a gap filling or an MRM table step keeps (each its own, as `flow run` writes one file per step), null for anything else
    x.tableKey = (/** @type {any} */ inst) => (inst && ["features.align", "features.gapfill", "features.mrm"].includes(base(inst)) && !x.onlyFilled(inst) ? x.keys.get(jk({ instance: inst.id, item: null })) || null : null);
    // the detections an alignment reads, in the order of the items: [{ key, path }]
    x.upstream = (/** @type {any} */ al) => {
      const ids = [...new Set(Object.values(al.in || {}).flat().map(String).filter(r => !r.startsWith("file:")).map(r => r.split(".")[0]))], out = /** @type {any[]} */ ([]);
      for (const it of x.items) for (const id of ids) { const key = x.keys.get(`${id}|${it.input}`); const src = x.source(it); if (key && src) out.push({ key, path: src.path }); }
      return out;
    };
  };

  /** one at a time per session: sending a plan, and picking jobs up to their claim (`started`). A plan that changed in between gave the job a new key while its executor went on with the old one: the
   * result was kept under the old key and the scheduler took the new one for done (`err.flow.lineage` in the alignment). What a job computes after its claim is outside: the scheduler cancels it.
   * @template T @param {any} x @param {() => Promise<T>} fn @returns {Promise<T>} */
  const alone = (x, fn) => { const go = x.turn.then(fn); x.turn = go.catch(() => {}); return go; };

  /** starts what the scheduler offers while the pool has a free worker; the instant jobs (reused, waiting for a file) do not take a place @param {any} x */
  /** a plan names scan inputs (raw or mzML); a library-only plan does not and needs no file of Data @param {any} plan */
  const scans = plan => plan.inputs.some((/** @type {any} */ i) => i.type === "raw" || i.type === "mzml");
  const step = async x => {
    for (let guard = 0; guard < 64; guard++) if (!await alone(x, () => pick(x))) return;
  };
  /** one round of `step`: true when jobs were handed out @param {any} x */
  const pick = async x => {
    if (!x.ok || x.stopped || (!x.items.length && scans(x.plan))) return false;
    const p = await kit().getPool(), free = Math.max(0, p.limit - x.pooled);
    p.onJob = (/** @type {any} */ e) => progress(x, e.job, e.frac);
    p.onProgress = (/** @type {any} */ e) => { if (e.phase === "detect") x.peak = Math.max(x.peak, e.memMB || 0); };
    if (!free) return false;
    const specs = await call(x, "next", { slots: free, mem_mb: budgetMb() || 1e9, mb_default: 0 });
    if (!specs.length) return false;
    for (const spec of specs) {
      const inst = instOf(x, spec.instance), exec = inst && F.liveJobs[base(inst)], key = jk(spec);
      if (x.running.has(key)) continue;
      if (!exec) { await call(x, "block", { job: { instance: spec.instance, item: spec.item }, by: "platform.computer" }); continue; }
      let r = /** @type {any} */ ({});
      try { r = await exec(x, spec, inst); } catch (e) {
        const err = /** @type {any} */ (e);
        x.errors.set(inst.id, err);
        await call(x, "started", { job: { instance: spec.instance, item: spec.item } }).catch(() => {});
        await call(x, "finished", { job: { instance: spec.instance, item: spec.item }, result: { error_key: err.key || "error.featWorker", params: F.liveJobs.strings(err.params) } }).catch(() => {});
      }
      if (r.done) {
        x.pooled++;
        x.running.set(key, r.done);
        r.done.catch(() => {}).then(() => { x.pooled--; x.running.delete(key); return drain(x); }).catch(() => {}).then(() => { wake(x); return pump(x); });
      }
    }
    return true;
  };
  /** @param {any} x */
  const pump = x => {
    if (x.pumping) { x.again = true; return x.pumping; }
    x.pumping = (async () => { try { do { x.again = false; await step(x); } while (x.again); } catch (_) { /* a call failed: the next change starts it again */ } finally { x.pumping = null; } })();
    return x.pumping;
  };

  /** progress of a job at most four times a second @param {any} x @param {string} key @param {number} frac */
  const progress = (x, key, frac) => {
    const now = performance.now();
    if (now - (x.tick.get(key) || 0) < 250 && frac < 1) return;
    x.tick.set(key, now);
    call(x, "progress", { job: jobOf(key), frac }).catch(() => {});
  };

  /** the index of a file Data was loading is now in OPFS: the job that watched it ends, the one that waited for the file goes on @param {any} x */
  const settleIndex = async x => {
    for (const [key, spec] of [...x.observing]) { const it = x.item(spec.item); if (it && it.idx) { x.observing.delete(key); await call(x, "finished", { job: jobOf(key), result: { ms: 0 } }); } }
    for (const key of [...x.waitingInput]) { const it = x.item(jobOf(key).item); const inst = instOf(x, jobOf(key).instance); if (it && inst && (base(inst) === "features.detect" ? x.source(it) : it.idx)) { x.waitingInput.delete(key); await call(x, "unblock", { job: jobOf(key) }); } }
    for (const key of [...x.waitingProfile]) { const it = x.item(jobOf(key).item); if (!it || !x.profileHeld(it)) { x.waitingProfile.delete(key); await call(x, "unblock", { job: jobOf(key) }); } }
    for (const key of [...x.waitingSource]) {
      const it = x.item(jobOf(key).item), rb = await G.MZLAB_RUST_READY, c = it && rb && rb.flowCentroid && rb.flowCentroid.can ? await rb.flowCentroid.can(it.file) : null;
      if (!it || (c && (c.source || c.have))) { x.waitingSource.delete(key); await call(x, "unblock", { job: jobOf(key) }); }
    }
    for (const [stem] of [...x.loading]) if (x.items.some((/** @type {any} */ i) => i.stem === stem && i.idx)) x.loading.delete(stem);
  };

  /** the first plan of the session: a new scheduler @param {any} x @param {{ plan: any, items: any[], ids: Record<string, string> }} b @param {string} text */
  const first = async (x, b, text) => {
    if (!x.registry) x.registry = JSON.parse(JSON.stringify(x.S.reg.steps));
    view()?.clear();
    await call(x, "new", { plan: JSON.parse(text), registry: x.registry, version: String(G.MZLAB_VERSION || ""), identities: b.ids });
    x.started = 1; x.sent = text; x.ok = true; x.ids = b.ids;
    if (!following || held) await call(x, "pause");
    for (const inst of b.plan.steps) emitWeb(x, { passo: inst.id, stato: "waiting", via: here(inst) ? "browser" : "computer", parte: 0, di: 0, mb: null, modo: null });
  };

  /** @param {any} x @param {{ plan: any, items: any[], ids: Record<string, string> }} b */
  const send = async (x, b) => {
    // a centroid copy made while the list of the files was being read is not in the list: without it the detection of that file would wait for a file that is there
    for (const it of b.items) it.cen ||= x.made.get(it.stem) || null;
    x.plan = b.plan; x.items = b.items;
    const text = JSON.stringify(F.exportPlan(b.plan));
    // one `new` per session: a second replan while the first `new` is in flight (Run and the debounced change of opening Flow) would start a second scheduler
    // whose events count again from 0, below `x.seq`, so their reads would miss them (a step done in the scheduler but never reported done)
    if (!x.started && x.starting) { await x.starting; return send(x, b); }
    if (!x.started) {
      x.starting = first(x, b, text);
      try { await x.starting; } finally { x.starting = null; }
      return;
    }
    // a changed fingerprint (an index that was loading is now in OPFS) re-keys the jobs only at the next `update`, even when the plan text is the same
    let rekey = false;
    for (const [name, id] of Object.entries(b.ids)) if (x.ids[name] !== id) { await call(x, "set_identity", { name, text: id }); rekey = true; }
    x.ids = b.ids;
    if (text === x.sent && !rekey) return;
    x.sent = text;
    for (const c of await call(x, "update", { plan: JSON.parse(text) })) {
      const key = jk(c);
      x.memAsk.delete(key); x.observing.delete(key); x.waitingInput.delete(key); x.waitingProfile.delete(key); x.waitingSource.delete(key);
      kit().poolIfAny()?.cancelJob(key);
    }
  };

  /** reads the plan again and tells the scheduler what changed @param {any} x */
  const replan = async x => {
    await alone(x, async () => {
      x.made.clear();
      await send(x, await build(x.S, x));
      await settleIndex(x);
      await drain(x);
    });
    await pump(x);
  };

  /** a session whose plan was replaced by another: its jobs in the pool are stopped (they would hold workers for a result nobody reads) and it can no longer call the scheduler or start a job
   * @param {any} old */
  const retire = old => {
    old.retired = true; old.ok = false;
    const pool = kit().poolIfAny();
    if (pool) for (const key of old.running.keys()) pool.cancelJob(key);
    old.memAsk.clear(); old.observing.clear(); old.waitingInput.clear(); old.waitingProfile.clear(); old.waitingSource.clear();
    wake(old);
  };

  /** the live session of the plan of S: made on the first call; null when this browser cannot (a phone, no OPFS) @param {any} S @param {boolean} force */
  const attach = async (S, force) => {
    const R = F.runners.web;
    if (!R.available() || (!force && R.small())) return null;
    if (x && x.S !== S) retire(x);
    if (!x || x.S !== S) { x = session(S); surface(x); }
    const live = x;
    if (!live.started) await replan(live);
    return live;
  };

  // ------------------------------------------------------------------ run
  const outputsKept = async (/** @type {any} */ x) => {
    const p = await kit().getPool(), D = F.liveJobs.DIR;
    for (const j of await call(x, "jobs")) {
      if (j.state !== "done" && j.state !== "reused") continue;
      const inst = instOf(x, j.instance), id = inst && base(inst), key = id === "features.detect" ? x.keys.get(jk(j)) : x.tableKey(inst);
      if (!key) continue;
      if (!await F.liveJobs.has(p, D + key + (id === "features.detect" ? ".mzfeatf" : ".mzfeat"))) return false;
    }
    return true;
  };
  /** a new scheduler for the same plan: what was kept in OPFS is found again by its plan_key, what is gone is made again @param {any} x */
  const restart = async x => {
    await call(x, "drop");
    Object.assign(x, { started: 0, seq: 0, ok: false, sent: "", pooled: 0, nodes: new Map() });
    view()?.clear();
    x.keys.clear(); x.memAsk.clear(); x.allowed.clear();
    await replan(x);
  };

  /** the record of the run of `x` (prov/1, run-report/2) for the plans of the base chain; a failure of it never fails the run. `x.S.keep` (the batch: flow-web-batch.js) is given the outputs of the steps, `x.record` keeps the record of a run that ends in an error @param {any} x */
  const recordOf = async (/** @type {any} */ x) => x.record = F.webProv ? await F.webProv.record(x, /** @type {any[]} */ (await call(x, "jobs")), x.S.keep).catch((/** @type {any} */ e) => { console.warn("record of the run:", e && e.key || e && e.message || e); return null; }) : null;
  const refused = (/** @type {any} */ x, /** @type {string} */ instance) => x.errors.get(instance) || Object.assign(new Error("error.featMemory"), { key: "error.featMemory", params: {} });
  /** the error of a run that ended without its table: the first step of the plan that is blocked, and why @param {any} x */
  const notMade = x => {
    const inst = x.plan.steps.find((/** @type {any} */ i) => x.nodes.get(i.id)?.state === "blocked"), e = inst && x.nodes.get(inst.id);
    if (!inst) return Object.assign(new Error("err.flow.blocked"), { key: "err.flow.blocked", params: {} });
    const jobs = view().jobsOf(inst.id).filter((/** @type {any} */ j) => j.state === "blocked"), files = jobs.filter((/** @type {any} */ j) => j.item).map((/** @type {any} */ j) => j.item), by = (jobs[0] || e).blocked_by || "";
    return Object.assign(new Error("err.flow.blocked"), { key: "err.flow.blocked", params: { step: F.nameOf(base(inst))[0], file: files.join(", "), blocked_by: by, why: by === "input.missing" ? "" : view().look(jobs[0] || e).title } });
  };
  /** the page asks to use more memory for the blocked alignments, detections and groupings; the user answers once per phase, and only here (never in the middle of an edit) @param {any} x @param {any} o */
  const answerAsks = async (x, o) => {
    /** @type {Map<string, boolean>} */ const answers = new Map();   // one answer per phase for the jobs blocked together (the detections of several files)
    for (const [key, a] of [...x.memAsk]) {
      const high = kit().highMb(), q = a.err.params || {}, budget = Number(q.budget_mb) || kit().safeMb(), job = jobOf(key), fase = a.fase || q.fase || "align";
      if (!answers.has(fase)) answers.set(fase, o.askMore ? !!await o.askMore({ fase, stima_mb: a.est.mb, budget_mb: budget, libero_mb: Number(q.libero_mb) || budget, high_mb: high }) : false);
      const ok = answers.get(fase);
      x.memAsk.delete(key);
      if (ok) x.allowed.add(key);
      await call(x, "unblock", { job });
      if (!ok) {
        x.errors.set(a.spec.instance, a.err);
        await call(x, "started", { job });
        await call(x, "finished", { job, result: { error_key: "error.featMemory", params: F.liveJobs.strings(a.err.params) } });
      }
    }
    await drain(x); await pump(x);
  };

  // The session keeps previous outputs for reuse. Never pair a fresh target list with old measurements.
  const currentFiles = (/** @type {any} */ live, /** @type {any[]} */ nodes) => {
    const files = new Map(live.files), ready = new Set(nodes.filter(n => n.state === "done" || n.state === "reused").map(n => n.instance));
    const unavailable = new Set();
    for (const i of live.plan.steps) if (base(i) === "features.union" && !ready.has(i.id)) unavailable.add(i.id + ".targets");
    for (const i of live.plan.steps) {
      const kind = base(i);
      if (kind === "table.kinetic_class") {
        const params = { ...F.defaults(i, F.stepOf(live.S.reg, i), true), ...i.params };
        if (!ready.has(i.id) || params.columns !== "on") files.delete(i.id + ".features");
      } else if (kind === "features.union" || kind === "quant.targets") {
        if (ready.has(i.id) && !(kind === "quant.targets" && unavailable.has(F.refs(i, "targets")[0]))) continue;
        files.delete(i.id);
        files.delete(i.id + (kind === "features.union" ? ".union" : ".log"));
      }
    }
    return files;
  };

  /** runs the plan of S in the live session: starts it if it is not running, and resolves when every step this browser can do is done or reused. Resolves with { steps, table, llm }, rejects with {key, params}
   * @param {any} S @param {{ onEvent?: (e: any) => void, askMore?: (i: any) => Promise<boolean> }} [opts] */
  const runGuarded = async (S, opts = {}) => {
    const o = { askMore: G.mzlabAskMore, ...opts }; S.ran = true;      // a plan that was run stays on the canvas (flow-button-canvas.js)
    const live = await attach(S, true);
    // Run is a request to get the plan done: it follows the plan again and goes on if it was paused
    if (live && live.ok && (!following || held)) { following = true; held = false; await hold(live); }
    if (!live || !live.ok) throw Object.assign(new Error("err.flow.input.missing"), { key: "err.flow.input.missing", params: {} });
    live.record = null;
    await replan(live);
    // a plan with no scan input (a library lookup, a model) needs no file of Data: only a plan that names scan inputs waits for them
    if (!live.items.length && scans(S.plan)) throw Object.assign(new Error("err.flow.input.missing"), { key: "err.flow.input.missing", params: {} });
    if (!await outputsKept(live)) await restart(live);
    // Run is a new request: an MSn step that failed (the engine refused, the file was not open) and a job that found no room in the browser are tried again, the other failures wait for a change of the plan
    for (const j of await call(live, "jobs")) {
      const inst = instOf(live, j.instance), msn = inst && F.webMsn?.STEPS.includes(base(inst)) && ["error", "refused", "cancelled"].includes(j.state);
      if (msn || (inst && j.state === "error" && j.error_key === "flow.start.no.space")) await call(live, "retry", { job: { instance: j.instance, item: j.item ?? null } });
    }
    // what happened since the last run is reported again to this run; with nothing new, every finished step is reused
    // only the steps of the current plan: the log also holds the events of a plan that was replaced (the default plan before a template)
    const hist = live.log.slice(live.logFrom).filter((/** @type {any} */ ev) => instOf(live, ev.passo));
    /** @type {Map<any, any>} */ let filesByKey;
    if (o.onEvent) live.listeners.add(o.onEvent);
    try {
      if (hist.length) for (const ev of hist) { if (o.onEvent) o.onEvent(ev); document.dispatchEvent(new CustomEvent("flow:web-step", { detail: ev })); }
      else for (const n of await call(live, "nodes")) { const inst = instOf(live, n.instance); if (inst) emitWeb(live, { passo: n.instance, stato: n.state === "done" || n.state === "reused" ? "reused" : WEB[n.state] || "waiting", via: here(inst) ? "browser" : "computer", parte: n.di, di: n.di, mb: null, modo: "reused" }); }
      let before = "";
      for (;;) {
        await pump(live); await drain(live);
        if (live.stopped) { if (!live.running.size) { await Promise.resolve(live.planMade).catch(() => {}); break; } await new Promise(res => { live.waiters.push(res); setTimeout(res, 500); }); continue; }
        const nodes = /** @type {any[]} */ (await call(live, "nodes")), pending = nodes.filter(n => !TERMINAL.has(n.state)), seen = JSON.stringify(nodes.map(n => n.state));
        if (live.memAsk.size && !live.running.size) { await answerAsks(live, o); continue; }
        if (!pending.length && !live.running.size) break;
        // nothing runs, nothing is watched and nothing changed since the last look: what is left waits for something outside (a file, a click)
        if (!live.running.size && !live.observing.size && !live.pumping && seen === before) break;
        before = seen;
        await new Promise(res => { live.waiters.push(res); setTimeout(res, 5000); });
      }
      const finalNodes = /** @type {any[]} */ (await call(live, "nodes"));
      const bad = finalNodes.find(n => n.state === "error" || n.state === "refused");
      // a run that failed keeps its record too, as `flow run` writes prov.json with the error of the step
      if (bad) { await recordOf(live); throw refused(live, bad.instance); }
      filesByKey = currentFiles(live, finalNodes);
    } finally { live.listeners.delete(o.onEvent); }
    live.logFrom = live.log.length;
    // the table of the first alignment, or of its first gap filling when only fillings read it
    const al = S.plan.steps.find((/** @type {any} */ i) => base(i) === "features.align"), key = al && live.tableKey(live.onlyFilled(al) ? live.fillers(al)[0] : al);
    const pool = key ? await kit().getPool() : null, path = F.liveJobs.DIR + key + ".mzfeat";
    // the table was not made: a step before it waits for something outside the run, and that is the cause to tell
    if (pool && !await F.liveJobs.has(pool, path)) { await recordOf(live); throw notMade(live); }
    const table = pool ? await pool.fs.read(path) : null;
    const record = await recordOf(live);
    // a run launched by the assistant keeps who launched it (llm of prov/1: S.llmRef = {log_sha256, turn, provider, model, level})
    return { record, steps: S.plan.steps.map((/** @type {any} */ i) => i.id), table, filesByKey, files: S.plan.steps.flatMap((/** @type {any} */ i) => filesOf(filesByKey, live, i.id)), llm: S.llmRef || null };
  };

  /** `runGuarded` while this tab holds the run folder: a second tab is refused with err.cli.run.busy (flow-live-jobs.js) @param {any} S @param {any} [opts] */
  const run = (S, opts) => F.liveJobs.guard(() => runGuarded(S, opts));

  /** The current output of a step, or its per-file outputs in expanded live plan order.
   * @param {Map<any, any>} files @param {any} live @param {string} id */
  const filesOf = (files, live, id) => {
    const one = files.get(id), inputs = /** @type {any[]} */ (live.plan.inputs || []);
    return one ? [one] : inputs.map(f => files.get(id + "|" + f.name)).filter(Boolean);
  };

  /** Cancel of a batch: no job of the session of S starts after this and the ones in the pool lose their worker, whose memory goes with it; `run` then ends with what was done @param {any} S */
  const stop = S => {
    if (!x || x.S !== S) return;
    x.stopped = true;
    const pool = kit().poolIfAny();
    if (pool) for (const key of x.running.keys()) pool.cancelJob(key);
    wake(x);
  };
  /** forgets the session of S: what it made stays in OPFS @param {any} S */
  const close = S => { if (x && x.S === S) { retire(x); x = null; } };

  /** the estimate of the alignment when every detection of the live session is kept in OPFS, else null @param {any} S */
  const preflight = async S => {
    const live = x && x.S === S && x.ok ? x : null, al = live && S.plan.steps.find((/** @type {any} */ i) => base(i) === "features.align");
    if (!live || !al) return null;
    const up = live.upstream(al), p = await kit().getPool();
    if (!up.length || up.length < live.items.length) return null;
    const stored = [];
    for (const u of up) { const path = F.liveJobs.DIR + u.key + ".mzfeatf"; if (!await F.liveJobs.has(p, path)) return null; stored.push(await p.fs.read(path)); }
    return kit().stima(stored, await kit().recipeOf(S.plan, live.registry, al));
  };

  // ------------------------------------------------------------------ the controls of the bar
  const said = () => document.dispatchEvent(new CustomEvent("flow:live-ctl"));
  /** the scheduler starts jobs only while the plan is followed and the user has not paused @param {any} live */
  const hold = async live => {
    if (!live || !live.ok) return;
    const go = following && !held;
    await call(live, go ? "resume" : "pause");
    await drain(live);
    if (go) await pump(live);
    said();
  };
  const setHeld = async (/** @type {boolean} */ on) => { held = on; await hold(x); said(); };
  const setLive = async (/** @type {boolean} */ on) => {
    following = on;
    try { localStorage.setItem(LIVE_KEY, on ? "1" : "0"); } catch (_) { /* private mode */ }
    if (on) change();
    await hold(x); said();
  };
  /** the user agrees to more memory (the only question the live run asks) */
  const runNow = async () => { if (x && x.memAsk.size) await answerAsks(x, { askMore: G.mzlabAskMore }); };

  // ------------------------------------------------------------------ events of the page
  /** @type {any} */ let timer = 0;
  const change = () => {
    clearTimeout(timer);
    if (!following) return;
    timer = setTimeout(async () => {
      // a batch owns the session while it runs: the plan of the page is followed again when it ends
      const S = F.batch && F.batch.running() ? x && x.S : /** @type {any} */ (document.querySelector(".flx-list"))?.__flow;
      if (!S) return;
      try { if (x && x.S === S) await replan(x); else await attach(S, false); } catch (_) { /* the plan cannot be scheduled yet: the next change tries again */ }
    }, 300);
  };
  document.addEventListener("flow:changed", change); window.addEventListener("mzlab-load-failed", change);      // the second: a file Data did not read leaves the run
  // the index Data builds: the watching job shows its progress, and the file is found when it is in OPFS
  window.addEventListener("mzlab-index", (/** @type {any} */ e) => {
    const d = e.detail || {}, stem = String(d.name || "").replace(/\.[^.]+$/, "");
    if (!x || !stem) return;
    const was = x.loading.has(stem);
    x.loading.set(stem, d.frac || 0);
    for (const [key, spec] of x.observing) { const it = x.item(spec.item); if (it && it.stem === stem) progress(x, key, Math.min(0.99, d.frac || 0)); }
    if (!was || d.frac >= 1) change();
  });
  /** how Data classed a file of the live session (profile | centroid | mixed), or "" @param {string} name */
  const modeOf = name => { const it = x && x.ok ? x.item(name) : null; return it ? it.mode : ""; };
  /** the words of the card «Centroid spectra»: how many files are ready and why (centroided earlier, already centroided); "" for another card or before any file is listed @param {string[]} ids */
  const centroidNote = ids => {
    if (!x || !x.ok || !x.items.length || !ids.some(id => { const i = instOf(x, id); return i && base(i) === "spectra.centroid"; })) return "";
    const n = x.items.length, mode = x.items.filter((/** @type {any} */ i) => i.mode), done = mode.filter((/** @type {any} */ i) => x.profile(i) && i.cen).length, already = mode.filter((/** @type {any} */ i) => !x.profile(i)).length;
    return F.liveView.centroidWords(n, mode.length, done, already);
  };
  F.live = { stepOf: id => { const i = x && instOf(x, id); return i ? base(i) : ""; }, isCentroidStep: id => { const i = x && instOf(x, id); return !!i && base(i) === "spectra.centroid"; }, modeOf, centroidNote, run, stop, close, preflight, attach, change, state: () => x, following: () => following, held: () => held, setLive, setHeld, runNow, active: () => !!(x && x.ok) };
  change();
})();
