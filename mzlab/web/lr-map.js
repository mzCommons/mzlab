// @ts-check
// @ts-strict
// The map routes (`api/map`, `api/mapsnap`, `api/mappunti`, `api/mappunti3d`) of the browser version: the Rust engine answers from the
// indexes of the files of the session (unit or high resolution, centroids or profile points). null = not served: a file without index,
// or a parameter the reference would reject.

/** @param {string} path  @param {URLSearchParams} q  @param {{rb: any, rpc: (m: any) => Promise<any>, items: any[] | null}} env */
async function mapRoute(path, q, { rb, rpc, items }) {
  if (!items || !(await rb.ready(items.map((_, k) => k)))) return null;
  const metas = items.map((it, k) => ({ slot: k, full: it.kind !== "mrm" && it.type !== "blank" }));
  const r = await rpc({ op: "map", path, items: JSON.stringify(metas), query: q.toString() });
  return r.info ? { status: 200, text: r.info } : null;
}

/** `api/subxic` (the combined XIC of the sub-formulas of an ion) of a high-resolution survey, from its index. null = not served. @param {URLSearchParams} q  @param {{rb: any, rpc: (m: any) => Promise<any>}} env */
async function subxicRoute(q, { rb, rpc }) {
  const k = Number(q.get("k"));
  if (!Number.isInteger(k) || !(await rb.ready([k]))) return null;
  const r = await rpc({ op: "subxic", slot: k, k, query: q.toString() });
  return r.info ? { status: 200, text: r.info } : null;
}

/** `api/tic_background` (TIC/BPC without the chemical background) from the index of file `k`; `blank=K` names the blank sample. null = not served.
 * @param {URLSearchParams} q  @param {{rb: any, rpc: (m: any) => Promise<any>}} env */
async function ticBackgroundRoute(q, { rb, rpc }) {
  const k = Number(q.get("k")), b = q.get("blank") ? Number(q.get("blank")) : -1;
  if (!Number.isInteger(k) || !Number.isInteger(b) || !(await rb.ready(b >= 0 ? [k, b] : [k]))) return null;
  const r = await rpc({ op: "ticbg", slot: k, blank: b, query: q.toString() });
  return r.info ? { status: 200, text: r.info } : null;
}

/** `api/qaqc` (QA/QC measures of one ion over the series) from the indexes of the files. null = not served. @param {URLSearchParams} q  @param {{rb: any, rpc: (m: any) => Promise<any>}} env */
async function qaqcRoute(q, { rb, rpc }) {
  const ks = (q.get("k") || "").split(",").filter(Boolean).map(Number);
  if (!ks.length || !ks.every(k => Number.isInteger(k) && k >= 0) || !(await rb.ready(ks))) return null;
  const r = (await rpc({ op: "qaqc", query: q.toString() })).info;
  if (!r) return null;
  return r[0] === "E" ? { status: 400, text: r.slice(1) } : { status: 200, text: r };
}

/** `api/flowpreview` (the Preview of Flow: signal, parent, changes, group) from the indexes of the files. null = not served. @param {URLSearchParams} q  @param {{rb: any, rpc: (m: any) => Promise<any>}} env */
async function flowPreviewRoute(q, { rb, rpc }) {
  const ks = (q.get("k") || "").split(",").filter(Boolean).map(Number);
  if (!ks.length || !ks.every(k => Number.isInteger(k) && k >= 0) || !(await rb.ready(ks))) return null;
  const r = (await rpc({ op: "flowpreview", query: q.toString() })).info;
  if (!r) return null;
  return r[0] === "E" ? { status: 400, text: r.slice(1) } : { status: 200, text: r };
}

/** The routes of the Rust engine that need an index or no file at all: undefined = not one of them, null = not served, else { status, text }.
 * @param {string} path  @param {URLSearchParams} q  @param {{rb: any, rpc: (m: any) => Promise<any>, items: any[] | null}} env */
export async function engineRoute(path, q, env) {
  if (path === "/api/composition") {                            // the formulas that fit an m/z: no file, any session
    const r = (await env.rpc({ op: "lr_composition", query: "?" + q.toString() })).info;
    return r ? { status: 200, text: r } : null;
  }
  if (path === "/api/elements") return { status: 200, text: (await env.rpc({ op: "lr_elements" })).info };          // the periodic table for MS (elements/1)
  // the ?perf meter lists how Python read each file: Python reads none here
  if (path === "/api/perf") return { status: 200, text: '{"files":[]}' };
  // a built-in list: data, not a calculation
  if (path === "/api/contaminants") return { status: 200, text: await (await fetch(new URL("contaminanti.json", import.meta.url))).text() };
  // schema provenance/1: the engine writes the line of an exported table
  if (path === "/api/provenance") return { status: 200, text: (await env.rpc({ op: "lr_provenance", ctx: [...q].map(([k, v]) => [k, String(v).replace(/[\u0000-\u001f\u007f]+/g, " ").replace(/·/g, "-").trim()]).filter(kv => kv[1]).map(kv => " · " + kv[0] + "=" + kv[1]).join("") })).info };
  if (path === "/api/subxic") return await subxicRoute(q, env);
  if (path === "/api/qaqc") return await qaqcRoute(q, env);
  if (path === "/api/flowpreview") return await flowPreviewRoute(q, env);
  if (path === "/api/tic_background") return await ticBackgroundRoute(q, env);
  if (/^\/api\/map(snap|punti|punti3d|tiles|cascade)?$/.test(path)) return await mapRoute(path, q, env);
  return undefined;
}

