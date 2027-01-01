// @ts-check
// Flow: the batch of the Flow button in this browser (`mzlab-cli flow batch` on the site). The groups, which files go on after a failure and the bytes of `flowbatch/1` are
// `FlowBatch` of the `flowplan` .wasm (mzlab_core::flow::batch, the code of the CLI); the steps of a group run in the live session (flow-live.js), so the budget, the slabs and the
// cache of OPFS are the ones of a run of the Flow page. No DOM and no text for the user. Docs: docs/agenti/flow-batch.md.
//   F.batch.fromData(names?)     the files open in Data as { files, unreadable }
//   F.batch.roles(files)         gives them the roles set in the sample table; true when one changed
//   F.batch.preflight(request)   before Start: { doc, json, groups: [{ group, files, input_mb, budget_mb, workers, align, detect, high_mb }] }, nothing is run or written
//   F.batch.start(request, o)    runs it: { doc, json, groups: [{ group, files, record }] }; o = { onEvent, onStage, askMore }
//   F.batch.retry(o)             the last request again: only the missing work is done
//   F.batch.cancel()             no job starts any more, the running ones stop and their workers are closed; start() then resolves with the groups `stopped`
//   F.batch.signals(group, files, most)   while it runs: the strongest signals of the files already read
//   F.batch.running()
// Runs kept side by side (a start without `run` replaces the last batch, these stay until they are forgotten):
//   F.batch.start(request, { run, label, ... })   the results go to the run `run` (small letters, digits, - and _); `label` is the text of the user for it
//   F.batch.runs()               the kept runs, the oldest first: [{ run, label, made, done }]; `made` is an ISO time, `done` false when the run did not end
//   F.batch.use(run)             `read`, `keep` and `libraryRows` work on this run, "" is the last batch; a batch that runs is not touched
//   F.batch.forget(run)          deletes it (the steps other runs share stay)
// request = { files, unreadable?, preset?, libraries?: [{ name, sha256, bytes, text, kind? }] (`kind`: `suspects` or `lists`), sets?: ["INSTANCE.NAME=VALUE"], plans?: [{ plan, texts }] }
// `plans` are the plans changed on the canvas (`flow batch --plan`): each runs as it is for the group that has its files; `texts` are its other inputs by name (sample list, molecule, libraries)
(() => {
  "use strict";
  const F = /** @type {any} */ (globalThis).FLOW, G = /** @type {any} */ (window);
  const ROOT = "mzlab/flow/", RUNS = ROOT + "runs/";
  /** where a run is: the folder of `flow batch`, and beside it where its detections are. "" is the last batch @param {string} run */
  const at = run => run ? { out: RUNS + run + "/out/", stored: RUNS + run + "/detections.json" } : { out: ROOT + "batch/", stored: ROOT + "batch.detections.json" };
  const kit = () => F.runners.web.kit;
  const enc = (/** @type {string} */ s) => new TextEncoder().encode(s);
  const base = (/** @type {any} */ inst) => String(inst.step).split("@")[0];
  const oops = (/** @type {string} */ key, params = {}) => Object.assign(new Error(key), { key, params });
  /** the request of the last start, the session of the group that runs and whether Cancel was asked */
  /** @type {any} */ let last = null;
  /** @type {{ S: any, group?: string, cancelled: boolean, stored: Record<string, string>, run: string, at: { out: string, stored: string } } | null} */ let now = null;
  /** the run that is read */ let open = "";
  /** @param {string} run */
  const named = run => { if (run && !/^[a-z0-9][a-z0-9_-]{0,63}$/.test(run)) throw oops("err.file.notAccepted", { name: run }); return run; };

  /** @type {Promise<any> | null} */ let regP = null;
  /** the registry of the steps the Flow page uses */
  const registry = () => regP || (regP = G.QTOOLS.flowBoot(G.QTOOLS.ctx).then((/** @type {any} */ b) => F.registry(b.lists)).catch((/** @type {any} */ e) => { regP = null; throw e; }));
  /** the memory of one job and how many run at once, as `preflight` of flowbatch/1 names them */
  const room = async () => { const r = G.MZLAB_RUST; return { mb: r ? Number(r.budgetMb || (r.choice && r.choice.mb)) || 0 : 0, workers: (await kit().getPool()).limit }; };
  /** the index of a file in OPFS, by its name or its stem @param {any[]} list @param {string} called */
  const indexOf = (list, called) => { const name = F.inData(called); return list.find(f => f.name === name + ".mzidx") || list.find(f => f.name === name.replace(/\.[^.]+$/, "") + ".mzidx"); };

  /** the items of a file open in Data @param {string} called */
  const itemsOf = called => { const name = F.inData(called); return (typeof E !== "undefined" && Array.isArray(E.files) ? /** @type {any[]} */ (E.files) : []).filter(i => i && !i._pre && !i.gone && String(i.file || "").split("#")[0] === name); };
  /** the role of an item of Data, as the engine calls it; "" when it has none @param {any} i */
  const roleOf = i => !i.role ? "" : SAMPLES_DOC.kindOf(i) === "sample" && i.time === 0 ? "t0" : SAMPLES_DOC.kindOf(i);
  /** the role and the minutes the name of each file says by itself, asked once. Without the other names: the files that are left can be too few to show a series */
  const NAMED = /** @type {Map<string, { role: string, time: number | null }>} */ (new Map());
  /** @param {string[]} names */
  const nameThem = async names => {
    const todo = names.filter(n => !NAMED.has(n));
    if (!todo.length) return;
    const doc = await fetch("api/samples/propose", { method: "POST", body: JSON.stringify({ alone: true, files: todo.map(name => ({ name, sha256: "", kind: "" })) }) }).then(r => r.json()).catch(() => null);
    for (const s of doc?.samples || []) NAMED.set(s.file, { role: roleOf({ ...s, role: s.kind, time: s.time_min }), time: s.time_min ?? null });
  };
  /** the time of the table for a sample, when it is not the one of its name: minutes, null for none, undefined when there is nothing to say @param {any[]} items @param {number | null} named */
  const timeOf = (items, named) => {
    const all = [...new Set(items.filter(i => roleOf(i) === "sample").map(i => i.time ?? null))];
    return all.length !== 1 || all[0] === named || (all[0] !== null && named !== null && Math.abs(all[0] - named) < 1e-6) ? undefined : all[0];
  };
  /** Gives each file the role and the time set in the sample table. A file with full scan and MS2 is two items, and Data itself writes "sample": the item with another role speaks for the file.
   * When the table says what the name says, has no role or has two that disagree, the engine reads the name, and tells when it is in doubt. @param {any[]} files @returns {boolean} whether one changed */
  const roles = files => {
    let changed = false;
    for (const f of files) {
      const items = itemsOf(f.name), all = [...new Set(items.map(roleOf))], set = all.filter(r => r && r !== "sample"), named = NAMED.get(f.name);
      const said = set.length === 1 ? set[0] : all.filter(Boolean).length === 1 ? all.filter(Boolean)[0] : "", role = said === named?.role ? "" : said;
      const time = said === "sample" ? timeOf(items, named?.time ?? null) : undefined;
      if ((f.role || "") === role && f.time_min === time) continue;
      changed = true;
      if (role) f.role = role; else delete f.role;
      if (time === undefined) delete f.time_min; else f.time_min = time;
    }
    return changed;
  };
  /** the files open in Data with the facts `flow auto` groups them by: what the engine says of each (every item of a file, as `file info` lists them) @param {string[]} [names] */
  const fromData = async names => {
    const items = typeof E !== "undefined" && Array.isArray(E.files) ? /** @type {any[]} */ (E.files).filter(f => !f?._pre) : [], rows = typeof ST !== "undefined" && Array.isArray(ST.files) ? /** @type {any[]} */ (ST.files) : [];
    const list = await kit().listIdx(), files = /** @type {any[]} */ ([]), unreadable = [], seen = new Set(), work = /** @type {Promise<void>[]} */ ([]);
    /** @param {string} name @param {any} f @param {number} at its place in the list */
    const read = async (name, f, at) => {
      const disk = F.diskOf(name), row = rows.find(r => r.name === name) || {}, idx = indexOf(list, name);
      const src = idx ? await kit().ask({ op: "source", paths: [idx.path] }).catch(() => null) : null;      // the source the index was made from: SHA-256 and size
      const sha256 = (src && src.sha256) || f.sha256 || row.sha256 || "", hr = (/** @type {any} */ i) => [i.prof1, i.prof2].some(q => !!(q && q.hr));      // as `is_hr` of the engine: a file opened in Data has no field of its own for it
      const mine = itemsOf(name).map(info => ({ info: { ...info, sha256 }, hr: hr(info) }));
      const doc = enc(JSON.stringify({ files: [{ samples: [{ acquired: await F.startOf(name), items: { items: mine } }] }] }));
      files[at] = await F.planWasm.facts({ name: disk, kind: /\.mzml$/i.test(disk) ? "mzml" : "raw", bytes: (src && src.size) || row.size || -1, info: doc });
      files[at].container = /** @type {any} */ (globalThis).MZLAB_LR?.sourceOf?.(name) || "";      // the samples of one .wiff: its size counts once
    };
    for (const f of items) {
      const name = String(f && f.file || "").split("#")[0];
      if (!name || f.gone || seen.has(name) || (names && !names.some(n => F.inData(n) === name))) continue;
      work.push(read(name, f, seen.size));
      seen.add(name);
    }
    await Promise.all(work);
    await nameThem(files.map(f => f.name));
    roles(files);
    for (const n of names || []) if (!seen.has(F.inData(n))) unreadable.push({ file: n, detail: "not open in Data" });
    return { files, unreadable };
  };

  /** the polarity a step of the plan writes @param {any} plan @param {string} step */
  const side = (plan, step) => plan.steps.find((/** @type {any} */ s) => s.step.startsWith(step + "@"))?.params?.polarity;
  /** Files of both polarities are in two groups, and only their plans write the polarity of the estimate (`write_polarity` of flow/auto_plan.rs): there a plan of the user must read the same one.
   * @param {any} mine the plan of the user @param {any} plan the one of the group */
  const sameSide = (mine, plan) => { const p = side(plan, "features.estimate"); return p === undefined || p === (side(mine, "features.estimate") ?? side(mine, "features.detect")); };
  /** the plan of the user for a group: the one that reads one of its files @param {any} q @param {{ files: string[], plan: any }} g */
  const ownOf = (q, g) => (q.plans || []).find((/** @type {any} */ o) => o.plan.inputs.some((/** @type {any} */ i) => g.files.includes(i.name)) && sameSide(o.plan, g.plan));
  /** @param {any} plan @param {string} type */
  const inputOf = (plan, type) => (plan.inputs.find((/** @type {any} */ i) => i.type === type) || {}).name;
  /** gives the groups of `b` the plans of the user @param {any} b @param {any} q */
  const own = (b, q) => {
    for (let k = 0; q.plans && k < b.groups(); k++) {
      const o = ownOf(q, JSON.parse(b.group(k)));
      if (o) b.use_plan(k, JSON.stringify(o.plan), o.texts[inputOf(o.plan, "samples")]);
    }
    return b;
  };
  /** the batch of a request: the groups of the engine @param {any} q */
  const make = async q => own(await F.planWasm.batch(q.files, { preset: q.preset, tp: q.tp, sets: q.sets, unreadable: q.unreadable, steps: JSON.stringify((await registry()).steps), libraries: (q.libraries || []).map((/** @type {any} */ l) => ({ name: l.name, sha256: l.sha256, bytes: l.bytes, kind: l.kind })) }), q);
  /** @param {any} b @param {string[]} written */
  const answer = async (b, written) => { const r = await room(), json = b.document(r.mb, r.workers, written.join("\n")); return { json, doc: JSON.parse(json) }; };

  /** the estimate before Start: the `preflight` of each group as flowbatch/1 writes it and the largest detection (`detect`: { file, mb, via }), read from the headers of the indexes @param {any} q */
  const preflight = async q => {
    const b = await make(q), reg = await registry();
    try {
      const a = await answer(b, []), list = await kit().listIdx(), groups = [];
      for (let k = 0; k < b.groups(); k++) {
        const g = JSON.parse(b.group(k)), det = g.plan.steps.find((/** @type {any} */ s) => base(s) === "features.detect");
        /** @type {any} */ let most = null;
        const recipe = det ? await kit().recipeOf(g.plan, reg.steps, det) : "";
        await Promise.all((det ? g.files : []).map(async (/** @type {string} */ file, /** @type {number} */ at) => {
          const idx = indexOf(list, file), est = idx ? await kit().stimaDetect(idx.cen || idx, recipe, a.doc.groups[k].preflight.budget_mb).catch(() => null) : null;
          if (est && (!most || est.mb > most.mb || (est.mb === most.mb && at < most.at))) most = { file, mb: est.mb, via: est.via, at };      // the first of two equal ones, whichever answers first
        }));
        if (most) delete most.at;
        groups.push({ group: g.id, state: a.doc.groups[k].state, ...a.doc.groups[k].preflight, detect: most, high_mb: kit().highMb() });
      }
      return { ...a, groups };
    } finally { b.free(); }
  };

  /** the memory the alignment of the session asked for (`mem` of prov/1, worked out on the stored detections as `flow run` does) or null @param {any} x */
  const alignMem = async x => {
    const al = x.plan.steps.find((/** @type {any} */ i) => base(i) === "features.align"), up = al ? x.upstream(al) : [];
    if (!up.length || !x.items.length) return null;
    const first = x.source(x.items[0]).path;
    const m = x.facts?.get(al.id) || await kit().ask({ op: "meta", budgetMb: (await room()).mb, paths: [first, first, ...up.map((/** @type {any} */ u) => u.path)], stored: up.map((/** @type {any} */ u) => F.liveJobs.DIR + u.key + ".mzfeatf"), plan: JSON.stringify(F.exportPlan(x.plan)), registry: JSON.stringify(x.registry), instance: al.id });
    return m.mem || null;
  };

  /** what the run of the session left, as `FlowBatch.report` reads it: the failed jobs (a file that waits for its data counts as failed), the steps this browser does not do, the alignment
   * @param {any} x @param {any} err what `F.live.run` threw */
  const passOf = async (x, err) => {
    const jobs = x && x.started ? await x.call("jobs").catch(() => []) : [], errors = [], undone = [];
    // a step that reads the whole group in one job names the file it stopped at in its error
    const named = (/** @type {any} */ j) => { const f = j.params && j.params.file; return x.S.only.includes(f) ? f : null; };
    const waits = (/** @type {string} */ k) => x.waitingInput.has(k) || x.waitingSource.has(k) || x.waitingProfile.has(k);
    for (const j of jobs) {
      if ((j.state === "error" || j.state === "refused") && j.error_key !== "err.flow.cancelled") errors.push({ instance: j.instance, file: j.item || named(j), error_key: j.error_key === "error.featMemory" ? "error.memoryBudget" : j.error_key, params: F.liveJobs.strings(j.params) });      // the pool renames the refusal of the engine: the document keeps the name of the CLI
      if (j.state !== "blocked") continue;
      const key = waits(x.jk(j)) ? "err.flow.input.missing" : "err.flow.unavailable";
      if (j.item) errors.push({ instance: j.instance, file: j.item, error_key: key }); else undone.push({ instance: j.instance, error_key: key });
    }
    const stopped = !!(now && now.cancelled);
    if (err && !errors.length && !stopped) errors.push({ instance: "", file: null, error_key: err.key || "error.featWorker" });
    // the memory of the alignment is said when it ran, as the CLI does: a step after it can fail (the search of a molecule that is absent)
    const al = x && x.plan.steps.find((/** @type {any} */ i) => base(i) === "features.align"), ready = !stopped && !!al && jobs.some((/** @type {any} */ j) => j.instance === al.id && (j.state === "done" || j.state === "reused"));
    return { errors, undone, stopped, align: ready ? await alignMem(x).catch(() => null) : null };
  };

  /** takes the folder `path` of OPFS away: what an earlier run left there is not of this one @param {string} path */
  const empty = async path => {
    const parts = path.split("/").filter(Boolean), name = String(parts.pop());
    try {
      let d = await navigator.storage.getDirectory();
      for (const s of parts) d = await d.getDirectoryHandle(s);
      await d.removeEntry(name, { recursive: true });
    } catch (e) { if (!e || /** @type {any} */ (e).name !== "NotFoundError") throw e; }
  };

  /** the files of the group's run folder in OPFS, as `flow run` names them: the table and the texts of the steps; their paths under the folder of the batch. `kept`: the names the record has written already
   * @param {any} x @param {string} id @param {Set<string>} kept */
  const save = async (x, id, kept) => {
    const p = await kit().getPool(), OUT = /** @type {any} */ (now).at.out, dir = id + "/run/", out = [];
    const files = [...x.files.values()].filter(f => typeof f.text === "string" || f.text instanceof Uint8Array);
    for (const inst of x.plan.steps) {
      const link = base(inst) === "tp.link" && x.keys.get(x.jk({ instance: inst.id, item: null }));      // the same rows with what the TP search says of each
      const key = link || x.tableKey(inst), from = key ? F.liveJobs.DIR + key + (link ? ".tp.mzfeat" : ".mzfeat") : "";
      if (!key || !await F.liveJobs.has(p, from)) continue;
      if (!kept.has(inst.id + ".mzfeat")) await p.fs.write(OUT + dir + inst.id + ".mzfeat", (await p.fs.read(from)).slice());
      out.push(dir + inst.id + ".mzfeat");
    }
    for (const f of files) {
      if (!kept.has(f.name)) await p.fs.write(OUT + dir + f.name, typeof f.text === "string" ? enc(f.text) : f.text.slice());
      out.push(dir + f.name);
    }
    // the detections stay in the store of the live session, one copy for every run that uses them: beside the folder, where each one is under the name `flow run` gives it (`read`)
    const det = x.plan.steps.find((/** @type {any} */ i) => base(i) === "features.detect"), stored = /** @type {any} */ (now).stored;
    for (const { input } of det ? x.items : []) {
      const key = x.keys.get(x.jk({ instance: det.id, item: input }));
      if (key) stored[`${dir}det-${String(input).replace(/\.[^.]+$/, "")}.mzfeatf`] = key;
    }
    await p.fs.write(/** @type {any} */ (now).at.stored, enc(JSON.stringify(stored)));
    return { paths: out, files };
  };

  /** what makes the folder of the group a saved run, where `flow batch` writes it: the record beside the files of the steps, the samples and the molecule one folder up. A stopped run, or one
   * with a step the record does not cover, has no record @param {string} id @param {any} g @param {any} record */
  const saveRecord = async (id, g, record) => {
    const { fs } = await kit().getPool(), OUT = /** @type {any} */ (now).at.out, run = OUT + id + "/run/";
    const put = async (/** @type {string} */ path, /** @type {string | null} */ text) => { if (text) await fs.write(path, enc(text)); };
    await put(OUT + id + "/samples.json", g.samples);
    await put(OUT + id + "/parent.json", g.parent || null);
    await put(run + "plan.json", record && record.plan);
    await put(run + "report.json", record && record.run_report);
    await put(run + "prov.json", record && record.prov);
  };

  /** Offer a temporary reader only to the current pass. Never put preview data
   * in progress events, the batch record or the export folder.
   * @param {any} S @param {string} group @param {any} notify */
  const stages = (S, group, notify) => {
    let latest = 0;
    return (/** @type {any} */ ev) => {
      if (!notify || (ev.stato !== "done" && ev.stato !== "reused")) return;
      const x = F.live.state();
      if (!x || x.S !== S || !now || now.cancelled || now.S !== S) return;
      const inst = x.inst(ev.passo);
      if (!inst) return;
      const step = base(inst);
      const order = step === "tp.link" || step === "tp.dig_lr" ? 2 : step === "features.gapfill" ? 1 : 0;
      if (order <= latest) return;
      // tp.dig_lr gives a text (tpd.json), the other stages a table kept in OPFS
      const dig = step === "tp.dig_lr", key = dig ? "" : order === 2 ? x.keys.get(x.jk({ instance: inst.id, item: null })) : x.tableKey(inst);
      if (dig ? !x.files.get(inst.id) : !key) return;
      latest = order;
      const path = F.liveJobs.DIR + key + (order === 2 ? ".tp.mzfeat" : ".mzfeat");
      const current = () => latest === order && now && !now.cancelled && now.S === S && F.live.state() === x;
      const read = async () => {
        if (!current()) return null;
        if (dig) return enc(x.files.get(inst.id).text);
        const pool = await kit().getPool();
        if (!current()) return null;
        const bytes = await pool.fs.read(path);
        return current() ? bytes.slice() : null;
      };
      // A preview failure must not interrupt scheduling or delay the final record.
      Promise.resolve().then(() => current() && notify({ group, stage: dig ? "dig" : order === 2 ? "products" : "groups", read })).catch(() => {});
    };
  };

  /** runs group `k`, again without the files that failed while there are some @param {any} b @param {number} k @param {any} q @param {any} o */
  const runGroup = async (b, k, q, o) => {
    const reg = await registry(), done = { paths: /** @type {string[]} */ ([]), files: /** @type {any[]} */ ([]) }, me = /** @type {any} */ (now), OUT = me.at.out;
    if (!b.begin(k)) return { ...done, record: null, samples: null };
    for (;;) {
      const g = JSON.parse(b.group(k));
      const texts = Object.fromEntries((q.libraries || []).map((/** @type {any} */ l) => [l.name, l.text]));
      const parents = g.parent ? { "parent.json": g.parent } : {}, mine = ownOf(q, g);      // the TP steps read the molecule from `parents`, as the parent card writes it
      if (mine) {
        Object.assign(texts, mine.texts, { [inputOf(mine.plan, "samples")]: g.samples });
        for (const i of mine.plan.inputs) if (i.type === "structure" && mine.texts[i.name]) parents[i.name] = g.parent = mine.texts[i.name];
      }
      const kept = /** @type {Set<string>} */ (new Set()), fs = (await kit().getPool()).fs;
      // every output the record names is written as it is hashed: the folder holds the bytes the record tells of
      const keep = async (/** @type {string} */ name, /** @type {{ text?: string | Uint8Array, path?: string }} */ from) => {
        await fs.write(OUT + g.id + "/run/" + name, from.path ? (await fs.read(from.path)).slice() : typeof from.text === "object" ? from.text.slice() : enc(from.text || ""));
        kept.add(name);
      };
      const S = { plan: g.plan, reg, only: g.files, samplesJson: { ...texts, "samples.json": g.samples, ...parents }, parents, problems: [], redraw: () => {}, keep };
      me.S = S; me.group = g.id;
      await empty(OUT + g.id);      // also of the pass before this one, which had the files that failed
      /** @type {any} */ let err = null;
      const preview = stages(S, g.id, o.onStage);
      if (!me.cancelled) try { await F.live.run(S, { askMore: o.askMore || G.mzlabAskMore, onEvent: (/** @type {any} */ ev) => { preview(ev); if (o.onEvent) o.onEvent({ ...ev, group: g.id, k, of: b.groups() }); } }); } catch (e) { err = e; }
      const s = F.live.state(), x = s && s.S === S ? s : null;
      try {
        const again = b.report(k, JSON.stringify(await passOf(x, err)));
        if (again) continue;
        const over = x && !me.cancelled, record = over && x.record || null, saved = over ? await save(x, g.id, kept) : done;
        await saveRecord(g.id, g, record);
        return { ...saved, record, samples: g.samples };
      } finally { F.live.close(S); }
    }
  };

  /** the tables of both polarities joined, where the batch has them (`pairs` of flowbatch/1); the paths written. A pairing that fails leaves the groups as they are @param {any} b @param {any} p the pool @param {any} me */
  const pair = async (b, p, me) => {
    const out = [], OUT = me.at.out;
    for (const t of JSON.parse(b.twins())) {
      if (me.cancelled) { b.twins_failed(t.csv, "err.flow.cancelled"); continue; }
      try {
        const [pos, neg] = await Promise.all([t.pos, t.neg].map(async path => (await p.fs.read(OUT + path)).slice()));
        const doc = await p.ident("flowtab", "flow_pair", { params: JSON.stringify(t.params), posName: t.pos, negName: t.neg, pos, neg });
        await p.fs.write(OUT + t.csv, enc(JSON.parse(doc).csv));
        await p.fs.write(OUT + t.doc, enc(doc));
        out.push(t.csv, t.doc);
      } catch (e) {
        let key = "";
        try { key = JSON.parse(String(e)).error_key; } catch (_) { /* not an error of the engine */ }
        b.twins_failed(t.csv, key || /** @type {any} */ (e)?.key || "err.flow.run");
      }
    }
    return out;
  };

  /** @param {any} q @param {{ onEvent?: (e: any) => void, onStage?: (stage: any) => void, askMore?: (i: any) => Promise<boolean>, run?: string, label?: string, beforeReplace?: () => Promise<void> }} [o] */
  const start = async (q, o = {}) => {
    const run = named(o.run || ""), where = at(run), OUT = where.out;
    if (now) throw oops("err.cli.run.busy", { path: now.at.out });
    const me = now = { S: null, cancelled: false, stored: {}, run, at: where }, L = G.LAVORI, off = L ? L.hold("flow") : () => {};
    last = { q, run, label: o.label };
    if (!run) open = "";
    /** @type {any} */ let b = null;
    try {
      if (!F.live) await F.whenLate;
      return await F.liveJobs.guard(async () => {
        b = await make(q);
        if (!run) await o.beforeReplace?.();
        await empty(OUT);      // with batch.json: while the run goes on, and if the page closes, nothing tells of groups that are no longer there
        const written = [], groups = [], p = await kit().getPool();
        if (run) await p.fs.write(RUNS + run + "/run.json", enc(JSON.stringify({ label: o.label || "", made: new Date().toISOString() })));
        for (let k = 0; k < b.groups(); k++) {
          if (me.cancelled) { b.unreached(k); continue; }
          const id = JSON.parse(b.group(k)).id, made = await runGroup(b, k, q, o);
          written.push(...made.paths);
          groups.push({ group: id, files: made.files, samples: made.samples, record: made.record });
        }
        written.push(...await pair(b, p, me));
        const a = await answer(b, written);
        await p.fs.write(OUT + "batch.json", enc(a.json));
        return { ...a, groups };
      });
    } finally { now = null; off(); if (b) b.free(); if (F.live) F.live.change(); }
  };

  const cancel = () => { if (!now) return; now.cancelled = true; if (now.S && F.live) F.live.stop(now.S); };
  const retry = async (/** @type {any} */ o) => { if (!last) throw oops("err.flow.input.missing", { input: "" }); return start(last.q, { ...o, run: last.run, label: last.label }); };

  /** the strongest signals (`signals/1`, `most` at most) of files of the group that runs, null for a file not read yet @param {string} group @param {string[]} files @param {number} most */
  const signals = async (group, files, most) => {
    const x = F.live && F.live.state(), det = now && x && x.S === now.S && now.group === group && x.plan.steps.find((/** @type {any} */ s) => base(s) === "features.detect");
    if (!det) return [];
    const p = await kit().getPool();
    return Promise.all(files.map(async item => {
      const key = x.keys.get(x.jk({ instance: det.id, item })), path = F.liveJobs.DIR + key + ".mzfeatf";
      return key && await F.liveJobs.has(p, path) ? kit().ask({ op: "signals", paths: [], stored: [path], most }) : null;
    }));
  };

  /** the bytes of an output of the run that is read, a detection from the store of the live session @param {string} path under its folder */
  const read = async path => {
    const { fs } = await kit().getPool(), { out, stored } = at(open);
    const key = /\/det-[^/]+\.mzfeatf$/.test(path) && JSON.parse(new TextDecoder().decode(await fs.read(stored)))[path];
    return fs.read(key ? F.liveJobs.DIR + key + ".mzfeatf" : out + path);
  };
  /** what the page keeps beside a table of the run that is read, null takes it away @param {string} path @param {string | null} text */
  const keep = async (path, text) => { const { fs } = await kit().getPool(), { out } = at(open); await (text ? fs.write(out + path, enc(text)) : fs.remove(out + path)); };
  const use = (/** @type {string} */ run) => { open = named(run); };

  /** the oldest first; two of the same time by their name @param {{ run: string, made: string }[]} list */
  const inOrder = list => list.sort((a, b) => a.made < b.made ? -1 : a.made > b.made ? 1 : a.run < b.run ? -1 : 1);
  const runs = async () => {
    const list = /** @type {{ run: string, label: string, made: string, done: boolean }[]} */ ([]);
    /** @type {any} */ let d = await navigator.storage.getDirectory();
    try { for (const s of RUNS.split("/").filter(Boolean)) d = await d.getDirectoryHandle(s); } catch (_) { return list; }      // none was kept yet
    for await (const [run, h] of d.entries()) {
      if (h.kind !== "directory") continue;
      // a card that is damaged hides no result
      const card = await h.getFileHandle("run.json").then((/** @type {any} */ f) => f.getFile()).then((/** @type {any} */ f) => f.text()).then(JSON.parse).catch(() => ({}));
      const done = await h.getDirectoryHandle("out").then((/** @type {any} */ o) => o.getFileHandle("batch.json")).then(() => true, () => false);
      list.push({ run, label: String(card?.label || ""), made: String(card?.made || ""), done });
    }
    return inOrder(list);
  };
  /** @param {string} run */
  const forget = async run => {
    if (!named(run)) throw oops("err.file.notAccepted", { name: run });
    if (now && now.run === run) throw oops("err.cli.run.busy", { path: now.at.out });
    await empty(RUNS + run);
    if (open === run) open = "";
  };

  /** what reads a table together with the scans: the pool, and the indexes of the open files `[{ name, path }]` */
  const tables = async () => ({ pool: await kit().getPool(), files: await kit().listIdx() });

  /** The spectra a search of a saved run read, made again from the indexes of the open files (`flow report --lib` does the same with those of the run folder); "" when a table, the samples or
   * an index with the bytes of the record is not there. `search` is one of `flow_library_needs`. @param {any} search @param {Map<string, Uint8Array>} files the members of its package */
  const libraryRows = async (search, files) => {
    const { rows } = search, table = files.get(rows.table), samples = files.get(rows.samples), p = await kit().getPool(), list = await kit().listIdx(), paths = [];
    if (!table || !samples) return "";
    for (const { name, sha256 } of rows.indexes) {
      const idx = indexOf(list, name);
      let found = "";
      for (const f of idx ? [idx, idx.cen] : []) if (!found && f && (await kit().ask({ op: "sha", paths: [f.path] })).sha256 === sha256) found = f.path;
      if (!found) return "";
      paths.push(found);
    }
    return p.ident("table", "table_match_rows", { table: table.slice(), samples: new TextDecoder().decode(samples), params: JSON.stringify(rows.params), sha: rows.table_sha256, paths });
  };

  F.batch = { signals, libraryRows, fromData, roles, preflight, own, ownOf, sameSide, start, retry, cancel, read, keep, tables, running: () => !!now, runs, use, forget, named, inOrder, DIR: at("").out };
})();
