// @ts-strict
// «Assign» of the Libraries tab (LIB-ASSIGN, part 2: the record stays in the session): the chosen candidate becomes the analyst's decision, distinct from
// «I am looking at it». The level is the one the rules propose for the best candidate (livelli.js, high resolution only: low resolution stays without level,
// Principle 1) and the user can change it; the program never assigns by itself. A card under the mirror shows the 2D structure, the InChIKey and the SMILES with a copy
// button. The decision is logged (WORKFLOW.logOp). Opened from a feature of a campaign (ident-campagna.js) «Assign» also saves the decision into `feature_decisions.csv`.
import { sessionLedger } from "./libreria-registro.js";
import { smilesSvg, hasStereo } from "./mol-svg.js";
import { wireAtoms } from "./ident-atoms.js";
import { CAMPAIGN_LEVELS, saveAssignment, reviewer, rememberReviewer } from "./ident-campagna.js";

/** @typedef {{ key: string, name: string, ik: string, formula: string, smiles: string, adduct: string, lib: string, accession: string, ent: number, cos: number, shared: number, level: string, proposed: string, on: string }} Assignment */
/** One assignment per spectrum (the key of the search), kept for the session. */
const DONE = /** @type {Map<string, Assignment>} */ (new Map());
const LV = () => /** @type {any} */ (window).LIVELLI;
const idOf = (/** @type {any} */ r) => `${r.lib}\u0001${r.accession}`;
/** Whether the candidate `r` is the assigned one of the search `key`; the name counts too, a user library has no accessions. */
export const isAssigned = (/** @type {string} */ key, /** @type {any} */ r) => { const a = DONE.get(key); return !!(a && r && a.lib === r.lib && a.accession === String(r.accession || "") && a.name === String(r.name || "")); };

/** The level the rules propose for this search and whether it belongs to the chosen candidate (it belongs to the best one). `null` without a high-resolution spectrum. */
function proposal(/** @type {any} */ res, /** @type {any} */ r) {
  if (!res.hr || res.whole || !LV()) return null;      // a whole DIA window gives a similarity, no level
  const rows = res.results.filter((/** @type {any} */ x) => !x.zoff);      // a spectrum of another charge stays in the list and cannot win, as in «What is it?»
  const cands = rows.map((/** @type {any} */ x) => ({ name: x.name, ik: x.ik, smiles: x.smiles, ent: x.ent, entDn: x.entDn, cos: x.cos, shared: x.shared, dprec: x.dprec, nlib: x.nlib, explained: x.explained, lib: x.lib }));
  // the analogue mode compares a shifted precursor: the best one proposes a class (L3b), never its own identity
  const an = res.mode === "analog" ? cands.map((/** @type {any} */ x, /** @type {number} */ i) => ({ ...x, mcos: x.cos, matched: x.shared, delta: rows[i].dm })).sort((/** @type {any} */ x, /** @type {any} */ y) => y.mcos - x.mcos) : null;
  const a = LV().assess({ cands: an ? [] : cands, analogs: an || [], nScans: 1, std: null, formulaUnique: false }), best = an ? an[0] : a.best;
  const mine = !!(best && LV().same(best, { name: r.name, ik: r.ik }));
  return { proposed: mine ? String(a.proposed) : "", mine, res: { ...a, best } };
}
/** The levels the user may choose: those the rules accept for this proposal (the chemist's 2b only from 2a, 3a, 3b or 4; 1 only with a standard, which the tab does not mark). */
const choices = (/** @type {string} */ proposed, /** @type {boolean} */ camp = false) => (LV().ORDER || []).filter((/** @type {string} */ l) => LV().decide({ proposed, decided: null, std: null }, l).ok && (!camp || CAMPAIGN_LEVELS.includes(l)));

