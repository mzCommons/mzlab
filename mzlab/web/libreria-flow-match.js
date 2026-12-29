// @ts-check
// The Flow row and the single-spectrum inspector share one library worker.
// Keep each spectrum tied to its source, including when names repeat.
import { showQuery } from "./libreria-finestra.js";
import { candidateFields } from "./libreria-copia.js";
import { molecule, intensity } from "./libreria-revisione.js";
import { structureController } from "./libreria-struttura.js";

/** @param {any} doc @param {any} c @param {any} s */
function hit(doc, c, s) {
  const lib = doc.libraries[s.library], mz = s.library_mz, it = s.library_it;
  const pairs = s.pairs.map((/** @type {any} */ p) => [doc.query.mz.indexOf(p.query_mz), mz.indexOf(p.library_mz), p.kind === "shifted" ? 1 : 0, p.frag_df]);
  // Older documents only have a group structure. Never borrow it from a sibling.
  const single = c.spectra.length === 1;
  return { name: s.name || c.name, ik: s.inchikey, smiles: s.smiles ?? (single ? c.smiles : ""), formula: s.formula ?? c.formula,
    lib: lib.name, version: lib.version, accession: s.accession, license: s.licence, inst: s.instrument, ce: s.ce,
    type: s.adduct, prec: s.library_prec, shared: s.matched, spec: s.specific, explained: s.explained, nlib: mz.length,
    measured: s.measured && { ent: s.measured.entropy, cos: s.measured.cosine }, ent: s.entropy, entDn: s.entropy_denoised, cos: s.cosine, dprec: s.delta_ppm, charge_check: s.charge_check,
    zq: s.query_charge, zl: s.library_charge, pairs, mz, it, source: s.library, index: s.index,
    matched: s.matched, shifted: s.shifted, delta: s.delta_mz, mcos: s.score, qa: doc.query, la: { mz, it } };
}

/** @param {any} doc @param {any} request @param {any} search @param {any} selected @param {any} traces */
function inspect(doc, request, search, selected, traces) {
  const ppm = request.tol_unit === "ppm" ? request.tol : request.tol * 1e6 / request.prec;
  const flow = {
    ppm, frag: request.frag_da, selected, analog: request.mode === "analog",
    async call(/** @type {string} */ op, /** @type {any} */ args) {
      const mode = op === "analogs" ? "analog" : "exact";
      const changed = args.tol && args.tol.v !== ppm;
      const next = { ...request, mode, prec: args.prec, frag_da: args.frag };
      if (changed) Object.assign(next, { tol: args.tol.v, tol_unit: "ppm" });
      const same = mode === request.mode && !changed && args.prec === request.prec && args.frag === request.frag_da;
      const data = same ? doc : await search(next);
      const results = data.compounds.flatMap((/** @type {any} */ c) => c.spectra.map((/** @type {any} */ s) => hit(data, c, s)));
      return { results, query: data.query, libs: data.libraries.length, libraries: data.libraries, flags: data.flags };
    },
  };
  const peaks = request.mz.map((/** @type {number} */ m, /** @type {number} */ i) => [m, request.it[i]]);
  const label = traces.ms2.file || traces.file || "Flow";
  showQuery({ peaks, title: "Flow · " + selected.name, prec: request.prec, pol: request.pol,
    f: { label }, rt: traces.ms2.rt ?? null }, { flow });
}

/** @param {HTMLElement} box @param {any} doc @param {any} s @param {any} request @param {any} search @param {any} traces */
export function flowMatch(box, doc, s, request, search, traces) {
  const r = hit(doc, s.compound, s);
  const title = document.createElement("h4"), source = document.createElement("div"), meta = document.createElement("div");
  const mol = document.createElement("div"), review = document.createElement("button");
  title.textContent = r.name;
  source.textContent = [r.lib, r.accession].filter(Boolean).join(" · ");
  source.className = "sm muted";
  meta.className = "lw-meta";
  meta.append(title, source);
  mol.setAttribute("role", "img");
  mol.setAttribute("aria-label", I18N.t("lw.mol.aria", { name: r.name }));
  review.type = "button";
  review.textContent = I18N.t("flow.traces.inspect");
  review.onclick = () => inspect(doc, request, search, r, traces);
  box.replaceChildren(mol, meta, review);
  const $ = (/** @type {string} */ key) => key === "#lw-mol" ? mol : box.querySelector(key);
  const d = { get open() { return box.isConnected; }, close() { box.closest("dialog")?.close(); } };
  candidateFields(meta, r, () => meta.isConnected);
  intensity({ $, st: { sel: { k: request.mode === "analog" ? "an" : "id" } } }, r);
  molecule({ $, d }, r, structureController, null);
}
