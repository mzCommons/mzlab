// @ts-check
// The Flow row and the single-spectrum inspector share one library worker.
// Keep each spectrum tied to its source, including when names repeat.
import { showQuery } from "./libreria-finestra.js";
import { candidateFields } from "./libreria-copia.js";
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

/** The reference of the chosen library spectrum: each datum once, the numbers in two columns. @param {HTMLElement} box @param {any} doc @param {any} s @param {any} request @param {any} search @param {any} traces */
export function flowMatch(box, doc, s, request, search, traces) {
  const r = hit(doc, s.compound, s), t = I18N.t.bind(I18N), chem = /** @type {any} */ (window).QTOOLS.guided.chem;
  const el = (/** @type {string} */ tag, /** @type {string} */ cls = "", /** @type {string} */ text = "") => Object.assign(document.createElement(tag), { className: cls, textContent: text });
  const head = el("h3", "", t("flow.traces.structure")), mol = el("div"), meta = el("div", "lw-meta"), title = el("h4", "", r.name), numbers = el("dl", "flow-ref"), links = el("div", "flow-links");
  // the page is already called by this name
  title.hidden = box.closest(".flow-one")?.querySelector("h2")?.textContent === r.name;
  meta.append(title, el("div", "sm muted", [r.lib, r.accession].filter(Boolean).join(", ")));
  mol.setAttribute("role", "img");
  mol.setAttribute("aria-label", t("lw.mol.aria", { name: r.name }));
  const review = el("button", "", t("flow.traces.inspect"));
  /** @type {HTMLButtonElement} */ (review).type = "button";
  review.onclick = () => inspect(doc, request, search, r, traces);
  box.replaceChildren(head, mol, meta, numbers, links);
  candidateFields(meta, r, () => meta.isConnected);
  const fields = meta.querySelector(".lw-fields"), ion = [...fields?.childNodes || []].find(x => x.nodeType === 3);
  if (ion) { const written = el("span"); chem(written, r.type, { ions: [r.type] }); ion.replaceWith(written); }
  const ids = meta.querySelector('[data-lw-copy="smiles"]')?.parentElement;
  links.append(...ids?.querySelectorAll("button") || []);
  ids?.remove();
  links.append(review);
  let drawn = false;
  const panel = structureController((/** @type {any} */ p) => {
    if (!mol.isConnected) return;
    const a = p.calculated, e = p.estimates, two = (/** @type {number|null|undefined} */ v, /** @type {number} */ digits, unit = "") => v == null ? null : v.toFixed(digits) + unit;
    numbers.replaceChildren(...[[t("lw.view.intensity"), Number.isFinite(r.explained) ? two(100 * r.explained, 1, "%") : null], [t("flow.traces.mass"), two(a?.neutralExactMassDa, 5, " Da")],
      ["TPSA", two(a?.tpsaA2, 0, " \u00c5\u00b2")], ["logP", two(e?.logP, 2)], ["logS (mol/L)", e?.logSImpossible ? "\u2013" : two(e?.logSMolPerL, 2)]]
      .filter(x => x[1] != null).map(([name, value]) => { const row = el("div"); row.append(el("dt", "", String(name)), el("dd", "", String(value))); return row; }));
    if (!p.svg) { mol.hidden = true; return; }
    mol.hidden = false;
    mol.innerHTML = p.svg;
    if (drawn || typeof setView !== "function" || !(/** @type {any} */ (window).TPDraw?.load)) return;
    drawn = true;
    const open = /** @type {HTMLButtonElement} */ (el("button", "", t("flow.traces.draw")));
    open.type = "button";
    open.onclick = async () => { if (await panel.openDraw() && mol.isConnected) { box.closest("dialog")?.close(); setView("draw"); } };
    links.insertBefore(open, review);
  });
  panel.select(r, []);
}