/** The POST routes of the statistics (`api/stat/profile|blank|reference|pca|injections`): the Rust engine from the table the page sends. null = not served.
 * @param {string} path  @param {string} body  @param {{rpc: (m: any) => Promise<any>}} env */
export async function statRoute(path, body, { rpc }) {
  // roles and times of the files (samples/1): propose, validate, ...
  // search box: what a typed number is compatible with (mz-match/1)
  // one line of the operation log with its actor (oplog/2, mzlab_core::actor)
  if (path === "/api/oplog") return { status: 200, text: (await rpc({ op: "lr_oplog", body })).info };
  if (path === "/api/ricerca") return { status: 200, text: (await rpc({ op: "lr_ricerca", body })).info };
  if (path === "/api/cmd_fuzzy") return { status: 200, text: (await rpc({ op: "lr_cmd_fuzzy", body })).info };
  // the SVG figure of a cascade answer the page holds (lazy module `cascadefig`; MAP-CASCADE-FIGURE-SITE)
  if (path === "/api/cascade_figure") return { status: 200, text: (await rpc({ op: "lr_cascade_figure", body })).info };
  // the whole answer of the search box (search/1): groups of rows with their action verbs
  if (path === "/api/search") return { status: 200, text: (await rpc({ op: "lr_search", body })).info };
  // the rows of a Thermo sequence file (sequence/1): the body is {name, data} with the bytes in base64 (lazy .wasm `sequence`, op `sequence` of the app; SLD-SURFACES)
  if (path === "/api/sequence") { const b = JSON.parse(body); return { status: 200, text: (await rpc({ op: "sequence", name: String(b.name || ""), data: String(b.data || ""), run: b.run || null })).info }; }
  // masses, isotopes and fragments of a peptide in ProForma (peptide/1)
  if (path === "/api/peptide") return { status: 200, text: (await rpc({ op: "lr_peptide", body })).info };
  // the peptides of a list measured in the SRM or PRM runs `files` of the session (peptide-panel/1)
  if (path === "/api/peptide_panel") return { status: 200, text: (await rpc({ op: "lr_peptide_panel", body })).info };
  if (path === "/api/read") return { status: 200, text: (await rpc({ op: "lr_read", body })).info };
  // the formulas of the peaks of an MS2 spectrum, losses against a reference (ms2-annot/1)
  if (path === "/api/ms2annot") return { status: 200, text: (await rpc({ op: "lr_ms2annot", body })).info };
  // the glycan compositions of an ion and what its MS2 says about each (glycan/1)
  if (path === "/api/glycan") return { status: 200, text: (await rpc({ op: "lr_glycan", body })).info };
  // precursor purity and isotope score of a library query (querychecks/1)
  if (path === "/api/querychk") return { status: 200, text: (await rpc({ op: "lr_querychk", body })).info };
  if (path === "/api/reflist") return { status: 200, text: (await rpc({ op: "lr_reflist", body })).info };
  if (path === "/api/reflist_match") return { status: 200, text: (await rpc({ op: "lr_reflist_match", body })).info };
  if (path === "/api/flow/command") {
    let r;
    try { r = (await rpc({ op: "lr_flow_command", body })).info; } catch (e_) { const e = /** @type {Lanciato} */ (e_); r = "E" + JSON.stringify({ error: String(e && e.message || e) }); }
    return r[0] === "E" ? { status: 400, text: r.slice(1) } : { status: 200, text: r };
  }
  if (path === "/api/flow/line") {
    const r = (await rpc({ op: "lr_flow_line", body })).info;
    return r[0] === "E" ? { status: 400, text: r.slice(1) } : { status: 200, text: r };
  }
  if (path.startsWith("/api/flow/sched/")) return { status: 200, text: (await rpc({ op: "lr_flow_sched", sop: path.slice(16), body })).info };
  if (path === "/api/curve") {   // the Calibration view: quant.curve on the peak table and the sample table (curve_route), "E" + JSON = an error
    const r = (await rpc({ op: "lr_curve", body })).info;
    return r[0] === "E" ? { status: 400, text: r.slice(1) } : { status: 200, text: r };
  }
  if (path.startsWith("/api/samples/")) return { status: 200, text: (await rpc({ op: "lr_samples", cop: path.slice(13), body })).info };
  // molecules database (molecules/1): load, search, get, list, from_csv, to_csv, to_json, validate, digest
  // the molecules of the user kept between sessions: archive/read gives a molecules/1 document, archive/write (the document as body) replaces them
  if (path === "/api/molecules/archive/read" || path === "/api/molecules/archive/write") return { status: 200, text: (await rpc({ op: "lr_molecules_archive", mop: path.slice(23), body })).info };
  if (path.startsWith("/api/molecules/")) return { status: 200, text: (await rpc({ op: "lr_molecules", mop: path.slice(15), body })).info };
  if (!/^\/api\/(stat\/(profile|blank|reference|pca|injections|kmd)|kmd)$/.test(path)) return undefined;
  const r = (await rpc({ op: "lr_stat", path: path.slice(1), body })).info;
  if (!r) return null;
  return r[0] === "E" ? { status: 400, text: r.slice(1) } : { status: 200, text: r };
}
