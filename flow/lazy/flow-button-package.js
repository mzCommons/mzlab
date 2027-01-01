// @ts-check
// A result of the Flow page as one file (`flowpkg/1`), and the last results from the folder of the batch. The rules of the package are the engine's (worker-flow-package.js).
(() => {
  "use strict";
  const G = /** @type {any} */ (window), U = G.QTOOLS.guided;
  const enc = new TextEncoder(), dec = new TextDecoder();

  /** Files in one buffer, as `zip::unpack` reads them: u16 name length, u32 size, name, bytes. @param {[string, Uint8Array][]} files */
  function pack(files) {
    const names = files.map(([name]) => enc.encode(name));
    const out = new Uint8Array(files.reduce((n, [, b], i) => n + 6 + names[i].length + b.length, 0)), view = new DataView(out.buffer);
    let at = 0;
    for (const [i, [, bytes]] of files.entries()) {
      view.setUint16(at, names[i].length, true);
      view.setUint32(at + 2, bytes.length, true);
      out.set(names[i], at + 6);
      out.set(bytes, at + 6 + names[i].length);
      at += 6 + names[i].length + bytes.length;
    }
    return out;
  }
  /** @param {Uint8Array} body @returns {Map<string, Uint8Array>} */
  function unpack(body) {
    const files = new Map(), view = new DataView(body.buffer, body.byteOffset, body.length);
    for (let at = 0; at < body.length;) {
      const name = at + 6 + view.getUint16(at, true), end = name + view.getUint32(at + 2, true);
      files.set(dec.decode(body.subarray(at + 6, name)), body.subarray(name, end));
      at = end;
    }
    return files;
  }

  /** The same jobs on the native engine of the app, which carries the rules of the package: no module of the site, which the package of the app does not hold (#7518).
   * `open` is two routes there (`info` and `read`), as the worker of the site answers both at once. @param {any} job */
  const native = async job => {
    const F = /** @type {any} */ (globalThis).FLOW, call = (/** @type {string} */ route, /** @type {Uint8Array} */ body) => F.desktopRaw(route, body);
    if (job.op === "needs" || job.op === "revise") {
      return { text: dec.decode(await call("flow/library-" + (job.op === "needs" ? "needs" : "revision"), job.body)) };
    }
    if (job.op === "sheet" || job.op === "tables") {
      const bytes = await call("flow/methods?op=" + job.op, job.body);
      return job.op === "sheet" ? { bytes } : { text: dec.decode(bytes) };
    }
    if (job.op === "open") {
      const params = encodeURIComponent(JSON.stringify({ have: job.have || [] }));
      return { info: dec.decode(await call("flow/package?op=info&params=" + params, job.body)), bytes: await call("flow/package?op=read", job.body) };
    }
    if (job.op === "import") {
      const read = (/** @type {string} */ op) => call("flow/import?op=" + op + "&polarity=" + encodeURIComponent(job.polarity), job.body);
      return job.what === "result" ? { bytes: await call("flow/package?op=save", await read("folder")) } : { info: dec.decode(await read(job.what)) };
    }
    return { bytes: await call("flow/package?op=" + job.op, job.body) };
  };

  /** One job of the worker. An error of the engine comes back with its key. @param {any} job @returns {Promise<any>} */
  const ask = job => G.MZLAB_DESKTOP ? native(job) : new Promise((resolve, reject) => {
    const w = new Worker(new URL("mzfinder/lazy/worker-flow-package.js", G.QTOOLS.ctx.base), { type: "module" });
    const end = (/** @type {() => void} */ done) => { w.terminate(); done(); };
    w.onerror = () => end(() => reject(Error(I18N.t("flow.package.failed"))));
    w.onmessage = ({ data }) => end(() => {
      if (!data.error) { resolve(data); return; }
      let e = null;
      try { e = JSON.parse(data.error); } catch (_) { /* not an error of the engine */ }
      // A failed reader can return browser diagnostics instead of a catalog key.
      if (job.op === "open" && !e?.error_key && !/^[\w-]+(?:\.[\w-]+)+$/.test(data.error)) {
        reject(Object.assign(Error("flow.package.failed"), { cause: data.error }));
        return;
      }
      reject(Object.assign(Error(e?.error_key || data.error), { key: e?.error_key, params: e?.params }));
    });
    w.postMessage(job, [job.body.buffer]);
  });

  /** the names of what the steps wrote, as the record lists them @param {string} prov */
  const written = prov => [...new Set(Object.entries(JSON.parse(prov).entity || {}).filter(([key]) => !key.startsWith("file:")).map(([, e]) => String(e.label)))]
    .filter(name => name && !name.includes("/"));

  /** an output of the batch, null when it is not there @param {any} F @param {string} path @returns {Promise<Uint8Array | null>} */
  const output = (F, path) => F.batch.read(path).catch(() => null);

  /** an output as the run holds it: the workbook of the element classes is bytes, the others are text @param {string} name @param {Uint8Array} body */
  const held = (name, body) => /\.classes\.xlsx$/i.test(name) ? body : dec.decode(body);

  /** the molecule of a search for products, an input of the run */
  const PARENT = "parent.json";

  /** The package of a group of the last batch. @param {any} F @param {any} g the group in the batch @param {any} group its record and samples */
  async function save(F, g, group) {
    const { plan, prov, run_report: report } = group.record;
    /** @type {[string, Uint8Array][]} */
    const files = [["plan.json", enc.encode(plan)], ["prov.json", enc.encode(prov)]];
    if (report) files.push(["report.json", enc.encode(report)]);
    if (group.samples) files.push(["../samples.json", enc.encode(group.samples)]);
    const parent = await output(F, g.group + "/" + PARENT);
    if (parent) files.push(["../" + PARENT, parent]);
    for (const name of written(prov)) for (const path of [name, ...(name.endsWith(".mzfeat") ? [name.replace(/\.mzfeat$/, ".hits.json")] : [])]) {
      const body = await output(F, g.run + "/" + path);
      if (body) files.push([path, body]);
    }
    return (await ask({ op: "save", body: pack(files) })).bytes;
  }

  /** A package with one member replaced, or taken away without a text. @param {Uint8Array} bytes @param {string} path @param {string | null} text @returns {Promise<Uint8Array>} */
  async function put(bytes, path, text) {
    const members = unpack((await ask({ op: "open", body: bytes.slice(), have: [] })).bytes);
    if (text) members.set(path, enc.encode(text)); else members.delete(path);
    return (await ask({ op: "write", body: pack([...members]) })).bytes;
  }

  /** the results of the last batch, from the files it left @param {any} F */
  function last(F) {
    // A second tab can replace the whole folder, reusing group names. Keep the manifest and its files together.
    return F.liveJobs.guard(() => readLast(F));
  }

  /** @param {any} F */
  async function readLast(F) {
    const text = async (/** @type {string} */ path) => { const b = await output(F, path); return b ? dec.decode(b) : null; };
    const json = await text("batch.json");
    if (!json) throw Error(I18N.t("flow.package.no.last"));
    const doc = JSON.parse(json), groups = [], plans = [];
    for (const g of doc.groups) {
      const dir = g.group + "/", [plan, prov, report, samples, parent] = await Promise.all(["run/plan.json", "run/prov.json", "run/report.json", "samples.json", PARENT].map(n => text(dir + n)));
      const files = [];
      const parsed = plan && JSON.parse(plan), names = new Set(prov ? written(prov) : []);
      // tp.link writes its optional hypotheses beside the recorded outputs.
      for (const step of parsed?.steps || []) {
        if (String(step.step).split("@")[0] !== "tp.link" || /[/\\]/.test(step.id)) continue;
        names.add((step.id === "tpl" ? "" : step.id + ".") + "tp-hypotheses.json");
      }
      for (const name of names) {
        if (!/\.(json|csv|tsv|txt|msp|mgf|mzTab|html|svg|classes\.xlsx)$/i.test(name)) continue;
        const body = await output(F, dir + "run/" + name);
        if (body) files.push({ name, text: held(name, body) });
      }
      groups.push({ group: g.group, samples, files, record: plan && prov ? { plan, prov, run_report: report } : null });
      if (plan) plans.push({ id: g.group, plan: parsed, samples, parent });
    }
    return { result: { doc, json, groups }, plans, note: "" };
  }

  /** A saved result: its own attribution table is shown, nothing is computed again. @param {any} F @param {File} file */
  async function open(F, file) {
    let bytes;
    try { bytes = new Uint8Array(await file.arrayBuffer()); }
    catch (cause) { throw Object.assign(Error("flow.package.failed"), { cause }); }
    const have = await F.batch.fromData().then((/** @type {any} */ q) => q.files.map((/** @type {any} */ f) => f.sha256).filter(Boolean), () => []);
    const got = await ask({ op: "open", body: bytes.slice(), have }), info = JSON.parse(got.info), members = unpack(got.bytes);
    const text = (/** @type {string} */ path) => { const b = members.get(path); return b ? dec.decode(b) : null; };
    if (!info.shown) throw Error(I18N.t("flow.package.no.table"));
    const id = file.name.replace(/\.flowpkg$/i, ""), attrib = JSON.parse(text(info.shown) || ""), plan = JSON.parse(text("plan.json") || ""), samples = text("samples.json");
    const kinds = new Map((samples ? JSON.parse(samples).samples : []).map((/** @type {any} */ s) => [s.file, s.kind]));
    const stem = info.shown.replace(/^attrib\/|\.json$/g, "");
    const list = text("outputs/import.json");
    if (list) await G.TPLAZY.load("flow-button-import.js");
    const origin = list && U.table.origin(list);
    const group = {
      group: id, samples, attrib, bytes, stem, table: members.get("tables/" + stem + ".mzfeat")?.slice(), hits: text("hits/" + stem + ".json"), record: { plan: text("plan.json"), prov: text("prov.json"), run_report: text("report.json") },
      files: info.files.filter((/** @type {any} */ f) => f.role === "output" && !f.path.endsWith("/" + PARENT)).map((/** @type {any} */ f) => { const name = f.path.split("/").pop(), body = members.get(f.path); return { name, text: body ? held(name, body) : null }; }),
      origin,
      // the steps of unit-resolution files have their own presets, and only they read transitions
      unit: plan.steps.some((/** @type {any} */ s) => s.preset === "lr" || s.preset === "unit" || s.step.startsWith("features.mrm@")),
    };
    const doc = { groups: [{ group: id, state: info.problem ? "partial" : "complete", problem: info.problem, table: {}, files: attrib.files.map((/** @type {any} */ f) => ({ file: f.file, role: kinds.get(f.file), state: "done" })) }] };
    const away = info.inputs.filter((/** @type {any} */ i) => i.scan && !i.linked).map((/** @type {any} */ i) => i.name);
    return { result: { doc, groups: [group] }, plans: [{ id, plan, samples, parent: text("outputs/" + PARENT) }], note: origin ? I18N.t("flow.import.no.raw", { program: origin.program }) : away.length ? I18N.t("flow.package.no.traces", { files: away.join(", ") }) : "", away: origin ? [] : away };
  }
  /** The line that names the raw files still closed: it follows the ones that are opened, and goes with the last. @param {any} F @param {string[]} names @param {HTMLElement} line */
  function follow(F, names, line) {
    U.programs.whenOpened(line, async () => {
      const { away } = await U.programs.indexes(F, names);
      if (!away.length) return line.remove();
      line.textContent = I18N.t("flow.package.no.traces", { files: away.join(", ") });
      follow(F, away, line);
    });
  }
  /** The members of a package by their path, and what the engine says of it. @param {Uint8Array} bytes */
  async function members(bytes) {
    const got = await ask({ op: "open", body: bytes.slice(), have: [] });
    return { info: JSON.parse(got.info), files: unpack(got.bytes) };
  }
  /** One question on a saved run and its library (`needs`, `revise`): the text of the engine. @param {string} op @param {[string, Uint8Array][]} files @returns {Promise<string>} */
  const library = async (op, files) => (await ask({ op, body: pack(files) })).text;

  U.package = { save, open, follow, last, put, members, pack, unpack, ask, library };
})();