/** The block under the mirror: level, «Assign» and the card of the chosen candidate. */
export function assignHtml(/** @type {any} */ res, /** @type {number} */ pick, /** @type {any} */ camp = null) {
  const r = res.results[pick]; if (!r) return "";
  const p = proposal(res, r), a = DONE.get(res.key), mine = isAssigned(res.key, r), tag = (/** @type {string} */ l) => (l ? `${LV().tag(l)} ${LV().name(l)}` : I18N.t("bn.idn.asg.none"));
  const opts = p ? ["", ...choices(p.proposed, !!camp)].map(l => h`<option value="${l}" ${raw(l === (mine && a ? a.level : p.proposed) ? "selected" : "")}>${tag(l)}</option>`).join("") : "";
  const sel = p ? h`<label class="sm">${I18N.t("bn.idn.asg.level")} <select id="idn-lvl" title="${I18N.t("bn.idn.asg.levelTip")}">${raw(opts)}</select></label>` : "";
  const state = mine && a ? h`<span class="chip" id="idn-asg-ok" role="status">✓ ${a.level ? I18N.t("bn.idn.asg.done", { name: a.name, lvl: LV().tag(a.level) }) : I18N.t("bn.idn.asg.doneNo", { name: a.name })}</span>${raw(camp ? "" : h`<button type="button" id="idn-asg-clear" title="${I18N.t("bn.idn.asg.clearTip")}">${I18N.t("bn.idn.asg.clear")}</button>`)}` : "";
  const by = camp ? h`<label class="sm">${I18N.t("bn.idn.asg.by")} <input type="text" id="idn-by" maxlength="80" value="${reviewer()}" title="${I18N.t("bn.idn.asg.byTip")}"></label><span class="sm muted" id="idn-asg-msg" role="status"></span>` : "";
  const note = p && !p.mine ? h`<div class="sm muted">${I18N.t("bn.idn.asg.notBest")}</div>` : "";
  const id = (/** @type {string} */ k, /** @type {string} */ lab, /** @type {string} */ v) => v ? h`<div class="sm"><span class="muted">${lab}</span> <span class="sel-text" data-copy="${k}">${v}</span> <button type="button" data-asg-cp="${k}" title="${I18N.t("bn.idn.asg.copyTip", { what: lab })}">${I18N.t("bn.idn.asg.copy")}</button></div>` : "";
  return h`<div id="idn-asg" class="idn-asg"><div class="idn-row"><button type="button" id="idn-assign" title="${I18N.t(camp ? "bn.idn.asg.goCampTip" : "bn.idn.asg.goTip")}">${I18N.t("bn.idn.asg.go")}</button>${raw(sel)}${raw(by)}${raw(state)}</div>${raw(note)}
    <div class="idn-card"><div id="idn-mol" class="idn-mol" role="img" aria-label="${I18N.t("bn.idn.asg.mol")}"></div><div><div class="sm">${r.ik || r.smiles ? I18N.t("lw.view.reference") : ""}${hasStereo(r.smiles || "") ? " · " + I18N.t("lw.view.stereo") : ""}</div>${raw(id("ik", I18N.t("bn.idn.asg.ik"), String(r.ik || "")))}${raw(id("smiles", I18N.t("bn.idn.asg.smiles"), String(r.smiles || "")))}</div></div></div>`;
}

// Clear must refer to the committed candidate, even after the analyst browses another row.
/** @type {WeakMap<Assignment, () => void>} */
const clearRecord = new WeakMap();

/** @param {Assignment} a @param {any} r @param {any} res @param {any} q
 * @param {any} p @param {number[]} excluded @param {string|null} reviewerName */
function recordAssignment(a, r, res, q, p, excluded, reviewerName) {
  const scope = { file: q?.f || res, query: q?.sid == null ? res.key : String(q.sid),
    library: r.libId || r.lib || r, reference: r.accession || r };
  const row = structuredClone({ mode: res.mode === "analog" ? "analog" : "identity", name:a.name,
    file: q?.f?.file?.name ?? q?.f?.file ?? null, scan:q?.sid, rtMin:q?.rt,
    precursorMz:q?.prec, polarity:q?.pol, referenceMz:r.prec, library:r.lib, accession:r.accession,
    version:r.version, license:r.license, authors:r.authors, formula:a.formula, smiles:a.smiles,
    inchiKey:a.ik, adduct:a.adduct, entropy:a.ent, cosine:res.mode === "analog" ? null : a.cos, modifiedCosine:res.mode === "analog" ? a.cos : null, shared:a.shared,
    rank:res.results.indexOf(r)+1, candidates:res.results.length, proposedLevel:a.proposed || null,
    decidedLevel:a.level || null, reviewer:reviewerName, checks:p?.res?.gates, warnings:res.flags,
    proposalSubject:p?.res?.best?.name,
    massError:r.dprec, massErrorUnit:res.unit, tolerancePpm:res.unit === "ppm" && !res.whole ? res.tolv : null,
    thresholds:LV()?.thresholds?.(), excludedPeaks:excluded, evidenceScope:r.scope });
  sessionLedger.append(scope, { ...row, updated:a.on, status:row.mode === "analog" ? "analog" : "assigned" });
  clearRecord.set(a, () => sessionLedger.append(scope, { ...row, status:"cleared", decidedLevel:null }));
}

