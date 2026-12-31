// @ts-check
// @ts-strict
// TPMINE-PRIVATE  The pool of the Pipeline panel (32_pipeline.js) in the desktop app: the same calls as createFeatPool of feat-worker.js (crateVersion, preview, detectAll, align,
// hypotheses, evidence), but every step is a native route `feat/*` of the app (crates/mzlab-desktop/src/feat.rs): the .mzidx are the ones of the app's index folder, the
// .mzfeatf stay in the app (the page names the files, never sends them) and the table comes back as bytes. No wasm-feat/ and no OPFS here.
// Imported from a blob by 32_pipeline.js (`QTOOLS.ctx.files["feat-desktop-pool.js"]`) when the page runs in the app.

const BASE = /Windows/.test(navigator.userAgent) ? "http://mzlab.localhost/" : "mzlab://localhost/";
const CHUNK = 32 << 20;
const PIECE = 8 << 20;   // a range of a table file the app wrote (`feat/table` `export_bytes`)
const DETECT_LANES = 4;

/** an engine error is `{error_key, params}`: the Error carries `key` and `params` as the pool's errors do (feat-run.js tests `key === "error.featMemory"`) @param {string} t */
function failure(t) {
  /** @type {any} */ let e;
  try { const j = JSON.parse(t); e = new Error(j.params && j.params.detail || j.error_key || t); e.key = j.error_key; e.params = j.params || {}; } catch (_) { e = new Error(t); }
  return e;
}
/** @param {string} op @param {Record<string, any>} [p] @returns {Promise<Response>} */
async function call(op, p) {
  const r = await fetch(BASE + "rpc", { method: "POST", body: JSON.stringify({ op, ...p }) });
  if (r.status !== 200) throw failure(await r.text());
  return r;
}
/** @param {string} op @param {Record<string, any>} [p] */
const json = async (op, p) => JSON.parse(await (await call(op, p)).text());
/** the text files of a campaign folder as the app reads them @param {{ path: string, file: File }[]} files */
async function texts(files) {
  const out = [];
  for (const f of files) if (/\.(csv|tsv|toml|json|jsonl|mgf|txt|ms|msp)$/i.test(f.path)) out.push({ path: f.path, text: await f.file.text() });
  return out;
}
/** the table the last align or evidence step holds in the app (`total` = the `bytes` that step answered) @param {number} total @returns {Promise<Uint8Array>} */
async function tableBytes(total) {
  const out = new Uint8Array(total);
  for (let off = 0; off < total; off += CHUNK) out.set(new Uint8Array(await (await call("feat/table", { kind: "bytes", off, len: CHUNK })).arrayBuffer()), off);
  return out;
}
/** `run()` (a `feat/align` of the app) with `tell` handed the step `feat/progress` answers every half second while it runs, as the .wasm hands the site's worker @template T @param {() => Promise<T>} run @param {(s: any) => void} tell @returns {Promise<T>} */
async function aligning(run, tell) {
  let on = true;
  const poll = async () => { while (on) { await new Promise(r => setTimeout(r, 500)); if (on) try { tell(await json("feat/progress")); } catch (_) { /* a missed step: the next one says it */ } } };
  poll();
  try { return await run(); } finally { on = false; }
}
/** a table file (`feat/table` `export`, `export_kind` in `p`): the app writes it in pieces to a file of its own (an engine error is thrown here); the answer is its pieces of
 *  at most 8 MiB, read in order, and the file is dropped after the last @param {Record<string, any>} p @returns {Promise<AsyncGenerator<Uint8Array>>} */
