// @ts-check
// Flow (administrator mode): reads an mzflow/2 object and checks it against the descriptors, as flow::parse and flow::check of mzlab-core do (check.rs). The Rust
// checker is the reference: tests/test_flow_grafico.py runs both on the cases of crates/mzlab-feat/tests/data/flow_check_cases.json. A problem is
// {instance, port, key, params}; keys are the err.flow.* of the Rust side, the texts are in flow-page.js.
(() => {
  "use strict";
  const F = /** @type {any} */ (globalThis).FLOW;

  /** @param {string} key @param {Record<string, string>} params */
  const fail = (key, params) => Object.assign(new Error(key), { key, params });
  /** `file:NAME` or `STEP.OUTPUT` @param {any} s @param {string} instance */
  const reference = (s, instance) => {
    const bad = () => fail("err.flow.ref", { instance, ref: String(s) });
    if (typeof s !== "string") throw bad();
    if (s.startsWith("file:")) { if (s.length === 5) throw bad(); return { file: s.slice(5) }; }
    const k = s.indexOf(".");
    if (k <= 0 || k === s.length - 1 || s.indexOf(".", k + 1) >= 0) throw bad();
    return { instance: s.slice(0, k), port: s.slice(k + 1) };
  };
  /** @param {any} v @param {string} key */
  const text = (v, key) => v && typeof v[key] === "string" ? v[key] : null;

  /** one instance of the file as the checker reads it @param {any} v */
  const instance = v => {
    const id = text(v, "id");
    if (id == null) throw fail("err.flow.instance", { field: "id" });
    // same rule as `instance_id_ok` in mzlab-core: the id becomes a file name in the run folder
    if (id.length > 128 || !/^[A-Za-z0-9_-][A-Za-z0-9_.-]*$/.test(id)) throw fail("err.flow.instance.id", { instance: id });
    const stepText = text(v, "step");
    if (stepText == null) throw fail("err.flow.instance", { instance: id, field: "step" });
    const at = stepText.lastIndexOf("@"), version = at < 0 ? NaN : /^\d+$/.test(stepText.slice(at + 1)) ? +stepText.slice(at + 1) : NaN;
    if (at <= 0 || Number.isNaN(version)) throw fail("err.flow.step", { instance: id, step: stepText });
    /** @type {[string, any[]][]} */ const ins = [];
    for (const [port, val] of Object.entries(v.in && typeof v.in === "object" ? v.in : {})) {
      if (typeof val === "string") ins.push([port, [reference(val, id)]]);
      else if (Array.isArray(val)) ins.push([port, val.map(x => reference(x, id))]);
      else throw fail("err.flow.ref", { instance: id, port });
    }
    const params = v.params && typeof v.params === "object" && !Array.isArray(v.params) ? Object.entries(v.params) : [];
    return { id, step: stepText.slice(0, at), version, algorithm: text(v, "algorithm"), preset: text(v, "preset"), label: text(v, "label"), ins, params };
  };
  /** the facets a file input declares @param {any} v */
  const observed = v => ({ resolution: (v && v.resolution || []).filter((/** @type {any} */ x) => typeof x === "string"), polarity: (v && v.polarity || []).filter(Number.isFinite), ms_levels: (v && v.ms_levels || []).filter(Number.isFinite) });

  const ROOT = ["format", "program", "profile", "inputs", "steps", "operations", "final_table"], INPUT = ["name", "sha256", "bytes", "type", "facets"];
  const STEP = ["id", "step", "algorithm", "preset", "label", "in", "params", "user"];
  /** @param {string} path @param {string} expected */
  const shape = (path, expected) => fail("err.flow.shape", { path, expected });
  const isObj = (/** @type {any} */ x) => !!x && typeof x === "object" && !Array.isArray(x);
  /** the keys of `v` when all are in `allowed`, as flow::parse_shape does @param {any} v @param {string} path @param {string[]} allowed */
  const members = (v, path, allowed) => {
    if (!isObj(v)) throw shape(path, "object");
    for (const k of Object.keys(v)) if (!allowed.includes(k)) throw fail("err.flow.key.unknown", { path: path ? `${path}.${k}` : k });
    return Object.entries(v);
  };
  /** @param {any} v @param {string} path */
  const needText = (v, path) => { if (typeof v !== "string") throw shape(path, "string"); };
  /** flow::parse_shape::check_shape: keys and JSON types of the file @param {any} v @param {boolean} legacy */
  const checkShape = (v, legacy) => {
    members(v, "", ROOT);
    if (Array.isArray(v.steps)) {
      v.steps.forEach((/** @type {any} */ st, /** @type {number} */ i) => {
        const path = `steps[${i}]`;
        for (const [k, x] of members(st, path, STEP)) {
          const at = `${path}.${k}`;
          if (k === "params" && !isObj(x)) throw shape(at, "object");
          else if (k === "user") {
            if (!Array.isArray(x)) throw shape(at, "array");
            x.forEach((y, j) => needText(y, `${at}[${j}]`));
          } else if (k === "in") {
            for (const [port, r] of members(x, at, Object.keys(isObj(x) ? x : {}))) {
              const p = `${at}.${port}`;
              if (Array.isArray(r)) r.forEach((y, j) => needText(y, `${p}[${j}]`));
              else if (typeof r !== "string") throw shape(p, "string or array of strings");
            }
          } else if (k !== "params") needText(x, at);
        }
      });
    } else if (v.steps !== undefined || !legacy) throw shape("steps", "array");
    if (v.inputs !== undefined) {
      if (!Array.isArray(v.inputs)) throw shape("inputs", "array");
      v.inputs.forEach((/** @type {any} */ f, /** @type {number} */ i) => {
        const path = `inputs[${i}]`;
        for (const [k, x] of members(f, path, INPUT)) {
          if (k === "bytes" ? typeof x !== "number" : k === "facets" ? !isObj(x) : typeof x !== "string") throw shape(`${path}.${k}`, k === "bytes" ? "number" : k === "facets" ? "object" : "string");
        }
      });
    }
    if (v.format !== undefined) needText(v.format, "format");
    if (v.profile !== undefined) needText(v.profile, "profile");
    if (v.final_table !== undefined) needText(v.final_table, "final_table");
  };

  /** flow::parse: the plan as the checker reads it; throws an Error with {key, params} for a file that is not an mzflow/2 object
   * @param {any} v the parsed JSON */
  F.normalize = v => {
    if (!v || typeof v !== "object" || Array.isArray(v)) throw fail("err.flow.json", {});
    const format = text(v, "format");
    if (format != null && format !== "mzflow/2") throw fail("err.flow.format", { format });
    checkShape(v, false);
    const list = (/** @type {string} */ k) => Array.isArray(v[k]) ? v[k] : [];
    const inputs = list("inputs").map(f => {
      const name = text(f, "name");
      if (name == null) throw fail("err.flow.input", { field: "name" });
      return { name, type: text(f, "type"), observed: observed(f.facets) };
    });
    return { inputs, steps: list("steps").map(instance) };
  };
  /** the ids of the instances an instance reads from @param {any} i */
  const sources = i => [...new Set(i.ins.flatMap((/** @type {any} */ x) => x[1]).filter((/** @type {any} */ r) => r.instance).map((/** @type {any} */ r) => r.instance))];
  /** @param {any} plan @returns {number[][]} the positions each instance depends on */
  const dependencies = plan => plan.steps.map((/** @type {any} */ s) => sources(s).map(id => plan.steps.findIndex((/** @type {any} */ x) => x.id === id)).filter(k => k >= 0).sort((a, b) => a - b));
  /** flow::plan_order: Kahn's sort, ties in file order; null when a cycle is left @param {any} plan */
  F.planOrder = plan => {
    const deps = dependencies(plan), done = deps.map(() => false), order = [];
    while (order.length < deps.length) {
      const next = deps.findIndex((d, i) => !done[i] && d.every(x => done[x]));
      if (next < 0) return null;
      done[next] = true; order.push(next);
    }
    return order;
  };
  /** positions on a cycle (or between two): what stays after peeling what nothing waits for and what waits for nothing @param {any} plan */
  const cyclic = plan => {
    const deps = dependencies(plan), alive = deps.map(() => true);
    for (let changed = true; changed;) {
      changed = false;
      deps.forEach((d, i) => {
        if (alive[i] && (!d.some(x => alive[x]) || !deps.some((e, j) => alive[j] && e.includes(i)))) { alive[i] = false; changed = true; }
      });
    }
    return alive.flatMap((a, i) => a ? [i] : []);
  };

  /** the reason a value does not fit a parameter schema, or null (check.rs param_error) @param {any} p @param {any} v */
  const paramError = (p, v) => {
    const num = (/** @type {any} */ x) => typeof x === "number" && Number.isFinite(x) ? x : null;
    const out = (/** @type {number} */ n) => (p.minimum != null && n < p.minimum) || (p.maximum != null && n > p.maximum);
    if (p.enum) return p.enum.some((/** @type {any} */ x) => x === v) ? null : "err.flow.param.range";
    if (p.type === "number" || p.type === "integer") {
      const n = num(v);
      if (n == null || (p.type === "integer" && !Number.isInteger(n))) return "err.flow.param.type";
      return out(n) ? "err.flow.param.range" : null;
    }
    if (p.type === "boolean") return typeof v === "boolean" ? null : "err.flow.param.type";
    if (p["x-liste"] === "unit" && typeof v === "string") return p.examples.includes(v) || /^(?=[A-Z(])(?:[A-Z][a-z]?|[()]|\d)+$/.test(v) ? null : "err.flow.param.unit";      // the engine also knows the elements
    if (p.type === "string") return typeof v === "string" ? null : "err.flow.param.type";
    if (p.type === "array") {
      const a = Array.isArray(v) ? v : [], x = num(a[0]), y = num(a[1]), min = p.items && p.items.minimum != null ? p.items.minimum : -Infinity;
      if (a.length !== 2 || x == null || y == null) return "err.flow.param.type";
      return x >= min && y >= x ? null : "err.flow.param.range";
    }
    return null;
  };

  /** the problems of the parameters an instance writes, in their order (check_params.rs param_problems) @param {{ id: string, params: [string, any][] }} i @param {any} step */
  F.paramProblems = (i, step) => {
    const known = F.declared(step, F.effective(i, step).algorithm);
    return i.params.flatMap(([name, v]) => {
      const p = known.find((/** @type {any} */ x) => x[0] === name), key = p ? paramError(p[1], v) : "err.flow.param.unknown";
      return key ? [{ instance: i.id, port: "", key, params: { param: name, ...(key === "err.flow.param.unit" ? { unit: v } : {}) } }] : [];
    });
  };

  /** the facets of the data an instance reads, from its input files and the instances before it */
  function observedBy(/** @type {any} */ plan, /** @type {any} */ i, /** @type {any[]} */ seen) {
    const o = { resolution: /** @type {any[]} */ ([]), polarity: /** @type {any[]} */ ([]), ms_levels: /** @type {any[]} */ ([]) };
    for (const r of i.ins.flatMap((/** @type {any} */ x) => x[1])) {
      const k = r.file != null ? -1 : plan.steps.findIndex((/** @type {any} */ x) => x.id === r.instance);
      const s = r.file != null ? (plan.inputs.find((/** @type {any} */ x) => x.name === r.file) || {}).observed : k >= 0 ? seen[k] : null;
      if (s) { o.ms_levels.push(...s.ms_levels); o.polarity.push(...s.polarity); o.resolution.push(...s.resolution); }
    }
    return o;
  }
  /** does an instance meet the condition of an output it writes only sometimes (check.rs written): the input wired and the parameter, resolved, not the excluded value */
  const written = (/** @type {any} */ src, /** @type {any} */ step, /** @type {any} */ w) => {
    if (!src.ins.some((/** @type {any} */ x) => x[0] === w.input && x[1].length)) return false;
    if (!w.param) return true;
    const e = F.effective(src, step);
    if (e.error) return true;
    const v = Object.assign({}, ...F.declared(step, e.algorithm).filter((/** @type {any} */ x) => x[1].default !== undefined).map((/** @type {any} */ x) => ({ [x[0]]: x[1].default })), e.preset ? e.preset.params || {} : {}, Object.fromEntries(src.params))[w.param];
    return v !== w.not;
  };
  /** check.rs format_fit: the params of the refusal of a datum in a format the input does not read, or null; null whenever the format or what the input reads is unknown
   * @param {FlowPort} port @param {any} s the source (sourceType) */
  const formatMiss = (port, s) => {
    const d = F.defaultFormat(port.type), reads = port.formats.length ? port.formats : s.ty === port.type && d ? [d] : [];
    // a plain name fits a specific one of its family (`csv` against `csv:table`), two specific names differ (check_format.rs format_fits)
    const base = (/** @type {string} */ f) => f.split(":")[0], fits = (/** @type {string} */ w, /** @type {string} */ r) => w === r || (!w.includes(":") && w === base(r)) || (!r.includes(":") && r === base(w));
    return s.format && reads.length && !reads.some((/** @type {string} */ r) => fits(s.format, r)) ? { ref: s.text, writes: s.format, reads: reads.join(" / ") } : null;
  };
  /** may the page wire the output `out` to the port by itself? Not when the format is one the port does not read, nor when a report taken in place of the type of the port does not say what it holds,
   * nor when a document of the TP steps has another name (`transform` is the type of the hypotheses, the sites, the network and the review)
   * @param {FlowPort} out @param {FlowPort} port */
  F.wireable = (out, port) => !formatMiss(port, { ty: out.type, format: out.format || F.defaultFormat(out.type), text: "" }) && (out.type === port.type || !!out.format || !port.formats.length || out.type !== "report") && (port.type !== "transform" || out.name === port.name);
  /** check.rs aligned_here: whether the table of `r` was aligned in this plan, an output flagged lineage whose table inputs were too; a file never is, a source the check cannot follow is left to its own problems
   * @param {any} plan @param {Function} stepOf @param {any} r @param {number} depth */
  const alignedHere = (plan, stepOf, r, depth) => {
    if (r.file != null) return false;
    const src = plan.steps.find((/** @type {any} */ x) => x.id === r.instance), s = src && stepOf(src);
    if (!s || depth > plan.steps.length) return true;
    if (!(s.out && s.out[r.port] && s.out[r.port].lineage)) return false;
    const tables = F.ports(s.in).filter((/** @type {FlowPort} */ p) => p.type === "table" || p.accepts.includes("table")).map((/** @type {FlowPort} */ p) => p.name);
    return src.ins.filter((/** @type {any} */ x) => tables.includes(x[0])).flatMap((/** @type {any} */ x) => x[1]).every((/** @type {any} */ x) => alignedHere(plan, stepOf, x, depth + 1));
  };
  /** the facets the data of an instance miss, one problem each @param {any} plan @param {Function} add @param {any} i @param {FlowPort[]} declared @param {any[]} seen */
  const facets = (plan, add, i, declared, seen) => {
    for (const port of declared) for (const [facet, want, h] of F.facetMisses(port.requires, observedBy(plan, i, seen))) add(i, port.name, "err.flow.facet", { facet, step: i.step, want, have: h });
  };
  /** the closures of one check: the problems found so far (`st.problems`) and the checks of a step, its parameters, its ports and the facets of its data */
  const makeChecker = (/** @type {any} */ plan, /** @type {{steps: any[], byId: Map<string, any>}} */ reg, /** @type {"native" | "wasm"} */ platform) => {
    const st = { problems: /** @type {any[]} */ ([]) };
    const add = (/** @type {any} */ i, /** @type {string} */ port, /** @type {string} */ key, /** @type {Record<string, string>} */ params = {}) => {
      const p = { instance: i.id, port, key, params };
      if (!st.problems.some(x => x.instance === p.instance && x.port === p.port && x.key === p.key && JSON.stringify(x.params) === JSON.stringify(p.params))) st.problems.push(p);
    };
    const stepOf = (/** @type {any} */ i) => { const s = reg.byId.get(i.step); return s && s.version === i.version ? s : null; };
    const stepLevel = (/** @type {any} */ i) => {
      const known = reg.byId.get(i.step);
      if (!known) return add(i, "", "err.flow.step.unknown", { step: i.step }), null;
      if (known.version !== i.version) return add(i, "", "err.flow.step.version", { step: i.step, version: String(i.version), available: String(known.version) }), null;
      if (platform === "native" ? !known.runs_in.native : !known.runs_in.wasm) add(i, "", "err.flow.unavailable", { step: i.step, platform });
      const e = F.effective(i, known);
      if (e.error) add(i, "", e.error.key, { [e.error.name]: e.error.value });
      else if (e.algorithm && e.algorithm.status === "planned") add(i, "", "err.flow.algorithm.unavailable", { step: i.step, algorithm: e.algorithm.id });
      return known;
    };
    const paramsOf = (/** @type {any} */ i, /** @type {any} */ step) => {
      for (const p of F.paramProblems(i, step)) add(i, "", p.key, p.params);
    };
    /** the type a reference gives: of an input file or of an output of another instance; null when it cannot be known */
    const sourceType = (/** @type {any} */ i, /** @type {FlowPort} */ port, /** @type {any} */ r) => {
      if (r.file != null) {
        const f = plan.inputs.find((/** @type {any} */ x) => x.name === r.file);
        if (!f) return add(i, port.name, "err.flow.input.unknown", { ref: r.file }), null;
        return f.type && F.TYPES[f.type] ? { ty: f.type, list: false, format: F.fileFormat(r.file), text: r.file } : null;
      }
      const text = r.instance + "." + r.port, src = plan.steps.find((/** @type {any} */ x) => x.id === r.instance);
      if (!src) return add(i, port.name, "err.flow.ref.unknown", { ref: text }), null;
      const s = stepOf(src), out = s && s.out && s.out[r.port], w = out && out.written_if;
      if (!s) return null;
      if (!out) return add(i, port.name, "err.flow.port.unknown", { ref: text }), null;
      if (w && !written(src, s, w)) return add(i, port.name, "err.flow.port.unwritten", { ref: text, input: w.input, param: w.param ? w.param + "=" + w.not : "" }), null;
      return { ty: out.type, list: !!out.many, format: out.format || F.defaultFormat(out.type), text };
    };
    const untypedFile = (/** @type {any} */ r) => r.file != null && plan.inputs.some((/** @type {any} */ x) => x.name === r.file && !x.type);
    const portsOf = (/** @type {any} */ i, /** @type {any} */ step, /** @type {any[]} */ seen) => {
      const declared = F.ports(step.in);
      for (const [name, refs] of i.ins) {
        const port = declared.find((/** @type {FlowPort} */ p) => p.name === name);
        if (!port) { add(i, name, "err.flow.port.unknown", { port: name }); continue; }
        if (!port.many && refs.length > 1) add(i, name, "err.flow.cardinality", { port: name, count: String(refs.length) });
        for (const r of refs) {
          const s = sourceType(i, port, r);
          if (!s) { if (port.type === "mzidx" && untypedFile(r)) add(i, name, "err.flow.type", { from: "untyped", to: "mzidx" }); continue; }   // a file with no declared type cannot be an index
          if (s.list && !port.many) add(i, name, "err.flow.cardinality", { port: name, count: "many" });
          const fit = F.fit(reg, s.ty, port), miss = fit === "ok" && formatMiss(port, s);
          if (fit === "no") add(i, name, "err.flow.type", { from: s.ty, to: port.type });
          if (miss) add(i, name, "err.flow.port.format", miss);
          if (fit === "ok" && port.lineage && !alignedHere(plan, stepOf, r, 0)) add(i, name, "err.flow.lineage", { step: i.step });
        }
      }
      for (const port of declared.filter((/** @type {FlowPort} */ p) => !p.optional)) {
        if (!i.ins.some((/** @type {any} */ x) => x[0] === port.name && x[1].length)) add(i, port.name, "err.flow.port.missing", { port: port.name });
      }
      facets(plan, add, i, declared, seen);
    };
    return { st, add, stepLevel, paramsOf, portsOf };
  };

  /** the facets the data miss for a port, [facet, wanted, what the data have] with the values joined by «|» (unknown = checked when the step starts):
   * `ms_levels` and `polarity` must all be in the data; `resolution` lists what the port takes, every resolution of the data must be one of them @param {any} w @param {any} have */
  F.facetMisses = (w, have) => {
    const list = (/** @type {any[]} */ v) => [...new Set(v.map(String))].join("|"), out = /** @type {string[][]} */ ([]);
    const misses = (/** @type {any[]} */ want, /** @type {any[]} */ h, /** @type {(w: any) => boolean} */ has) => h.length > 0 && !want.every(has);
    if (misses(w.ms_levels || [], have.ms_levels, x => have.ms_levels.includes(x))) out.push(["ms_levels", list(w.ms_levels), list(have.ms_levels)]);
    if (misses(w.polarity || [], have.polarity, x => x === 0 || have.polarity.includes(x))) out.push(["polarity", list(w.polarity), list(have.polarity)]);
    const res = w.resolution || [];
    if (res.length && have.resolution.some((/** @type {string} */ x) => !res.includes(x))) out.push(["resolution", list(res), list(have.resolution)]);
    return out;
  };

  /** what follows the id in the files a step writes, as `endings` of check_names.rs; a step not listed writes `.json`, an empty list can meet no other step */
  const ENDINGS = (() => {
    /** @type {Record<string, string[]>} */ const out = {};
    for (const [ends, ids] of [
      ["", "import.raw export.mztab msn.library_export msn.figure report.methods"], [".mzML", "convert.mzml spectra.centroid"], [".mzidx", "index.mzidx"],
      [".mzfeatf", "features.detect"], [".mzfeat", "features.align features.gapfill tp.suspects"], [".json .mzfeat", "qc.mass_accuracy"],
      [".json .features.mzfeat", "table.kinetic_class"], [".mzfeat .pairing.json", "tp.link"], [".mgf", "spectra.ms2 spectra.chimeric spectra.lookup"],
      [".csv .union.json", "features.union"], [".csv .pair.json", "features.pair"], [".csv .log.json", "quant.targets"], [".json .csv", "quant.curve table.conditions table.covariate table.removal"], [".csv .svg .json", "tp.scheme"], [".csv .json", "tp.chains"],
      [".semi.csv .semi.json", "quant.semi_estimate"], [".fbmn.quant.csv .fbmn.mgf .fbmn.pairs.csv", "export.fbmn_bundle"], [".classes.samples.csv .classes.features.csv .classes.xlsx", "formula.classes"],
      [".csv", "features.table export.table_csv export.inclusion export.annotations msn.table_export quant.calibrate chrom.uv_peaks chrom.transitions structure.moiety"],
    ]) for (const id of ids.split(" ")) out[id] = ends ? ends.split(" ") : [];
    return out;
  })();
  /** the start of a file name that stays in what a step writes for it, as `clean` of run_sched.rs @param {string} name @returns {string} */
  const fileRoot = name => {
    const at = name.lastIndexOf("@"), dot = name.lastIndexOf(".");
    if (at >= 0) return fileRoot(name.slice(0, at)) + "-" + fileRoot(name.slice(at + 1));
    return [...(dot < 0 ? name : name.slice(0, dot))].map(c => /[A-Za-z0-9_-]/.test(c) ? c : "_").join("") || "x";
  };
  /** the plan inputs a step runs once for, null when it runs once for all @param {any} plan @param {any} i @param {any} step @param {(string[] | null)[]} known @returns {string[] | null} */
  const itemsOf = (plan, i, step, known) => {
    if (!step || !step.per_item || !Object.values(step.out || {}).some((/** @type {any} */ p) => p.many)) return null;
    const refs = Object.entries(step.in || {}).filter(([, p]) => /** @type {any} */ (p).many).map(([n]) => (i.ins.find((/** @type {any} */ x) => x[0] === n) || [])[1]).find((/** @type {any} */ r) => r && r.length);
    if (!refs) return null;
    /** @type {Set<string>} */ const out = new Set();
    for (const r of refs) {
      if (r.file != null) { if (plan.inputs.some((/** @type {any} */ f) => f.name === r.file)) out.add(r.file); continue; }
      const up = known[plan.steps.findIndex((/** @type {any} */ x) => x.id === r.instance)];
      if (!up) return null;
      up.forEach(n => out.add(n));
    }
    return [...out];
  };
  /** one problem for each step that would take a name another step already has (a file, or the `<id>.<output>` a second output is kept under), as check_names.rs
   * @param {any} plan @param {{byId: Map<string, any>}} reg @param {any} add */
  const sharedNames = (plan, reg, add) => {
    const order = F.planOrder(plan);
    if (!order) return;
    const stepOf = (/** @type {any} */ i) => { const s = reg.byId.get(i.step); return s && s.version === i.version ? s : null; };
    /** @type {(string[] | null)[]} */ const known = plan.steps.map(() => null);
    for (const k of order) known[k] = itemsOf(plan, plan.steps[k], stepOf(plan.steps[k]), known);
    const roots = plan.inputs.map((/** @type {any} */ f) => fileRoot(f.name));
    // two inputs with one root get a hash in the name (`file_roots`), which no step id meets: the full name stands for it here
    const rootOf = (/** @type {string} */ n) => { const r = fileRoot(n), low = r.toLowerCase(); return roots.filter((/** @type {string} */ x) => x.toLowerCase() === low).length > 1 ? r + "/" + n : r; };
    /** @type {Map<string, any>} */ const taken = new Map();
    for (const [k, i] of plan.steps.entries()) {
      const step = stepOf(i), items = known[k];
      if (!step) continue;
      const stems = items ? items.map(n => i.id + "-" + rootOf(n)) : [i.id], ends = ENDINGS[i.step] || [".json"];
      const names = [...stems.flatMap(s => ends.map(e => ["f", s + e])), ["k", i.id], ...Object.keys(step.out || {}).slice(1).map(p => ["k", i.id + "." + p])];
      let told = false;
      for (const [kind, name] of names) {
        // `a.json` and `A.json` are one file on most Mac and Windows disks
        const key = kind + (kind === "f" ? name.toLowerCase() : name);
        if (!taken.has(key)) taken.set(key, i.id);
        const first = taken.get(key);
        if (!told && first !== i.id) { told = true; add(i, "", "err.flow.instance.output", { first, second: i.id, name }); }
      }
    }
  };

  /** the check of a plan for a platform; returns every problem in file order, cycles last
   * @param {any} plan the result of F.normalize @param {{steps: any[], byId: Map<string, any>}} reg @param {"native" | "wasm"} platform */
  function check(plan, reg, platform) {
    const { st, add, stepLevel, paramsOf, portsOf } = makeChecker(plan, reg, platform);
    plan.steps.forEach((/** @type {any} */ i, /** @type {number} */ k) => { if (plan.steps.slice(0, k).some((/** @type {any} */ x) => x.id === i.id)) add(i, "", "err.flow.instance.duplicate"); });
    sharedNames(plan, reg, add);
    const duplicates = st.problems; st.problems = [];
    const order = F.planOrder(plan) || plan.steps.map((/** @type {any} */ _, /** @type {number} */ k) => k);
    const seen = plan.steps.map(() => ({ resolution: [], polarity: [], ms_levels: [] }));
    /** @type {any[][]} */ const byInstance = plan.steps.map(() => []);
    for (const k of order) {
      const i = plan.steps[k], before = st.problems.length, step = stepLevel(i);
      if (step) {
        paramsOf(i, step); portsOf(i, step, seen);
        // the resolution and the polarity of the series pass to everything made from it; the MS levels only to the outputs that still are scans
        const o = observedBy(plan, i, seen);
        if (!Object.values(step.out || {}).some((/** @type {any} */ x) => ["raw", "mzml", "mzidx"].includes(x.type))) o.ms_levels = [];
        seen[k] = o;
      }
      byInstance[k] = st.problems.splice(before);
    }
    const all = [...duplicates, ...byInstance.flat()];
    const at = (/** @type {any} */ p) => plan.steps.findIndex((/** @type {any} */ x) => x.id === p.instance);
    st.problems = all.map((p, n) => [p, n]).sort((a, b) => at(a[0]) - at(b[0]) || a[1] - b[1]).map(x => x[0]);
    for (const k of cyclic(plan)) add(plan.steps[k], "", "err.flow.cycle");
    return st.problems;
  }
  F.check = check;
  /** the line the Rust test helper and the shared cases use: instance|port|key|k=v,k=v @param {any} p */
  F.problemLine = p => `${p.instance}|${p.port}|${p.key}|${Object.entries(p.params).map(([k, v]) => k + "=" + v).join(",")}`;
})();