/** Draws the structure and wires «Assign», «Clear» and the copy buttons. `redraw` draws the tab again; `res`/`pick` are the table shown. */
export function wireAssign(/** @type {HTMLElement} */ b, /** @type {any} */ res, /** @type {number} */ pick, /** @type {() => void} */ redraw, /** @type {any} */ camp = null, /** @type {any} */ q = null, /** @type {number[]} */ excluded = []) {
  const r = res && res.results[pick], root = b.querySelector("#idn-asg"); if (!r || !root) return;
  const mol = /** @type {HTMLElement | null} */ (root.querySelector("#idn-mol")), smi = String(r.smiles || "");
  if (mol) { if (!smi) mol.textContent = I18N.t("bn.idn.asg.noStruct"); else smilesSvg(smi, 220, 150, "idn").then((/** @type {string | null} */ svg) => { if (mol.isConnected) { if (svg) { mol.innerHTML = svg; wireAtoms(/** @type {HTMLElement} */ (root), mol, res, r); } else mol.textContent = I18N.t("bn.idn.asg.noStruct"); } }); }
  const log = (/** @type {string} */ op, /** @type {any} */ d) => { const w = /** @type {any} */ (window); if (w.WORKFLOW && w.WORKFLOW.logOp) w.WORKFLOW.logOp(op, d); };
  const go = /** @type {HTMLButtonElement | null} */ (root.querySelector("#idn-assign"));
  if (go) go.onclick = () => {
    const sel = /** @type {HTMLSelectElement | null} */ (root.querySelector("#idn-lvl")), p = proposal(res, r);
    /** @type {Assignment} */ const a = { key: res.key, name: String(r.name || ""), ik: String(r.ik || ""), formula: String(r.formula || ""), smiles: smi, adduct: String(r.type || ""), lib: String(r.lib || ""), accession: String(r.accession || ""),
      ent: r.ent, cos: r.cos, shared: r.shared, level: sel ? sel.value : "", proposed: p ? p.proposed : "", on: new Date().toISOString() };
    if (!camp) { DONE.set(res.key, a); recordAssignment(a, r, res, q, p, excluded, null); log("library_assign", { ...a, key: undefined, evidenceScope: r.scope }); redraw(); return; }
    // in a campaign the engine decides whether the decision is valid: nothing is marked until it has been saved
    const by = /** @type {HTMLInputElement | null} */ (root.querySelector("#idn-by")), msg = root.querySelector("#idn-asg-msg"), say = (/** @type {string} */ t) => { if (msg) msg.textContent = t; };
    const who = by ? by.value.trim() : ""; if (!who) { say(I18N.t("bn.idn.asg.needBy")); if (by) by.focus(); return; }
    rememberReviewer(who); go.disabled = true; say(I18N.t("bn.idn.asg.saving"));
    saveAssignment(camp, r, a.level, res.mode === "analog", who).then(x => { DONE.set(res.key, a); recordAssignment(a, r, res, q, p, excluded, who); log("library_assign", { ...a, key: undefined, evidenceScope: r.scope, campaign: camp.root }); redraw(); const m = b.querySelector("#idn-asg-msg"); if (m) m.textContent = I18N.t(x.wrote ? "bn.idn.asg.saved" : "bn.idn.asg.downloaded", { path: x.path }); },
      (/** @type {any} */ e) => { go.disabled = false; say(I18N.t("bn.idn.asg.notSaved", { why: String((e && e.params && e.params.detail) || (e && e.message) || e) })); });
  };
  const clr = /** @type {HTMLElement | null} */ (root.querySelector("#idn-asg-clear"));
  if (clr) clr.onclick = () => { const a = DONE.get(res.key); DONE.delete(res.key); if (a) clearRecord.get(a)?.(); if (a) log("library_assign_clear", { name: a.name, ik: a.ik, lib: a.lib, accession: a.accession }); redraw(); };
  root.querySelectorAll("button[data-asg-cp]").forEach(c => {
    const e = /** @type {HTMLElement} */ (c);
    let attempt = 0;
    e.onclick = async () => {
      const current = ++attempt;
      const value = root.querySelector(`[data-copy="${e.dataset.asgCp}"]`)?.textContent || "";
      e.textContent = I18N.t("bn.idn.asg.copy");
      let message = "bn.idn.asg.copied";
      try { await navigator.clipboard.writeText(value); }
      catch { message = "pal.copyfail"; }
      if (current === attempt) e.textContent = I18N.t(message);
    };
  });
}
