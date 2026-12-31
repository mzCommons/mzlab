// @ts-check
// TPMINE-PRIVATE  Table engine and step «Quality control» of the Feature table (window.PIPEQC). The third .wasm of mzFinder (crates/mzlab-feat-table-wasm, loaded here the first time a table is shown)
// gives every number: qc/2, the view (counts of the rows kept) and the rows of the sheet; this file only loads it, draws and formats. CONTRACT lists the keys of those JSON that the page reads
// (tests/test_pipeline_contract.py checks them against the real output of the engine). Every chart has its table (TDATI). Texts in English (mzFinder convention).
(() => {
  "use strict";
  const G = /** @type {any} */ (window);
  const esc = (/** @type {any} */ s) => String(s ?? "").replace(/[&<>"]/g, c => /** @type {any} */ ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);
  /** keys of the JSON of the engine that the page shows or uses */
  const CONTRACT = {
    qc: ["schema", "file", "groups", "standard_cv", "blanks", "m1_over_m", "discarded", "blank_peaks"], blankPeak: ["id", "column", "area", "previous_column", "carryover_pct"], blank: ["file", "rows", "rows_with_peak"], m1: ["rows", "min", "median", "max"], rejected: ["rule", "rows"], qcFile: ["file", "detected", "targeted", "filled", "absent", "total_area"], qcGroup: ["kind", "group", "time_min", "file", "rows", "median_cv"],
    view: ["digest", "rows", "factors", "counts"],
    row: ["schema", "id", "mz", "rt", "rt_lo", "rt_hi", "charge", "quality", "iso_m1", "ms2", "ident", "cells"], rowQuality: ["shape", "snr", "fwhm", "flags"], rowMs2: ["file", "purity"], rowIdent: ["neutral", "adduct", "sources"], rowCell: ["file", "type", "time", "area", "height", "apex_rt", "width", "state"],
    traces: ["schema", "id", "mz", "ppm", "xic", "ms1", "ms2"], traceXic: ["file", "rt", "y"], traceMs1: ["file", "rt", "mz", "y"], traceMs2: ["file", "prec", "own", "mz", "y"], counts: ["rows", "kept", "discarded"],
    plausible: ["schema", "rows", "summary", "checks"], plausibleCheck: ["id", "flag", "count", "limit", "rows", "missing"],
    report: ["crate", "table_sha256", "samples_sha256", "rows", "file", "cells", "view", "qc"], cells: ["detected", "targeted", "filled", "absent"], reportView: ["params", "counts"], rows: ["hojas"], sheet: ["nombre", "filas"],
  };
  const hex = (/** @type {ArrayBuffer} */ b) => [...new Uint8Array(b)].map(x => x.toString(16).padStart(2, "0")).join("");
  /** @type {Record<string, any>} */ const mods = {};
  /** a .wasm of wasm-feat/manifest.json (`table`, `slots`, `msngrafo`, `molkit`), verified against its SHA-256 and loaded once, also when two keys name the same file */
  async function engine(/** @type {string} */ base, /** @type {string} */ key = "table") {
    if (mods[key]) return mods[key];
    const u = (/** @type {string} */ p) => new URL("wasm-feat/" + p, base).href, man = await (await fetch(u("manifest.json"))).json(), t = man[key];
    if (!t) throw Object.assign(new Error("error.featFailed"), { key: "error.featFailed" });
    if (mods[t.js]) return (mods[key] = mods[t.js]);
    const bytes = await (await fetch(u(t.wasm))).arrayBuffer();
    if (t.sha256 && hex(await crypto.subtle.digest("SHA-256", bytes)) !== t.sha256) throw Object.assign(new Error("error.featWasmHash"), { key: "error.featWasmHash" });
    const m = await import(u(t.js));
    await m.default({ module_or_path: bytes });
    return (mods[key] = mods[t.js] = m);
  }
  /** an error of the engine is a JSON text `{error_key, params}`: becomes an Error with `key` and `params` */
  const fail = (/** @type {any} */ e) => {
    let j = null; try { j = JSON.parse(String(e)); } catch (_) { /* not JSON */ }
    return Object.assign(new Error(j ? j.error_key : String(e && e.message || e)), j ? { key: j.error_key, params: j.params } : {});
  };

  /** the samples/1 the engine proposes with the roles, times, series and levels the user confirmed (same order of the files): the table has no infusion role, so an infusion counts as a sample without a time */
  function withRoles(/** @type {string} */ proposed, /** @type {any[]} */ cs) {
    const doc = JSON.parse(proposed);
    if (doc.samples.length !== cs.length) return proposed;
    doc.samples.forEach((/** @type {any} */ s, /** @type {number} */ i) => {
      const c = cs[i], inf = c.kind === "infusion";
      s.kind = inf ? "sample" : c.kind; s.time_min = s.time = inf ? null : c.time_min; s.time_unit = "min"; s.time_confirmed = s.time != null;
      // without its series a file would count as a replicate of the other series at the same time; without its place and its batch a blank has no injection before it
      for (const k of ["injection_order", "acquired", "batch", "series", "group", "replicate", "concentration", "concentration_unit", "istd", "sample_id", "reinjection"]) if (c[k] !== undefined) s[k] = c[k];
    });
    return JSON.stringify(doc);
  }

  /** the .mzidx of the files of the table, in its order: `a.paths()` where the caller knows them, else the plain path of each name */
  const indexPaths = async (/** @type {any} */ a) => (a.paths ? a.paths() : a.names.map((/** @type {string} */ n) => "mzlab/idx/" + n + ".mzidx"));

  /** the traces of a row from the .mzidx of the series, read by the pool (OPFS in the page, the index folder in the app); `a.pool` gives it */
  async function tracesVia(/** @type {any} */ a, /** @type {Uint8Array} */ bytes, /** @type {string} */ samples, /** @type {number} */ id, /** @type {number} */ ppm) {
    const pool = await a.pool();
    return pool.rowTraces({ table: bytes, samples, sha: await G.UNT.sha256Hex(bytes), id, ppm, paths: await indexPaths(a) });
  }

  /** the `row_traces/2` text the card draws its charts from; "" when the .mzidx cannot be read (the page then says that no trace was read) */
  const cardTraces = (/** @type {any} */ a, /** @type {Uint8Array} */ bytes, /** @type {string} */ samples, /** @type {number} */ id) => tracesVia(a, bytes, samples, id, 0).catch(() => "");

  /** candidate compositions of a row (`formula_id/1`) from its MS1 spectrum, computed by the pool (the `.wasm` `untargeted` in the page, the native route in the app) */
  async function compositionVia(/** @type {any} */ a, /** @type {number[]} */ mz, /** @type {number[]} */ y, /** @type {number} */ featureMz, /** @type {string} */ params) {
    const pool = await a.pool();
    return JSON.parse(await pool.formulaId({ mz, y, featureMz, params }));
  }

  /** the interpretation of the rows (`interp/1`): the block is built once, on the first row asked for, from the .mzidx of the series (`a.interp` = { parent (JSON), registry (text|bytes), pol, infusion (positions of the infusion files, may be empty) }); `rows` keeps the rows already read, for the Identity column */
  function interpFeed(/** @type {any} */ a, /** @type {Uint8Array} */ bytes, onBuilt = /** @type {((built: Promise<Uint8Array>) => void) | null} */ (null)) {
    const o = a.interp; if (!o) return {};
    /** @type {Map<number, any>} */ const rows = new Map();
    /** @type {Promise<{ pool: any, table: Uint8Array }> | null} */ let built = null;
    const registry = typeof o.registry === "string" ? o.registry : o.registry ? new TextDecoder().decode(o.registry) : "";
    const build = () => built || (built = ((p) => { if (onBuilt) onBuilt(p.then(b => b.table)); return p; })(a.pool().then(async (/** @type {any} */ pool) => ({ pool, table: await pool.interpBuild({ table: bytes, parent: o.parent, registry, polarity: o.pol < 0 ? -1 : 1, infusion: o.infusion, qc: o.qc, paths: await indexPaths(a) }) }))));
    return {
      interp: async (/** @type {number} */ id) => {
        if (rows.has(id)) return rows.get(id);
        const b = await build(), r = JSON.parse(await b.pool.interpRow({ table: b.table, id }));
        rows.set(id, r); return r;
      },
      interpCached: (/** @type {number} */ id) => rows.get(id) || null,
    };
  }

  /** `useLinks(text, id)` of a session: the ms2links/1 that the row and the MS2 slot read from now on, checked at once against the table by `row(id)` (`id` a row of the table),
   *  so a links file of another table is `err.ms2links.table` here and the session keeps the links it had; an empty text drops them */
  const linksSetter = (/** @type {any} */ a, /** @type {(id: number) => any} */ row) => async (/** @type {string} */ text, /** @type {number} */ id) => {
    const before = a.links; a.links = text;
    try { await row(id); } catch (e) { a.links = before; throw e; }
  };
  /** `usePillars(text, id)` of a session: the pillars/1 of tp.pillars that the link slot reads from now on. A file made for another table is `err.pillars.table`: its
   *  `table.sha256` is not this table's (matched by bytes, never by name), or the engine finds another row count, id or m/z at `slots(id)`; the session then keeps what it had */
  /** `useSemi(text, id)` of a session: the CSV of quant.semi_estimate that the semi slot reads from now on; a CSV of another table is `err.semi.table` (the engine checks the row count, ids and m/z at `slots(id)`) and the session keeps what it had */
  const semiSetter = (/** @type {any} */ a, /** @type {any} */ s) => async (/** @type {string} */ text, /** @type {number} */ id) => {
    const before = a.semi; a.semi = text;
    try { await s.slots(id); } catch (e) { a.semi = before; throw e; }
  };
  const pillarsSetter = (/** @type {any} */ a, /** @type {any} */ s) => async (/** @type {string} */ text, /** @type {number} */ id) => {
    const made = text ? ((() => { try { return JSON.parse(text); } catch (_) { return null; } })() || {}).table : null, sha = made && made.sha256;
    if (sha && sha !== s.sha) throw fail(JSON.stringify({ error_key: "err.pillars.table", params: { field: "sha256", detail: String(sha).slice(0, 12) + "…" } }));
    const before = a.pillars; a.pillars = text;
    try { await s.slots(id); } catch (e) { a.pillars = before; throw e; }
  };

  /** a session on one table: `a` = { interp (optional, see interpFeed), base, bytes (.mzfeat), names (stems of the files), inputs ([{name, sha256}] of the table), pol, pool() (for the traces),
   *  links (optional: the ms2links/1 text of features.ms2_link, read by the row and the MS2 slot), pillars (optional: the pillars/1 text of tp.pillars, read by the link slot), semi (optional: the CSV of quant.semi_estimate, read by the semi slot) } */
  async function open(/** @type {any} */ a) {
    if (window.MZLAB_DESKTOP) return openNative(a);
    const m = await engine(a.base), bytes = /** @type {Uint8Array} */ (a.bytes), size = bytes.length;
    const read = (/** @type {any} */ _, /** @type {number} */ off, /** @type {number} */ len) => bytes.slice(off, off + len);
    const sha = await G.UNT.sha256Hex(bytes);
    /** @type {(fn: () => string) => any} */ const run = fn => { try { return fn(); } catch (e) { throw fail(e); } };
    /** the file an export writes in pieces to `write(offset, bytes)`, as a Blob (the pieces are never joined into one string) @type {(fn: (w: (off: number, b: Uint8Array) => void) => string) => Blob} */
    const sinkBlob = fn => { const parts = /** @type {BlobPart[]} */ ([]); run(() => fn((_, b) => { parts.push(/** @type {BlobPart} */ (b.slice())); })); return new Blob(parts); };
    const proposed = run(() => m.table_samples(JSON.stringify({ files: a.names.map((/** @type {string} */ n, /** @type {number} */ i) => ({ name: n + ".mzML", sha256: (a.inputs[i] || {}).sha256 || "" })) })));
    const samples = a.samples ? withRoles(proposed, a.samples) : proposed;
    const s = {
      samples, sha, size, bytes,
      qc: (/** @type {string} */ spec) => JSON.parse(run(() => m.table_qc(read, size, samples, spec))),
      view: (/** @type {string} */ spec) => JSON.parse(run(() => m.table_view(read, size, samples, spec))),
      rows: async (/** @type {string} */ spec) => JSON.parse(await sinkBlob(w => m.export_table(read, size, samples, spec, sha, a.pol, "xlsx_rows_qc", w)).text()).hojas[0].filas,
      report: (/** @type {string} */ spec) => JSON.parse(run(() => m.table_report(read, size, samples, spec, sha))),
      row: (/** @type {number} */ id) => JSON.parse(run(() => m.table_row(read, size, samples, id, a.links || ""))),
      slots: async (/** @type {number} */ id) => { const sl = await engine(a.base, "slots"); return JSON.parse(run(() => sl.table_slots(read, size, samples, id, a.output || "", a.links || "", a.pillars || "", a.semi || ""))); },
      kinetics: async (/** @type {number} */ id) => { const sl = await engine(a.base, "slots"); return JSON.parse(run(() => sl.table_kinetics(read, size, samples, id, a.output || ""))); },
      // the user tags of the rows (`tags/1`): the text after one edit; `request` is {doc, op, id, word, actor} (the bytes of the app and of `mzlab-cli table tag`)
      tags: (/** @type {string} */ request) => run(() => m.table_tags(read, size, samples, request)),
      // the mobility and the CCS of the rows (`row-mobility/1`): what to read in each file, or the document of the answers (the bytes of the app and of `mzlab-cli table mobility`)
      mobility: async (/** @type {string} */ request) => run(() => m.table_mobility(read, size, samples, request)),
      // «Compare with table» (`tablediff/1`): this table against the bytes of another `.mzfeat` (the bytes of the app and of `mzlab-cli table diff`)
      diff: (/** @type {Uint8Array} */ other, /** @type {string} */ params) => run(() => m.table_diff(read, size, (/** @type {any} */ _, /** @type {number} */ off, /** @type {number} */ len) => other.slice(off, off + len), other.length, params, samples, false)),
      uvQuery: async (/** @type {number} */ id) => { const sl = await engine(a.base, "slots"); return run(() => sl.table_uv_query(read, size, samples, id)); },   // the table's side of the UV-Vis slot (text, for api/pdauv)
      // feature-card/1: the table's side from `slots`, the page drawn by `msngrafo` (the bytes of the app and of `mzlab-cli table card`); `uv` is the feature-uv/1 of Show ('' none),
      // `dec` the feature-decisions/1 ('' none), whose structure `molkit` draws (loaded only then)
      card: async (/** @type {number} */ id, uv = "", dec = "") => { const tr = await cardTraces(a, bytes, samples, id), sl = await engine(a.base, "slots"), fig = await engine(a.base, "msngrafo"), mk = dec ? await engine(a.base, "molkit") : null;
        return run(() => fig.card_page(sl.table_card_docs(read, size, samples, id, a.output || "", a.links || ""), tr, uv || undefined, mk ? mk.card_decisions(dec) : undefined, a.output || "", sha, window.MZLAB_BUILD || "")); },
      // the assistant's structure proposals (TP_Mine/lazy/struct-ai.js): the card's docs (`slots`), the task and the checked answer (`molkit`, the bytes of the app and of `llm context`)
      cardDocs: async (/** @type {number} */ id) => { const sl = await engine(a.base, "slots"); return run(() => sl.table_card_docs(read, size, samples, id, a.output || "", a.links || "")); },
      structure: async (/** @type {"structure_task" | "structure_proposals"} */ kind, /** @type {string} */ req) => { const mk = await engine(a.base, "molkit"); return run(() => mk[kind](req)); },
      tpTable: () => JSON.parse(run(() => m.tp_table(read, size, samples, ""))),
      plausible: () => JSON.parse(run(() => m.table_plausible(read, size, plausibleOptions(a)))),
      // the fifteen checks (`tabcheck/1`) the assistant of the Flow reads
      check: (/** @type {string} */ spec) => JSON.parse(run(() => m.table_check(read, size, samples, spec, a.pol, ""))),
      // the series file by file (`series-qc/1`, `mzlab-cli table qc --series`); `asked`: {control, control_change}
      seriesQc: (/** @type {any} */ asked) => JSON.parse(run(() => m.table_series_qc(read, size, samples, "", JSON.stringify(asked || {})))),
      // the evidence of the rows joined by id, or the shortlist (`row-evidence/1`, `mzlab-cli table evidence`); `asked`: {ids, shortlist, keep, candidates, formulas}
      evidence: (/** @type {any} */ asked) => JSON.parse(run(() => m.table_row_evidence(read, size, samples, JSON.stringify(asked)))),
      traces: async (/** @type {number} */ id, /** @type {number} */ ppm) => JSON.parse(await tracesVia(a, bytes, samples, id, ppm)),
      composition: (/** @type {number[]} */ mz, /** @type {number[]} */ y, /** @type {number} */ featureMz, /** @type {string} */ params) => compositionVia(a, mz, y, featureMz, params),
      file: (/** @type {string} */ spec, /** @type {string} */ kind) => sinkBlob(w => m.export_table(read, size, samples, spec, sha, a.pol, kind, w)),
      ...interpFeed(a, bytes),
    };
    return Object.assign(s, { useLinks: linksSetter(a, s.row), usePillars: pillarsSetter(a, s), useSemi: semiSetter(a, s) });
  }

  /** a `feat/grafo` kind of the app (the `chem` functions of molkit, natively), its error as {key, params} @param {string} kind @param {string} request */
  const grafo = async (kind, request) => {
    const r = await fetch((/Windows/.test(navigator.userAgent) ? "http://mzlab.localhost/" : "mzlab://localhost/") + "rpc", { method: "POST", body: JSON.stringify({ op: "feat/grafo", kind, request }) }), t = await r.text();
    if (r.status !== 200) { let e = /** @type {any} */ ({}); try { e = JSON.parse(t); } catch (_) { /* not JSON */ } throw fail(JSON.stringify({ error_key: e.error_key || "err.llm.module", params: e.params || {} })); }
    return t;
  };

  /** base64 of bytes, built in pieces (one String.fromCharCode call per 32 KiB) @param {Uint8Array} b */
  const base64Of = b => { let t = ""; for (let i = 0; i < b.length; i += 0x8000) t += String.fromCharCode.apply(null, Array.from(b.subarray(i, i + 0x8000))); return btoa(t); };

  /** the same session in the app: every call is the native route `feat/table` (the table the last step of the Pipeline holds in the app, named by its SHA-256), so the methods answer with a Promise */
  async function openNative(/** @type {any} */ a) {
    const bytes = /** @type {Uint8Array} */ (a.bytes), size = bytes.length, sha0 = await G.UNT.sha256Hex(bytes);
    let sha = sha0, gate = Promise.resolve();
    const url = new URL("mzfinder/feat-desktop-pool.js", window.QTOOLS.ctx.base).href;
    const mod = await import(url), pool = mod.createDesktopPool();
    /** @type {(kind: string, p: Record<string, any>) => Promise<string>} */ const T = (kind, p) => pool.table(kind, p);       // its errors carry `key` and `params`
    // a table the app did not build (a Flow result, a file from disk) is handed to it once, by its SHA-256; the table of the last Pipeline step is already there
    if (!JSON.parse(await T("hold", { sha256: sha0 })).held) await T("hold", { sha256: sha0, base64: base64Of(bytes) });
    const proposed = await T("samples", { files: JSON.stringify({ files: a.names.map((/** @type {string} */ n, /** @type {number} */ i) => ({ name: n + ".mzML", sha256: (a.inputs[i] || {}).sha256 || "" })) }) });
    const samples = a.samples ? withRoles(proposed, a.samples) : proposed;
    // the app holds the table with the interpretation block once it is built: later requests name that one, and the provenance still names the file (sha0), as on the site
    /** @type {(kind: string, spec: string, more?: Record<string, any>) => Promise<string>} */ const V = async (kind, spec, more) => { await gate; return T(kind, { samples, spec, sha256: sha, table_sha256: sha0, polarity: a.pol, ...more }); };
    /** a table file: the app writes it to disk in pieces and the page reads it back in pieces (never one string) @type {(spec: string, kind: string) => Promise<AsyncGenerator<Uint8Array>>} */
    const F = async (spec, kind) => { await gate; return mod.tableFile({ samples, spec, sha256: sha, table_sha256: sha0, polarity: a.pol, export_kind: kind }); };
    const s = {
      samples, sha: sha0, size, bytes,
      qc: async (/** @type {string} */ spec) => JSON.parse(await V("qc", spec)),
      view: async (/** @type {string} */ spec) => JSON.parse(await V("view", spec)),
      rows: async (/** @type {string} */ spec) => JSON.parse(await (await G.PIPEX.blobOf(await F(spec, "xlsx_rows_qc"))).text()).hojas[0].filas,
      report: async (/** @type {string} */ spec) => JSON.parse(await V("report", spec)),
      row: async (/** @type {number} */ id) => JSON.parse(await V("row", "", { id, links: a.links || "" })),
      slots: async (/** @type {number} */ id) => JSON.parse(await V("slots", "", { id, output: a.output || "", links: a.links || "", pillars: a.pillars || "", semi: a.semi || "" })),
      kinetics: async (/** @type {number} */ id) => JSON.parse(await V("kinetics", "", { id, output: a.output || "" })),
      tags: async (/** @type {string} */ request) => V("tags", "", { request }),
      mobility: async (/** @type {string} */ request) => V("mobility", "", { request }),
      diff: async (/** @type {Uint8Array} */ other, /** @type {string} */ params, current = () => true) => {
        await gate; const o = await G.UNT.sha256Hex(other);
        // A closed view must not evict the replacement table from the desktop cache.
        if (!current()) return;
        const held = JSON.parse(await T("hold", { sha256: o })).held;
        if (!current()) return;
        if (!held) await T("hold", { sha256: o, keep_sha256: sha0, base64: base64Of(other) });
        if (!current()) return;
        return V("diff", "", { other_sha256: o, params, csv: false });
      },
      uvQuery: async (/** @type {number} */ id) => V("uv_query", "", { id }),
      card: async (/** @type {number} */ id, uv = "", dec = "") => V("card", "", { id, output: a.output || "", links: a.links || "", traces: await cardTraces(a, bytes, samples, id), uv, decisions: dec, table_sha256: sha0 }),
      cardDocs: async (/** @type {number} */ id) => V("card_docs", "", { id, output: a.output || "", links: a.links || "" }),
      structure: (/** @type {string} */ kind, /** @type {string} */ request) => grafo(kind, request),
      tpTable: async () => JSON.parse(await V("tp_table", "")),
      plausible: async () => JSON.parse(await V("plausible", "", { options: plausibleOptions(a) })),
      check: async (/** @type {string} */ spec) => JSON.parse(await V("check", spec, { options: "" })),
      seriesQc: async (/** @type {any} */ asked) => JSON.parse(await V("series_qc", "", { options: JSON.stringify(asked || {}) })),
      evidence: async (/** @type {any} */ asked) => JSON.parse(await V("row_evidence", "", { options: JSON.stringify(asked) })),
      traces: async (/** @type {number} */ id, /** @type {number} */ ppm) => JSON.parse(await tracesVia(a, bytes, samples, id, ppm)),
      composition: (/** @type {number[]} */ mz, /** @type {number[]} */ y, /** @type {number} */ featureMz, /** @type {string} */ params) => compositionVia(a, mz, y, featureMz, params),
      file: F,
      ...interpFeed(a, bytes, built => { gate = built.then(async t => { sha = await G.UNT.sha256Hex(t); }, () => undefined); }),
    };
    return Object.assign(s, { useLinks: linksSetter(a, s.row), usePillars: pillarsSetter(a, s), useSemi: semiSetter(a, s) });
  }

  // ------------------------------------------------------------ step 5: quality control
  const KINDS = [["detected", "D", "detected"], ["targeted", "T", "targeted"], ["filled", "F", "filled"], ["absent", "A", "absent"]];
  const fmt = (/** @type {any} */ v) => (v == null ? "" : Math.abs(v) >= 1e4 || (v !== 0 && Math.abs(v) < 0.01) ? Number(v).toExponential(2) : String(+Number(v).toPrecision(4)));
  /** the reason of each rule of the filters, in words (the number of rows is the engine's) */
  const WHY = /** @type {Record<string, string>} */ ({ min_detected: "detected in too few files", min_area: "area below the minimum", min_height: "height below the minimum", blank: "not above the blank", mz: "m/z out of range", rt: "RT out of range", ms2: "no MS2", qc_cv_max: "QC CV above the maximum" });
  /** the options text of the plausibility check: empty keeps the limits of the engine, which reads the resolution from the recipe stored in the table (unit resolution: no ppm error); `a.plausibleLimits` and `a.mzTolDa` (0.1 Da or more is unit resolution) override it */
  const plausibleOptions = (/** @type {any} */ a) => JSON.stringify({ ...(a.plausibleLimits || {}), ...(a.mzTolDa > 0 ? { mz_tol_da: a.mzTolDa } : {}) });
  /** the sentence of each check of `plausible/1` for the rows it flags (the count and the rows are the engine's; `lim` = its limits) */
  const PLAUSIBLE = /** @type {Record<string, (lim: number[]) => string>} */ ({
    non_finite: () => "a value that is not a number (NaN or infinite) in m/z, RT, area or height",
    mz_range: l => `m/z outside ${l[0]}–${l[1]}, where no LC-MS run reads`,
    rt_range: l => `RT outside ${l[0]}–${l[1]} min: check the unit of the times`,
    negative: () => "a negative area or height",
    peak_shape: l => `a detected peak with a width of 0 or above ${l[1]} min, or without an apex`,
    empty_rows: () => "no peak in any file",
    ppm_error: l => `m/z more than ${l[0]} ppm away from its neutral mass plus adduct`,
  });
  /** the box of the plausibility of the values: one status line (what the page announces) and, only for the checks that flag rows, a list with the rows to look at */
  function plausibleHtml(/** @type {any} */ p) {
    const bad = p.checks.filter((/** @type {any} */ c) => c.count > 0), skipped = p.checks.filter((/** @type {any} */ c) => c.missing);
    const head = bad.length ? `${bad.length} of ${p.checks.length - skipped.length} checks of the values flag rows.` : `The values look plausible: ${p.checks.length - skipped.length} checks, no row flagged.`;
    const items = bad.map((/** @type {any} */ c) => `<li><strong>${c.flag === "warn" ? "Warning" : "Note"}:</strong> ${c.count.toLocaleString("en")} row${c.count > 1 ? "s" : ""} with ${esc(PLAUSIBLE[c.id](c.limit))}. First row ids: ${c.rows.join(", ")}${c.count > c.rows.length ? ", …" : ""}.</li>`).join("");
    const na = skipped.length ? `<p class="mut">Not checked: ${skipped.map((/** @type {any} */ c) => c.id === "ppm_error" ? "ppm error (needs the identity columns and accurate mass)" : c.id).join(", ")}.</p>` : "";
    return `<section class="qc-pl" aria-labelledby="qc-pl-h"><h4 id="qc-pl-h">Plausibility of the values</h4><p role="status" class="${bad.length ? "qc-pl-bad" : "mut"}">${head}</p>${items ? `<ul>${items}</ul>` : ""}${na}</section>`;
  }
  const W = 360, ROW = 22, M = { l: 120, r: 8, t: 6, b: 6 };

  /** stacked bars of the cells of each file (D, T, F, A) */
  function matrixSvg(/** @type {any[]} */ files) {
    const top = Math.max(1, ...files.map(f => KINDS.reduce((s, k) => s + f[k[0]], 0))), H = M.t + M.b + files.length * ROW;
    let s = `<svg viewBox="0 0 ${W} ${H}" role="img">`;
    files.forEach((f, i) => {
      let x = M.l;
      s += `<text x="${M.l - 4}" y="${M.t + i * ROW + 14}" text-anchor="end">${esc(String(f.file).slice(0, 18))}</text>`;
      KINDS.forEach((k, j) => { const w = (W - M.l - M.r) * f[k[0]] / top; s += `<rect class="qcb qcb${j}" x="${x.toFixed(1)}" y="${M.t + i * ROW + 3}" width="${w.toFixed(1)}" height="${ROW - 6}"/>`; x += w; });
    });
    return s + "</svg>";
  }
  const qcCss = `#pipe svg.qcl{display:inline;width:12px;vertical-align:-1px}#pipe .qcb{stroke:var(--panel)}#pipe .qcb0{fill:var(--pv-d)}#pipe .qcb1{fill:var(--pv-t)}#pipe .qcb2{fill:var(--pv-f)}#pipe .qcb3{fill:var(--pv-a)}#pipe .qc table{border-collapse:collapse;font-size:12px;margin:6px 0}#pipe .qc td,#pipe .qc th{padding:2px 8px;text-align:left}#pipe .qc .n{text-align:right}#pipe .qc-pl h4{margin:10px 0 4px;font-size:13px}#pipe .qc-pl ul{margin:4px 0;padding-left:18px}#pipe .qc-pl-bad{border-left:4px solid var(--warn);padding-left:8px;color:var(--ink)}`;

  /** renders the step into `box`; `o` = { session, chart (PIPE.chart: box, svg, title, desc, table), open (id): shows a feature in the table } */
  async function render(/** @type {HTMLElement} */ box, /** @type {any} */ o) {
    const q = await o.session.qc(""), files = q.file;
    box.innerHTML = `<details open class="qc"><summary>Quality control</summary><p class="mut">Numbers of the engine for the whole table; no threshold is applied. D detected, T targeted, F filled, A absent.</p>
      <div class="charts"><div class="ch" id="qc-m"></div></div>
      <p class="mut" aria-hidden="true">${KINDS.map((k, j) => `<svg class="qcl" width="12" height="12"><rect class="qcb qcb${j}" width="12" height="12"/></svg> ${k[1]} ${k[2]}`).join(" &nbsp; ")}</p>
      <table><caption class="mut">Cells and area per file</caption><tr><th>File</th>${KINDS.map(k => `<th class="n" title="${k[2]}">${k[1]}</th>`).join("")}<th class="n">Total area</th></tr>
      ${files.map((/** @type {any} */ f) => `<tr><td>${esc(f.file)}</td>${KINDS.map(k => `<td class="n">${f[k[0]]}</td>`).join("")}<td class="n">${fmt(f.total_area)}</td></tr>`).join("")}</table>
      ${q.groups.length ? `<table><caption class="mut">Agreement of the replicates: median CV (fraction) of the rows with a peak in every replicate</caption><tr><th>Type</th><th>Group</th><th class="n">Time (min)</th><th class="n">Files</th><th class="n">Rows</th><th class="n">CV</th></tr>
      ${q.groups.map((/** @type {any} */ g) => `<tr><td>${esc(g.kind)}</td><td>${esc(g.group)}</td><td class="n">${fmt(g.time_min)}</td><td class="n">${g.file}</td><td class="n">${g.rows}</td><td class="n">${fmt(g.median_cv)}</td></tr>`).join("")}</table>` : `<p class="mut">No condition has two or more replicates: no agreement to report.</p>`}
      ${q.blanks.file ? `<p class="mut">Rows with a peak in a blank: ${q.blanks.rows_with_peak.toLocaleString("en")} of ${q.blanks.rows.toLocaleString("en")} (${q.blanks.file} blank file${q.blanks.file > 1 ? "s" : ""}).</p>` : `<p class="mut">No blank file in the series.</p>`}<div id="qc-carry"></div>
      ${q.m1_over_m ? `<p class="mut">M+1/M of ${q.m1_over_m.rows.toLocaleString("en")} rows: median ${fmt(q.m1_over_m.median)} (from ${fmt(q.m1_over_m.min)} to ${fmt(q.m1_over_m.max)}).</p>` : ""}
      <p class="mut">Stability of the internal standard (CV of its area): ${q.standard_cv == null ? "no standard chosen" : fmt(q.standard_cv)}</p>
      <div id="qc-plausible"></div></details>`;
    G.PIPEQCL.mount(box.querySelector("#qc-carry"), G.PIPEQCL.carryover(q), { key: "carryover", num: 3, open: o.open });
    try { box.querySelector("#qc-plausible").innerHTML = plausibleHtml(await o.session.plausible()); } catch (_) { /* the other numbers stay */ }
    o.chart(box.querySelector("#qc-m"), matrixSvg(files), "Cells per file", `Stacked bars of the cells of each of the ${files.length} files: detected, targeted, filled and absent.`,
      { head: ["File", ...KINDS.map(k => k[2])], rows: files.map((/** @type {any} */ f) => [f.file, ...KINDS.map(k => String(f[k[0]]))]) });
    return q;
  }

  /** the M+1 peak of the MS1 spectrum (the peak nearest to m/z + 1.00336 within 0.02) next to the peak of the row: what was observed, nothing expected */
  function isoOf(/** @type {{ mz: number[], y: number[] }} */ s, /** @type {number} */ mz) {
    const near = (/** @type {number} */ v) => s.mz.reduce((b, x, i) => (Math.abs(x - v) < Math.abs(s.mz[b] - v) ? i : b), 0);
    const a = near(mz), b = near(mz + 1.00336);
    return Math.abs(s.mz[a] - mz) < 0.02 && Math.abs(s.mz[b] - (mz + 1.00336)) < 0.02 && a !== b ? { obs: { mz: [s.mz[a], s.mz[b]], y: [s.y[a], s.y[b]] } } : undefined;
  }

  /** the title of an MS2 whose scan isolated a neighbour of the row, not the row: it is shown, and never searched in a library @param {number} prec */
  const coIsolated = prec => ({ other: true, label: `MS2 of a co-isolated ion, m/z ${prec.toFixed(4)}`, tip: "No scan isolated the ion of this row. These fragments belong to the ion named in the title." });

  /** the charts of a row from its `row_traces/2` (read from the .mzidx, or from the `.mztraces` file a phone holds): the XIC of each file with its group and time from `samples`, the MS1 at the apex with the observed M+1 peak, the MS2; the drawing is TPRIGA's */
  function traceModel(/** @type {any} */ t, /** @type {{ type?: string, time?: number | null }[]} */ samples, /** @type {number} */ mz) {
    return {
      xic: t.xic.map((/** @type {any} */ x, /** @type {number} */ j) => ({ file: x.file, group: samples[j].type, time: samples[j].time, rt: x.rt, y: x.y })),
      spectrum: t.ms1 && t.ms1.mz.length ? { kind: "ms1", mz: t.ms1.mz, y: t.ms1.y, iso: isoOf(t.ms1, mz) } : null,
      spectrum2: t.ms2 && t.ms2.mz.length ? { kind: "ms2", mz: t.ms2.mz, y: t.ms2.y, ...(t.ms2.own === false ? coIsolated(t.ms2.prec) : {}) } : null,
    };
  }

  /** the line and the band of the XIC chart from a `row/2`: the traces keep the times of their files and the row is in the common time of the series, so both move to the file with
   * the largest peak, the one of the MS1 spectrum @param {any} row @returns {{ apexRt: number | null, lo: number | null, hi: number | null }} */
  function peakOf(row) {
    const top = row.cells.reduce((/** @type {any} */ b, /** @type {any} */ c) => (c.apex_rt != null && (c.area || 0) >= (b ? b.area || 0 : 0) ? c : b), null);
    const d = top && row.rt != null ? top.apex_rt - row.rt : 0, at = (/** @type {number | null} */ v) => (v == null ? null : v + d);
    return { apexRt: at(row.rt), lo: at(row.rt_lo), hi: at(row.rt_hi) };
  }

  G.PIPEQC = { open, render, peakOf, withRoles, engine, CONTRACT, fmt, WHY, css: qcCss, plausibleHtml, traceModel, base64Of };
})();
