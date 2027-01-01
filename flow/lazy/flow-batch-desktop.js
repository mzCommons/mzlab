// @ts-check
// Flow: the batch of the Flow button in the desktop app. In the app the files and their indexes belong to the native engine and not to the storage of the page, so the groups are run by
// the engine of `mzlab-cli flow batch` (routes `flow/batch/*`, flow_batch.rs) and the results are read from its folder. The page plans with the same facts and the same compiler as the
// site; this file only takes the place of the parts of F.batch that touch the browser: flow-web-batch.js describes each function. No DOM. Docs: docs/agenti/flow-batch.md.
(() => {
  "use strict";
  const F = /** @type {any} */ (globalThis).FLOW, G = /** @type {any} */ (window);
  if (!G.MZLAB_DESKTOP) return;
  const web = F.batch, BASE = /Windows/.test(navigator.userAgent) ? "http://mzlab.localhost/" : "mzlab://localhost/";
  /** the words of a step event of the page for the states of the scheduler */
  const WORDS = /** @type {Record<string, string>} */ ({ running: "running", done: "done", reused: "reused", error: "error", refused: "refused", blocked: "skipped", skipped: "skipped", cancelled: "skipped" });
  const oops = (/** @type {string} */ key, params = {}) => Object.assign(new Error(key), { key, params });
  const call = (/** @type {string} */ op, /** @type {any} */ body) => F.desktopPost("flow/batch/" + op, body || {}).then((/** @type {string} */ t) => ({ text: t, value: JSON.parse(t) }));
  /** @type {any} */ let last = null;
  /** the run that is read: "" is the last batch */ let open = "";
  /** `busy`: the run of the last start */ let running = false, cancelled = false, busy = "";

  /** the plans of a request, made by the compiler of the page; the caller frees it @param {any} q */
  const make = async q => {
    const { lists } = await G.QTOOLS.flowBoot(G.QTOOLS.ctx), steps = JSON.stringify(F.registry(lists).steps);
    return web.own(await F.planWasm.batch(q.files, { ...q, steps, libraries: (q.libraries || []).map((/** @type {any} */ l) => ({ name: l.name, sha256: l.sha256, bytes: l.bytes, kind: l.kind })) }), q);
  };

  /** the estimate before Start: the budget is the one of the engine; how much each detection needs is known to the engine only @param {any} q */
  const preflight = async q => {
    const b = await make(q);
    try {
      const room = (await call("room")).value, json = b.document(room.mb, room.workers, ""), doc = JSON.parse(json);
      return { json, doc, groups: doc.groups.map((/** @type {any} */ g) => ({ group: g.group, state: g.state, ...g.preflight, detect: null, high_mb: room.mb })) };
    } finally { b.free(); }
  };

  /** the bytes of an output, piece by piece: each piece begins with the size of the file @param {string} path under the folder of the batch @param {string} [run] */
  const read = async (path, run = open) => {
    /** @type {Uint8Array | null} */ let all = null;
    for (let at = 0; ;) {
      const r = await fetch(BASE + "rpc", { method: "POST", body: JSON.stringify({ op: "flow/batch/read", run, path, at }) });
      if (r.status !== 200) { const e = await r.json().catch(() => ({})); throw oops(e.error_key || "err.flow.run", e.params); }
      const got = new Uint8Array(await r.arrayBuffer()), size = Number(new DataView(got.buffer).getBigUint64(0, true));
      if (!all) all = new Uint8Array(size);
      all.set(got.subarray(8, 8 + size - at), at);
      at += got.length - 8;
      if (at >= size) return all;
      if (got.length === 8) throw oops("err.flow.run");      // the file became shorter while it was read
    }
  };
  const readText = async (/** @type {string} */ path, /** @type {string} */ run) => new TextDecoder().decode(await read(path, run));

  /** what a group left: the texts its steps wrote, as `F.batch.start` of the site gives them, and its record @param {any} g a group of flowbatch/1 @param {string} run */
  const left = async (g, run) => {
    const none = { group: g.group, files: [], samples: null, record: null };
    if (!g.run) return none;
    const prov = await readText(g.run + "/prov.json", run).catch(() => "");
    if (!prov) return none;
    const made = Object.values(JSON.parse(prov).entity || {}).map((/** @type {any} */ e) => String(e.label || "")), files = [];
    for (const name of new Set(made)) if (/\.(csv|json|mgf|txt|tsv|mzTab|html|svg)$/i.test(name)) await readText(g.run + "/" + name, run).then(text => files.push({ name, text }), () => { /* an input of the run, or a file that failed */ });
    // the workbook of the element classes, as its bytes
    for (const name of new Set(made)) if (/\.classes\.xlsx$/.test(name)) await read(g.run + "/" + name, run).then(text => files.push({ name, text }), () => { /* a file that failed */ });
    return { group: g.group, files, samples: await readText(g.group + "/samples.json", run), record: { prov, run_report: await readText(g.run + "/report.json", run).catch(() => null), plan: await readText(g.run + "/plan.json", run).catch(() => null) } };
  };

  /** the steps whose output the page draws while the run goes on, and the file of the run folder each one leaves */
  const STAGES = /** @type {Record<string, [string, string]>} */ ({ "features.gapfill": ["groups", ".mzfeat"], "tp.link": ["products", ".mzfeat"], "tp.dig_lr": ["dig", ".json"] });

  /** the events of the engine since the last look, for the cards and the bar of the page @param {any} o @param {{ n: number, stages: Map<string, string> | null }} seen @param {string[]} ids @param {Map<string, string>} steps the step of each `group/instance` */
  const tell = async (o, seen, ids, steps) => {
    const list = (await call("events", { since: seen.n })).value;
    seen.n += list.length;
    for (const { group, event: e } of list) {
      const stato = e.kind === "node" ? WORDS[e.state] : "";
      if (stato && o.onEvent) o.onEvent({ passo: e.instance, stato, via: "computer", parte: e.parte || 0, di: e.di || 0, frac: e.frac ?? null, mb: null, modo: null, group, k: ids.indexOf(group), of: ids.length });
      const made = (stato === "done" || stato === "reused") && o.onStage && STAGES[steps.get(group + "/" + e.instance) || ""];
      if (!made || cancelled || !seen.stages) continue;
      // Each group advances independently. A late poll must not restore an earlier stage.
      const stage = made[0], previous = seen.stages.get(group);
      if (previous && (previous !== "groups" || stage === "groups")) continue;
      seen.stages.set(group, stage);
      const current = () => !cancelled && seen.stages?.get(group) === stage;
      o.onStage({ group, stage, read: async () => {
        if (!current()) return null;
        const bytes = await read(group + "/run/" + e.instance + made[1], o.run || "").catch(() => null);
        return current() ? bytes : null;
      } });
    }
  };

  /** @param {any} q @param {{ onEvent?: (e: any) => void, onStage?: (stage: any) => void, run?: string, label?: string, beforeReplace?: () => Promise<void> }} [o] */
  const start = async (q, o = {}) => {
    const run = web.named(o.run || "");
    if (running) throw oops("err.cli.run.busy", { path: web.DIR });
    running = true; cancelled = false; last = { q, run, label: o.label }; busy = run;
    if (!run) open = "";
    const seen = { n: 0, stages: /** @type {Map<string, string> | null} */ (new Map()) };
    let timer = 0, over = false;
    try {
      const b = await make(q), made = Array.from({ length: b.groups() }, (_, k) => JSON.parse(b.group(k))), ids = made.map(g => g.id);
      const steps = new Map(made.flatMap(g => (web.ownOf(q, g)?.plan || g.plan).steps.map((/** @type {any} */ s) => /** @type {[string, string]} */ ([g.id + "/" + s.id, String(s.step).split("@")[0]]))));
      const plans = made.map(g => ({ group: g.id, own: web.ownOf(q, g) })).filter(g => g.own).map(({ group, own }) => ({ group, plan: JSON.stringify(own.plan), texts: own.texts }));
      b.free();
      if (!run) await o.beforeReplace?.();      // as on the site: before the saved batch is replaced
      const follow = async () => { await tell(o, seen, ids, steps).catch(() => { /* the next look tries again */ }); if (!over) timer = window.setTimeout(follow, 300); };
      const job = call("start", { run, label: o.label || "", made: new Date().toISOString(), files: q.files, preset: q.preset || "auto", sets: q.sets || [], tp: q.tp || null, unreadable: q.unreadable || [], plans, libraries: (q.libraries || []).map((/** @type {any} */ l) => ({ name: l.name, sha256: l.sha256, text: l.text, kind: l.kind })) });
      timer = window.setTimeout(follow, 300);
      if (cancelled) call("cancel");
      const { text, value: doc } = await job.finally(() => { over = true; clearTimeout(timer); });
      await tell(o, seen, ids, steps).catch(() => { /* the document says how each file ended */ });
      const groups = [];
      for (const g of doc.groups) groups.push(await left(g, run));
      return { json: text, doc, groups };
    } finally { seen.stages = null; running = false; }
  };

  const signals = async (/** @type {string} */ group, /** @type {string[]} */ files, /** @type {number} */ most) => (await call("signals", { run: busy, group, files, most })).value;
  const cancel = () => { cancelled = true; if (running) call("cancel").catch(() => { /* nothing runs any more */ }); };
  const retry = async (/** @type {any} */ o) => { if (!last) throw oops("err.flow.input.missing", { input: "" }); return start(last.q, { ...o, run: last.run, label: last.label }); };
  const keep = async (/** @type {string} */ path, /** @type {string | null} */ text) => { await call("keep", { run: open, path, text }); };
  const use = (/** @type {string} */ run) => { open = web.named(run); };
  const runs = async () => web.inOrder((await call("runs")).value);
  const forget = async (/** @type {string} */ run) => { await call("forget", { run: web.named(run) }); if (open === run) open = ""; };

  /** as `tables` of the site, with the engine of the app: it is given a table once, by its SHA-256, and opens the indexes by the name of the file */
  const tables = async () => {
    const mod = await import(/* webpackIgnore: true */ new URL("mzfinder/feat-desktop-pool.js", G.QTOOLS.ctx.base).href), engine = mod.createDesktopPool();
    const held = async (/** @type {any} */ a) => {
      if (!JSON.parse(await engine.table("hold", { sha256: a.sha })).held) await engine.table("hold", { sha256: a.sha, base64: G.PIPEQC.base64Of(a.table) });
      return a;
    };
    return {
      files: (await engine.listIdx()).map((/** @type {string} */ name) => ({ name, path: name })),
      pool: {
        rowTraces: async (/** @type {any} */ a) => engine.rowTraces(await held(a)),
        rowWhy: async (/** @type {any} */ a) => engine.rowWhy(await held(a)),
        ms2File: async (/** @type {any} */ a) => engine.ms2File(await held(a)),
        tableFile: async (/** @type {any} */ a) => { await held(a); return G.PIPEX.blobOf(await mod.tableFile({ samples: a.samples, spec: "", sha256: a.sha, polarity: a.pol, export_kind: a.kind })); },
      },
    };
  };

  /** as on the site, from the folder of the run that is read and the files open in Data @param {any} search @param {Map<string, Uint8Array>} files */
  const libraryRows = async (search, files) => {
    const members = [...files].map(([path, bytes]) => /** @type {[string, Uint8Array]} */ (["run/" + path, bytes]));
    const body = G.QTOOLS.guided.package.pack([["prov.json", files.get("prov.json")], ...members]);
    const r = await fetch(BASE + "flow/library-rows?step=" + encodeURIComponent(search.instance) + "&run=" + open, { method: "POST", body });
    if (r.status !== 200) { const e = await r.json().catch(() => ({})); throw oops(e.error_key || "err.flow.run", e.params); }
    return r.text();
  };

  F.batch = { ...web, signals, libraryRows, preflight, start, retry, cancel, running: () => running, read, keep, tables, runs, use, forget };
})();
