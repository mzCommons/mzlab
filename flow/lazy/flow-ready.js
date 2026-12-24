// @ts-check
// Flow: can a step be added, and if not why. One rule for every place that offers steps: the menu «Add step» of the canvas (flow-pick.js) and the Identify step of the page. It reads the plan,
// the open files and what the user gave, follows each required port back to what can feed it, and answers in words. `F.addMany` then adds several steps at once, in order and wired. No DOM.
(() => {
  "use strict";
  const F = /** @type {any} */ (globalThis).FLOW;
  /** @typedef {{name: string, text: string, sha256: string}} GivenFile a file the user gave: its content (a text, or "b64:" + base64) and its SHA-256 */
  /** @typedef {{given?: Record<string, GivenFile[]>, libraries?: any[], chosen?: string[]}} ReadyOptions `given`: files by what they are for (F.needKey); `libraries`: the installed spectral libraries; `chosen`: the steps picked together */
  /** @typedef {{why: string, give: {key: string, type: string, many: boolean} | null, order: string[], uses: string[]}} Ready `why`: "" when the steps can be added; `give`: the file that would unlock them; `order`: every step to add, the ones they need first; `uses`: the files of `given` they read */

  // steps that read a kind of data their descriptor does not name
  const READS = /** @type {Record<string, string>} */ ({ "spectra.ms2": "ms2", "chrom.uv_peaks": "uv", "chrom.transitions": "mrm", "features.mrm": "mrm", "spectra.msn_graph": "infusion" });
  const NONE = /** @type {Record<string, string>} */ ({ ms2: "No MS2 spectra in the open files", ms1: "No MS1 scans in the open files", uv: "No UV data in the open files", mrm: "No MRM transitions in the open files", infusion: "No infusion in the open files" });
  // a match takes the installed libraries, the other readers of a library a file
  const MATCH = ["table.match", "spectra.match"];

  /** what the open files hold, or null when none is open (then nothing is refused for the files) @returns {{has: Record<string, boolean>, facets: any} | null} */
  F.filesHold = () => {
    const files = F.openFiles ? F.openFiles() : [], some = (/** @type {(f: any) => any} */ fn) => files.some(fn);
    if (!files.length) return null;
    const nature = files.filter((/** @type {any} */ f) => f.kind !== "infusion" && f.prof1).map((/** @type {any} */ f) => (f.prof1.hr ? "hr" : "lr")), learned = F.fileFacets || {};
    const has = { ms1: some(f => f.ms1 > 0), ms2: some(f => f.ms2 > 0), uv: some(f => f.pda), mrm: some(f => f.kind === "mrm"), infusion: some(f => f.kind === "infusion") };
    return { has, facets: { ms_levels: [has.ms1 && 1, has.ms2 && 2].filter(Boolean), polarity: learned.polarity || [], resolution: nature.length ? [...new Set(nature)] : learned.resolution || [] } };
  };
  /** what the open files miss for a port, in words @param {FlowPort} port @param {any} hold */
  const portMiss = (port, hold) => F.facetMisses(port.requires, hold.facets).map((/** @type {string[]} */ [facet, want]) => (
    facet === "ms_levels" ? NONE[want.includes("2") ? "ms2" : "ms1"] : facet === "resolution" ? `Needs ${want === "hr" ? "high" : "unit"}-resolution files` : `Needs ${want.includes("-") ? "negative" : "positive"}-mode files`));

  /** is the content of an input file of the plan known? @param {any} S @param {string} name */
  F.held = (S, name) => {
    const f = S.plan.inputs.find((/** @type {any} */ x) => x.name === name);
    return !!f && !!(f.sha256 || (S.samplesJson && S.samplesJson[name]) || (S.parents && S.parents[name]));
  };
  /** the words for the missing files: «a spectral library and a suspect list» @param {string[]} w */
  const and = w => (w.length < 2 ? w.join("") : w.slice(0, -1).join(", ") + " and " + w[w.length - 1]);

  /** can these steps be added to the plan together, with what they need? Steps already in the plan count as there @param {{plan: any, reg: any}} S @param {string | string[]} ids @param {ReadyOptions} [opt] @returns {Ready} */
  F.ready = (S, ids, opt = {}) => {
    const wanted = [.../** @type {string[]} */ ([]).concat(ids)], chosen = new Set([...wanted, ...(opt.chosen || [])]), given = opt.given || {}, hold = F.filesHold();
    /** @typedef {{order: string[], uses: string[], files: string[], needs: {key: string, type: string, many: boolean, words: string}[]}} Walk */
    const nothing = () => /** @type {Walk} */ ({ order: [], uses: [], files: [], needs: [] });
    const cost = (/** @type {Walk} */ w) => w.files.length * 100 + w.needs.length;
    const join = (/** @type {Walk} */ a, /** @type {Walk} */ b) => { for (const k of /** @type {("order" | "uses" | "files")[]} */ (["order", "uses", "files"])) for (const v of b[k]) if (!a[k].includes(v)) a[k].push(v); for (const n of b.needs) if (!a.needs.some(x => x.key === n.key)) a.needs.push(n); };
    /** @param {string} id @param {string[]} path the steps that wait for this one @returns {Walk} */
    const walk = (id, path) => {
      const step = S.reg.byId.get(id), out = nothing();
      if (!step || step.runs_in && step.runs_in.native === false) { out.files.push("Not available here"); return out; }
      if (F.findStep(S.plan, id)) return out;
      if (hold && READS[id] && !hold.has[READS[id]]) out.files.push(NONE[READS[id]]);
      const took = /** @type {string[]} */ ([]);
      for (const port of F.ports(step.in).filter((/** @type {FlowPort} */ p) => !p.optional)) {
        if (hold) for (const w of portMiss(port, hold)) if (!out.files.includes(w)) out.files.push(w);
        join(out, feed(id, port, [...path, id], took));
      }
      out.order.push(id);
      return out;
    };
    /** what a port still needs @param {string} id @param {FlowPort} port @param {string[]} path @param {string[]} took the outputs the other ports of this step read @returns {Walk} */
    const feed = (id, port, path, took) => {
      const key = F.needKey(id, port), need = F.NEEDS[key] || { words: port.title.toLowerCase() }, own = nothing();
      if (["raw", "mzml", "samples"].includes(port.type) || need.made) return own;       // the files of Data, and a list the page writes
      if (given[key] && given[key].length) { own.uses.push(key); return own; }
      const makers = F.makersOf(S, port, id).filter((/** @type {any} */ m) => !path.includes(m.id));
      // an output of the plan, or a file of the plan with its content
      const have = S.plan.steps.flatMap((/** @type {any} */ s) => (makers.some((/** @type {any} */ m) => m.id === s.step.split("@")[0]) ? [s.id] : [])).find((/** @type {string} */ x) => !took.includes(port.type + x));
      const file = S.plan.inputs.some((/** @type {any} */ f) => f.type === port.type && F.held(S, f.name) && (F.usesOf(S.plan, S.reg, f.name).includes(key) || !F.usesOf(S.plan, S.reg, f.name).length));
      const extra = makers.filter((/** @type {any} */ m) => chosen.has(m.id) && !F.findStep(S.plan, m.id)).map((/** @type {any} */ m) => walk(m.id, path)).filter((/** @type {Walk} */ w) => !cost(w));
      for (const w of extra) join(own, w);        // steps picked together: what one makes, the other reads
      if (have) { took.push(port.type + have); return own; }
      if (file || extra.length) return own;
      if (key === "library" && MATCH.includes(id) && (opt.libraries || []).length) { own.uses.push(key); return own; }
      const mine = nothing(); mine.needs.push({ key, type: port.type, many: port.many, words: need.words });
      // library, structure and the other kinds only a file can give: no detour through a step that writes one
      const ways = ["library", "structure"].includes(port.type) ? [] : makers.filter((/** @type {any} */ m) => !F.findStep(S.plan, m.id)).map((/** @type {any} */ m) => walk(m.id, path)), open = ways.filter((/** @type {Walk} */ w) => !cost(w));
      if (open.length) return open.reduce((/** @type {Walk} */ a, /** @type {Walk} */ b) => (b.order.length < a.order.length ? b : a));      // the shortest way
      if (F.NEEDS[key] || !ways.length) return mine;
      return ways.reduce((/** @type {Walk} */ a, /** @type {Walk} */ b) => (cost(b) < cost(a) ? b : a));
    };
    const all = nothing();
    for (const id of wanted) join(all, walk(id, []));
    const first = all.needs[0];
    return { why: all.files.length ? all.files[0] : first ? `Needs ${and(all.needs.map(n => n.words))}` : "", give: !all.files.length && first ? { key: first.key, type: first.type, many: first.many } : null, order: all.order, uses: all.uses };
  };

  /** a name no input of the plan has @param {any} plan @param {string} name */
  const freeName = (plan, name) => {
    const at = name.lastIndexOf("."), [stem, end] = at > 0 ? [name.slice(0, at), name.slice(at)] : [name, ""], taken = (/** @type {string} */ n) => plan.inputs.some((/** @type {any} */ f) => f.name === n);
    let out = name; for (let k = 2; taken(out); k++) out = `${stem} (${k})${end}`;
    return out;
  };
  /** the files as inputs of the plan; the empty input that waited for them leaves its place @param {any} S @param {string} key @param {string} type @param {GivenFile[]} files @returns {string[]} */
  const putFiles = (S, key, type, files) => {
    const held = S.samplesJson = S.samplesJson || {}, refs = files.map(f => {
      const same = S.plan.inputs.find((/** @type {any} */ x) => x.name === f.name && x.sha256 === f.sha256);
      if (same) return "file:" + same.name;
      const name = freeName(S.plan, f.name); S.plan.inputs.push({ name, sha256: f.sha256, type }); held[name] = f.text; (S.fileUses ||= {})[name] = key;       // what the card is called when no step reads it any more
      return "file:" + name;
    });
    for (const s of S.plan.steps) for (const port of emptyPorts(S, s, key)) F.setPort(s, port, refs);
    dropEmpty(S, key);
    return refs;
  };
  /** the ports of an instance that wait for a file of this kind: nothing wired, or only inputs without content @param {any} S @param {any} inst @param {string} key @returns {FlowPort[]} */
  const emptyPorts = (S, inst, key) => {
    const step = F.stepOfInstance(S.reg, inst); if (!step) return [];
    return F.ports(step.in).filter((/** @type {FlowPort} */ p) => { const r = F.refs(inst, p.name); return !p.optional && F.needKey(step.id, p) === key && r.every((/** @type {string} */ x) => x.startsWith("file:") && !F.held(S, x.slice(5))); });
  };
  /** the inputs without content that only waited for `key` and are read by nothing now @param {any} S @param {string} key */
  const dropEmpty = (S, key) => {
    const kind = /** @type {any} */ ({ library: "library", suspects: "library", lists: "library", snapshots: "library", structure: "structure", design: "design" })[key];
    for (const f of [...S.plan.inputs]) if (f.type === kind && !F.held(S, f.name) && !F.usesOf(S.plan, S.reg, f.name).length) F.removeInput(S.plan, f.name);
  };
  /** the installed libraries (`installed:ID`, read when the step runs) as inputs of the plan @param {any} S @param {any[]} libraries @returns {string[]} the references */
  F.installedInputs = (S, libraries) => {
    const held = S.samplesJson = S.samplesJson || {}, at = (/** @type {string} */ n) => S.plan.inputs.find((/** @type {any} */ f) => f.name === n);
    return libraries.map(l => {
      const mine = "installed:" + l.id;
      // a file of the user, or another library, that has this name keeps it: the library takes the next free one
      let name = l.name; for (let k = 2; at(name) && held[name] !== mine; k++) name = l.name.replace(/\.mzlib$/i, ` (${k}).mzlib`);
      let input = at(name);
      if (!input) { input = { name, sha256: "", type: "library" }; S.plan.inputs.push(input); }
      input.sha256 = l.sha256; held[name] = mine;
      return "file:" + name;
    });
  };

  /** the installed libraries as inputs of the plan; the match steps that waited for a library read them too @param {any} S @param {any[]} libraries @returns {string[]} */
  const wireLibraries = (S, libraries) => {
    const refs = F.installedInputs(S, libraries);
    for (const s of S.plan.steps) if (MATCH.includes(s.step.split("@")[0])) for (const port of emptyPorts(S, s, "library")) F.setPort(s, port, refs);
    dropEmpty(S, "library");
    return refs;
  };

  /** the sample list of the files open in Data with its canonical text, ready to be put in a plan in one step; null when no file is open @returns {Promise<{doc: any, json: string, sha256: string} | null>} */
  F.samplesReady = async () => {
    const doc = F.samplesFromData ? F.samplesFromData() : null; if (!doc) return null;
    const tmp = /** @type {any} */ ({}), input = { name: "s", sha256: "" };
    await F.samplesSet(tmp, input, doc);
    return { doc, json: (tmp.samplesJson || {}).s || "", sha256: input.sha256 };
  };
  /** adds steps together, with what they need, in the order they read each other, wired; returns the instances added. Nothing is added when one of them is not ready
   * @param {any} S @param {string[]} ids @param {ReadyOptions & {samples?: {doc: any, json: string, sha256: string} | null}} [opt] `samples`: F.samplesReady() @returns {any[]} */
  F.addMany = (S, ids, opt = {}) => {
    const r = F.ready(S, ids, opt), made = /** @type {any[]} */ ([]); if (r.why) return made;
    const given = opt.given || {}, refs = /** @type {Record<string, string[]>} */ ({});
    for (const id of r.order) {
      if (F.findStep(S.plan, id)) continue;       // made on the way by the step before (spectra.ms2)
      // a file enters the plan with the step that reads it, so no other step takes it for something else
      for (const p of F.ports(S.reg.byId.get(id).in)) {
        const key = F.needKey(id, p); if (p.optional || refs[key] || !r.uses.includes(key)) continue;
        refs[key] = given[key] ? putFiles(S, key, p.type, given[key]) : wireLibraries(S, opt.libraries || []);
      }
      const inst = F.addStep(S.plan, S.reg, id, undefined, refs); made.push(inst);
      for (const port of F.ports(S.reg.byId.get(id).in)) if (!port.optional && (F.NEEDS[F.needKey(id, port)] || {}).made && !F.refs(inst, port.name).length) F.setPort(inst, port, ["file:" + F.addInput(S.plan, port.type).name]);
    }
    const list = opt.samples; if (list) for (const f of S.plan.inputs) if (f.type === "samples" && !F.held(S, f.name) && !(S.samples && S.samples[f.name])) {
      (S.samples ||= {})[f.name] = list.doc; if (list.sha256) { f.sha256 = list.sha256; (S.samplesJson ||= {})[f.name] = list.json; }
    }
    return made;
  };
})();
