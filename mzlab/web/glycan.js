// @ts-strict
// «Glycan compositions…» of the spectrum menu: one dialog with the hypothesis (adducts, derivatization, reducing end, residues) and the answer of the engine
// (`glycan/1`, route api/glycan, docs/agenti/glycan.md). The page only words it: every number and verdict comes from the engine.
const T = (/** @type {string} */ k, /** @type {Bag} */ v = {}) => I18N.t(k, v);
const DERIVS = ["native", "permethylated", "peracetylated"];
const LABELS = ["2-AB", "2-AA", "PA", "procainamide", "RFMS"];
/** Fields side by side, each under its label. */
const GRID = "display:grid;grid-template-columns:repeat(auto-fit,minmax(150px,1fr));gap:0 12px;align-items:end";
const RESIDUES = "Hex:0-12, HexNAc:0-10, dHex:0-5, NeuAc:0-5, NeuGc:0-5";
/** The settings of the last search, kept while the page is open. @type {Bag} */
let last = { deriv: "native", end: "free", residues: RESIDUES, tol: 5, ms2_tol: 10 };
let serial = 0;

/** The precursor and the peaks the search starts from: the picked peak of an MS¹ spectrum, or the scan of an MS² panel.
 * @param {Bag} c the context of the menu */
function source(c) {
  const { d, prec } = c.a.data[0], ms2 = c.p.level === 2;
  const y = d.y0 || d.y, n = Math.min(d.mz.length, 5000);
  return { mz: ms2 ? d.scan?.prec ?? d.prec ?? prec : c.m, dec: c.a.dec ?? 4,
    peaks: ms2 && !d.diff ? Array.from({ length: n }, (_, i) => [d.mz[i], y[i]]) : [] };
}

/** @param {Bag} x a candidate @param {boolean} ms2 */
function evidence(x, ms2) {
  const c = x.composition;
  if (c.confidence === "contradicted") return T("gly.against", { residue: c.against[0].residue, mz: I18N.num(c.against[0].mz, 4) });
  if (!ms2 || c.confidence === "mass_only") return T("gly.mass");
  return c.confidence === "fragments" ? T("gly.supported") : T("gly.partial", { list: c.shown.join(", ") });
}

/** @param {Bag} r the answer */
function verdict(r) {
  const n = r.candidates[0]?.name, ms2 = r.ms2.used > 0;
  const text = [r.status === "single" ? T(ms2 ? "gly.single" : "gly.single.ms1", { name: n })
    : r.status === "ambiguous" ? T("gly.ambiguous", { n: r.n_leading }) : T(r.status === "none" ? "gly.none" : "gly.contradicted")];
  if (r.truncated) text.push(T("gly.cut"));
  if (r.status !== "none") text.push(T("gly.structure"));
  return text.join(" ");
}

/** The candidates as cells, for the dialog and for the table that can be copied. @param {Bag} r @returns {string[][]} */
function cells(r) {
  const ms2 = r.ms2.used > 0;
  return r.candidates.map((/** @type {Bag} */ x) => [x.name, x.adduct, I18N.num(x.err_ppm, 2), evidence(x, ms2),
    ms2 ? I18N.num(x.composition.explained_share * 100, 0) : "", x.composition.same_formula.join(", ")]);
}
const head = () => [T("gly.col.name"), T("lib.col.adduct"), T("ctx.ms2.error"), T("gly.col.evidence"), T("gly.col.share"), T("gly.col.same")];

/** @param {Bag} x a candidate @param {Bag} r */
function fragments(x, r) {
  const note = [T("gly.structure"), r.assumptions.includes("fragment_end_unknown") ? T("gly.end.unknown") : "", x.structure.wurcs || ""].filter(Boolean);
  TDATI.table({ title: T("gly.frag.title", { name: x.name }), note: note.join(" "),
    head: ["m/z", T("gly.frag.ion"), T("gly.frag.part"), T("gly.frag.calc"), T("ctx.ms2.error"), T("gly.frag.others")],
    rows: x.fragments.map((/** @type {Bag} */ f) => [String(f.mz), (f.ion === "marker" ? T("gly.frag.marker") : f.ion) + (Math.abs(f.charge) > 1 ? ` (${Math.abs(f.charge)}${f.charge > 0 ? "+" : "−"})` : ""),
      f.part + f.loss.replace("-", "−"), I18N.num(f.calc, 4), I18N.num(f.err_ppm, 1), String(f.others)]) });
}