export async function tableFile(p) {
  const r = await json("feat/table", { kind: "export", ...p });
  return (async function* () {
    try { for (let off = 0; off < r.bytes; off += PIECE) yield new Uint8Array(await (await call("feat/table", { kind: "export_bytes", part: r.part, off, len: PIECE })).arrayBuffer()); }
    finally { call("feat/table", { kind: "export_drop", part: r.part }).catch(() => undefined); }
  })();
}
/** the name the app knows a file by, from the OPFS-like path or name of the panel (`mzlab/idx/<name>.mzidx`) @param {string} s */
const nameOf = s => s.replace(/^.*\//, "").replace(/\.mzidx$/, "");
/** the recipe is the JSON text of the six numbers (or empty) @param {any} r */
const recipeText = r => (typeof r === "string" ? r : r ? JSON.stringify(r) : "");

/** the proof of the other polarity: the run of the other polarity replaces the held table, so the app sets the held run aside before it (`polpairBegin`) and takes it back after the pairing (`crossPolarity`, the `polpair/1` text; `pol` = polarity of the run set aside) @param {any} pool */
function withPolpair(pool) {
  pool.polpairBegin = async () => { await json("feat/polpair", { step: "stash" }); };
  pool.crossPolarity = async (/** @type {{ pol: number }} */ a) => (await call("feat/polpair", { step: "pair", pol: a.pol })).text();
  return pool;
}
/** the `famiglia/1` record of one file with the proofs of its arcs @param {any} pool */
function withFamily(pool) {
  pool.family = (/** @type {{ name: string }} */ file, /** @type {any} */ recipe) => json("feat/family", { name: nameOf(file.name), recipe: recipeText(recipe) });
  return pool;
}
/** the `estimates/1` of one file as `features.estimate` writes it, with its `nominal` member (`feat/estimate`, the `flow_estimate` of the `.wasm`) @param {any} pool */
function withEstimate(pool) {
  pool.estimate = (/** @type {{ name: string }} */ file, /** @type {string} */ params) => json("feat/estimate", { name: nameOf(file.name), params: params || "{}" });
  return pool;
}
/** @param {{ notify?: (key: string, params?: any) => void }} [opts] */
export function createDesktopPool(opts = {}) {
  const pool = {
    onProgress: /** @type {((p: any) => void) | null} */ (null),
    notify: opts.notify || (() => {}),
    /** the names (with `.mzidx`, as the panel lists the OPFS files) of the files the app has an index of */
    async listIdx() { return (/** @type {string[]} */ (await json("feat/files"))).map(n => n + ".mzidx"); },
    async crateVersion() { return json("feat/version"); },
    /** @param {{ name: string, path?: string }} file @param {any} recipe */
    async preview(file, recipe) {
      const t0 = performance.now(), r = await json("feat/preview", { name: nameOf(file.name), recipe: recipeText(recipe) });
      const ms = Math.round(performance.now() - t0);
      if (pool.onProgress) pool.onProgress({ phase: "preview", name: file.name, done: 1, total: 1, ms });
      return { ...r, ms, crate: await json("feat/version") };
    },
    /** L1-L3 of every file: the .mzfeatf stay in the app, the list holds an empty placeholder per file @param {{ name: string }[]} files @param {any} recipe */
    async detectAll(files, recipe) {
      const text = recipeText(recipe), out = files.map(() => new Uint8Array(0));
      let next = 0, done = 0;
      // the app bounds the files running at once (its own pool): the page keeps a few requests open so that no core waits
      const lane = async () => {
        while (next < files.length) {
          const f = files[next++], t0 = performance.now();
          await json("feat/detect", { name: nameOf(f.name), recipe: text });
          if (pool.onProgress) pool.onProgress({ phase: "detect", name: f.name, done: ++done, total: files.length, ms: Math.round(performance.now() - t0) });
        }
      };
      await Promise.all(Array.from({ length: Math.min(DETECT_LANES, files.length) }, lane));
      return out;
    },
    /** L4-L6 @param {Uint8Array[]} _stored @param {string[]} paths @param {any} recipe */
    async align(_stored, paths, recipe) {
      const t0 = performance.now();
      const r = await aligning(() => json("feat/align", { names: paths.map(nameOf), recipe: recipeText(recipe) }), s => { if (pool.onProgress && s.total > 1) pool.onProgress({ phase: "align", done: s.done, total: s.total }); });
      if (pool.onProgress) pool.onProgress({ phase: "align", ms: Math.round(performance.now() - t0) });
      return tableBytes(r.bytes);
    },
    /** mzmine-like (Attributio) engine: the features of every file (`feat/untargeted/detect`), the .mzfeatf stay in the app @param {{ name: string }[]} files @param {any} params */
    async detectAllUnt(files, params) {
      const text = recipeText(params), out = files.map(() => new Uint8Array(0));
      let next = 0, done = 0;
      const lane = async () => {
        while (next < files.length) {
          const f = files[next++], t0 = performance.now();
          await json("feat/untargeted/detect", { name: nameOf(f.name), params: text });
          if (pool.onProgress) pool.onProgress({ phase: "detect", name: f.name, done: ++done, total: files.length, ms: Math.round(performance.now() - t0) });
        }
      };
      await Promise.all(Array.from({ length: Math.min(DETECT_LANES, files.length) }, lane));
      return out;
    },
    /** mzmine-like engine: join + gap filling of the series (`feat/untargeted/align`) @param {Uint8Array[]} _stored @param {string[]} paths @param {any} params */
    async alignUnt(_stored, paths, params) {
      const t0 = performance.now();
      const r = await json("feat/untargeted/align", { names: paths.map(nameOf), params: recipeText(params) });
      if (pool.onProgress) pool.onProgress({ phase: "align", ms: Math.round(performance.now() - t0) });
      return tableBytes(r.bytes);
    },
    /** L7: `{ state, tried, found, registry, ms }` (the state of the hypotheses stays in the app) @param {any} a */
    async hypotheses(a) {
      const t0 = performance.now(), rules = a.rules instanceof Uint8Array ? new TextDecoder().decode(a.rules) : a.rules;
      const r = await json("feat/hypotheses", { names: a.paths.map(nameOf), rules, parent: a.parent, parent_rt: a.parentRt, structure: a.structure || "", recipe: recipeText(a.recipe) });
      const ms = Math.round(performance.now() - t0);
      if (pool.onProgress) pool.onProgress({ phase: "hypotheses", ms });
      return { state: null, tried: r.tried, found: r.found, registry: r.registry, ms };
    },
    /** L8-L9: `{ table }` with the proofs; a NaN becomes null, which the app reads as no value @param {any} a */
    async evidence(a) {
      const t0 = performance.now();
      const r = await json("feat/evidence", { minutes: a.minutes, parent_mz: a.parentMz, parent_rt: a.parentRt, recipe: recipeText(a.recipe) });
      if (pool.onProgress) pool.onProgress({ phase: "proofs", ms: Math.round(performance.now() - t0) });
      return { table: await tableBytes(r.bytes) };
    },
    /** a view of the table the last step holds in the app (`feat/table`): `kind` = samples (no table needed) | qc | view | report | export | ms2, the answer is the engine's text @param {string} kind @param {Record<string, any>} [p] */
    async table(kind, p) { return (await call("feat/table", { kind, ...p })).text(); },
    /** the MS2 text (FBMN `.mgf`, SIRIUS `.ms`) of the table: the best MS2 of each row is read from the index of its file @param {{ samples: string, spec: string, sha: string, pol: number, kind: string, paths: string[] }} a */
    ms2File(a) { return pool.table("ms2", { samples: a.samples, spec: a.spec, sha256: a.sha, polarity: a.pol, export_kind: a.kind, names: a.paths.map(nameOf) }); },
    /** the traces of one row (`row_traces/2`): XIC of every file, MS1 at the best apex and MS2, read from the index of each file @param {{ samples: string, sha: string, id: number, ppm: number, paths: string[] }} a */
    rowTraces(a) { return pool.table("row_traces", { samples: a.samples, sha256: a.sha, id: a.id, ppm: a.ppm, names: a.paths.map(nameOf) }); }, /** the `row_traces_set/1` of the rows `ids` ([] = every row), the `.mztraces` of a phone; a native call cannot be stopped, the page drops its answer @param {any} a */ rowTracesSet(a) { return pool.table("row_traces_set", { samples: a.samples, sha256: a.sha, ids: a.ids, ppm: a.ppm, names: a.paths.map(nameOf) }); }, /** `{"spectra":[..]}`, the MS1 at the apex of each row (`ids`, [] = every row) in each file, for `ion fit` @param {any} a */ rowIsoSpectra(a) { return pool.table("row_iso_spectra", { samples: a.samples, sha256: a.sha, ids: a.ids, names: a.paths.map(nameOf) }); }, /** the `why-missing/1` of an ion the table does not show: the index of each file by name, its `.mzfeatf` as base64 (null: not kept) @param {any} a */ rowWhy(a) { return pool.table("why", { samples: a.samples, sha256: a.sha, request: a.request, names: a.paths.map(nameOf), dets: a.dets }); },
    /** the interpretation of the rows (`interp/1`): the app holds the table and replaces it with the one that has the block @param {{ parent: string, registry: string, polarity: number, paths: string[], infusion: number[], qc: number[] }} a */
    async interpBuild(a) {
      const r = await json("feat/interp/build", { parent: a.parent, registry: a.registry, polarity: a.polarity, names: a.paths.map(nameOf), infusion: a.infusion, qc: a.qc });
      return tableBytes(r.bytes);
    },
    /** the `interp/1` of one row of the held table, as text ("null" when it was not interpreted) @param {{ id: number }} a */
    async interpRow(a) { return (await call("feat/interp/row", { id: a.id })).text(); },
    /** candidate compositions of one feature from its MS1 spectrum (`feat/formula_id`, the JSON `formula_id/1`) @param {{ mz: number[], y: number[], featureMz: number, params?: string }} a */
    async formulaId(a) { return (await call("feat/formula_id", { mz: Array.from(a.mz), y: Array.from(a.y), feature_mz: a.featureMz, params: a.params || "" })).text(); },
    /** the table of levels of a campaign folder (admin mode): the app reads the text files the page sends and answers `{summary, text}`; same result as the pool of the browser @param {{ path: string, file: File }[]} files @param {string} root @param {string} [kind] */
    async attributioAnnotate(files, root, kind = "json") {
      const r = await json("feat/attributio/annotate", { root, kind, files: await texts(files) });
      return { summary: r.summary, bytes: new TextEncoder().encode(r.text) };
    },
    /** the Banco 2b: the review of one feature of the folder, the object of the native route `feat/attributio/review` @param {{ path: string, file: File }[]} files @param {string} root @param {string} pol @param {number} id */
    async attributioReview(files, root, pol, id) { return json("feat/attributio/review", { root, kind: "review", pol, id, files: await texts(files) }); },
    /** the decisions file after a decision (JSON text); the app writes nothing, the page saves it through the folder handle or downloads it @param {{ path: string, file: File }[]} files @param {string} root @param {string} decision */
    async attributioDecision(files, root, decision) {
      const r = await json("feat/attributio/review", { root, kind: "decision", decision, files: await texts(files) });
      return { summary: { path: r.path, added: r.added, replaced: r.replaced, unchanged: r.unchanged, written: r.written }, text: r.text };
    },
    /** an export of the folder (schymanski | publication | quantify | gradient | evidence): the native route `feat/attributio/export`, same answer as the pool of the browser @param {{ path: string, file: File }[]} files @param {string} root @param {string} kind @param {{ matrix?: string, generated?: string }} [extra] */
    async attributioExport(files, root, kind, extra = {}) { return json("feat/attributio/export", { ...extra, root, kind, files: await texts(files) }); },
    async attributioMs2(files, root, request) { return json("feat/attributio/ms2", { root, request: JSON.stringify(request), files: await texts(files) }); },
    /** a table of another program (mzMine, FBMN/GNPS2, MS-DIAL) from its files: the table as JSON text, the readers are the native route `feat/import` @param {{name: string, sha256: string, text: string}[]} files @param {number} pol @param {number} maxFeatures */
    async importBuild(files, pol, maxFeatures) { return (await call("feat/import", { kind: "build", files, pol, max_features: maxFeatures })).text(); },
    /** `check_structure` of many annotations at once: the list of the answers (`{ok, ppm, adduct}`) @param {{formula: string, precursor: number | null, adduct: string, pol: number, tol: number}[]} calls */
    async checkStructures(calls) { return json("feat/import", { kind: "check_structure", calls }); },
    /** `grafo/1` of a SMILES (formula, groups, cleavages): the text of the native route `feat/grafo` @param {string} smiles */
    async analyse(smiles) { return (await call("feat/grafo", { kind: "analyse", smiles })).text(); },
    /** `posiz/1` of a product (the classes of positions its MS2 supports): the text of the native route `feat/grafo` @param {string} smiles @param {string} transform @param {string} peaks JSON `[[mz, int], ..]` @param {number} tol @param {boolean} ppm @param {boolean} positive @param {string} [reatt] the `reatt/1` text of the parent («» = none): the report also carries `prior` */
    async positions(smiles, transform, peaks, tol, ppm, positive, reatt) { return (await call("feat/grafo", { kind: "positions", smiles, transform, peaks, tol, ppm, positive, reatt: reatt || "" })).text(); },
    /** `reatt/1` of a SMILES (reactivity of the parent): the text of the native route `feat/grafo` @param {string} smiles @param {string} opts JSON `{"solvent": "water"|"none", "conformers": 1-16}` or "" */
    async reactivity(smiles, opts) { return (await call("feat/grafo", { kind: "reactivity", smiles, opts })).text(); },
    /** an operation of samples/1 (propose, validate, per_tp, canonical, digest) of the native engine: the text it answers @param {string} op @param {string} input */
    async samples(op, input) { return (await call("finder/samples", { cop: op, input })).text(); },
    cancel() {},
    resume() {},
  };
  return withEstimate(withFamily(withPolpair(pool)));
}