/** @param {HTMLElement} host @param {Bag} r */
function show(host, r) {
  const rows = cells(r);
  host.innerHTML = rows.length ? h`<div style="overflow:auto;max-height:38vh" tabindex="0" role="region" aria-label="${T("gly.title")}"><table class="sm"><thead><tr>${raw(head().map(t => h`<th scope="col">${t}</th>`).join(""))}</tr></thead>
    <tbody>${raw(rows.map((v, i) => h`<tr>${raw(v.map((t, j) => j || !r.candidates[i].fragments.length ? h`<td>${t}</td>` : h`<td><button type="button" class="bt" style="min-height:32px" data-i="${i}" title="${T("gly.frag.tip", { name: t })}">${t}</button></td>`).join(""))}</tr>`).join(""))}</tbody></table></div>` : "";
  host.querySelectorAll("[data-i]").forEach(b => b.addEventListener("click", () => fragments(r.candidates[+(/** @type {HTMLElement} */ (b).dataset.i || 0)], r)));
  const all = /** @type {HTMLButtonElement} */ (host.closest("form")?.querySelector("[data-table]"));
  all.hidden = !rows.length; all.onclick = () => TDATI.table({ title: T("gly.title"), note: verdict(r), head: head(), rows });
}

/** Opens the dialog on the spectrum of a menu. @param {Bag} c */
export function open(c) {
  const s = source(c), file = c.a.data[0].f, dlg = document.createElement("dialog");
  dlg.id = "glycan"; dlg.setAttribute("aria-labelledby", "gly-title"); dlg.style.cssText = "width:100%;max-width:min(92vw,820px)";
  const opt = (/** @type {string} */ v, /** @type {string} */ t, /** @type {string} */ on) => h`<option value="${v}"${raw(v === on ? " selected" : "")}>${t}</option>`;
  dlg.innerHTML = h`<form style="display:grid;grid-template-columns:minmax(0,1fr);gap:8px">
    <strong id="gly-title">${T("gly.title")}</strong>
    <div style="${GRID}">
      <label>${T("gly.mz")} <input name="mz" type="number" step="any" min="50" max="20000" required value="${s.mz == null ? "" : (+s.mz).toFixed(s.dec)}"></label>
      <label title="${T("gly.adducts.tip")}">${T("gly.adducts")} <input name="adducts" maxlength="160" required autocomplete="off" spellcheck="false" value="${defAdduct([file])}"></label>
      <label>${T("gly.deriv")} <select style="width:100%;margin:6px 0 10px" name="deriv">${raw(DERIVS.map(d => opt(d, I18N.t(`gly.deriv.${d}`), last.deriv)).join(""))}</select></label>
      <label>${T("gly.end")} <select style="width:100%;margin:6px 0 10px" name="end">${raw(opt("free", T("gly.end.free"), last.end) + opt("reduced", T("gly.end.reduced"), last.end) + LABELS.map(l => opt(l, l, last.end)).join(""))}</select></label>
    </div>
    <label title="${T("gly.residues.tip")}">${T("gly.residues")} <input name="residues" maxlength="200" required autocomplete="off" spellcheck="false" value="${last.residues}"></label>
    <div style="${GRID}">
      <label>${T("gly.tol")} <input name="tol" type="number" step="any" min="0.01" max="1000" required value="${last.tol}"></label>
      <label${raw(s.peaks.length ? "" : " hidden")}>${T("gly.ms2tol")} <input name="ms2_tol" type="number" step="any" min="0.01" max="1000" required value="${last.ms2_tol}"></label>
    </div>
    <span role="status" class="sm"></span>
    <div data-out></div>
    <div class="row"><button type="button" data-table hidden>${T("gly.table")}</button><button type="button" data-close>${T("common.close")}</button><button type="submit" class="go">${T("gly.find")}</button></div>
  </form>`;
  const form = /** @type {HTMLFormElement} */ (dlg.querySelector("form")), out = /** @type {HTMLElement} */ (form.querySelector("[data-out]"));
  const status = /** @type {HTMLElement} */ (form.querySelector("[role=status]"));
  const field = (/** @type {string} */ n) => /** @type {HTMLInputElement} */ (form.elements.namedItem(n));
  form.querySelector("[data-close]")?.addEventListener("click", () => dlg.close());
  form.onsubmit = async e => {
    e.preventDefault();
    const tag = ++serial;
    last = { deriv: field("deriv").value, end: field("end").value, residues: field("residues").value.trim(), tol: field("tol").valueAsNumber, ms2_tol: field("ms2_tol").valueAsNumber };
    status.textContent = T("gly.wait"); out.textContent = ""; /** @type {HTMLElement} */ (form.querySelector("[data-table]")).hidden = true;
    /** @type {Bag} */ let r;
    try { r = await post("api/glycan", { ...last, mz: field("mz").valueAsNumber, adducts: field("adducts").value.split(",").map(a => a.trim()).filter(Boolean), peaks: s.peaks, tag }); }
    catch (x) { if (tag === serial) status.textContent = /** @type {Error} */ (x).message; return; }
    if (tag !== serial || !dlg.isConnected) return;
    status.textContent = verdict(r); show(out, r);
  };
  dlg.onclose = () => { serial++; dlg.remove(); if (c.p.el.isConnected) c.p.cv.focus({ preventScroll: true }); };
  document.body.append(dlg); dlg.showModal(); field("adducts").focus();
}
