// @ts-strict
// «Libraries» tab of the information bar (banco.js, BODY.idn): the MS2 spectrum of the active cell, «Search» (only with a spectrum and at least one library on)
// and «Libraries ▾» (download from the catalog of ident-catalogo.js, open file, open folder), one switch per loaded library (the compatible ones are on by
// themselves), the candidates with entropy and cosine (sorted by entropy, Li 2021) and the mirror of the chosen one. After a search the list folds into one line.
// The search itself is the engine's (LIB.call("match", {ids}): one libmatch/1 document, compounds with their spectra); JS only chooses the libraries and draws. Loaded by banco.js on first use.
import { menu as catalogMenu } from "./ident-catalogo.js";
import { holdFocus } from "./ident-focus.js";
import { paintEnvelope, envelopeNote } from "./ident-envelope.js";
import { livePeaks, mutedList, clearMuted, wireMute } from "./ident-mute.js";
import { cmpKeys, clearCmp, cmpable, cmpChecked, cmpFull, wireCompare, paintCompare, compareTable } from "./ident-compare.js";
import { toolsHtml, paintLoss, wireTools, deltaText } from "./ident-specchio.js";
import { assignHtml, wireAssign, isAssigned } from "./ident-assign.js";
import { featureSpectrum } from "./ident-campagna.js";
import { flagsRequest, flagsHtml } from "./ident-flags.js";
import { mountTrend } from "./ident-trend.js";
import { measuredText } from "./libreria-misurato.js";
import { ask as askChecks, idOf, itemOf, purityHtml, isoHtml } from "./ident-controlli.js";
import { EI_FRAG, eiQuery, eiFields, eiHeads, eiHint, eiLine, hasEi, riFor, riOf, riRow, wireRi } from "./ident-ei.js";

/** What the tab remembers between two draws: the user's switches, the last table, the chosen candidate, whether the list is folded, whether a new spectrum must be searched by itself. */
const S = /** @type {{ ticks: Map<string, boolean>, res: any, pick: number, openG: Set<string>, fold: boolean, pop: boolean, cat?: boolean, key: string, auto: boolean, msg: string, busy: boolean, seq: number, wait: (() => void) | null, ign: Ign | null, open: boolean, chrom: string, loss: boolean, libs?: () => Promise<void> }} */ ({ ticks: new Map(), res: null, pick: 0, openG: new Set(), fold: false, pop: false, key: "", auto: false, msg: "", busy: false, seq: 0, wait: null, ign: null, open: false, chrom: "", loss: false });
// a library downloaded, opened or removed elsewhere (the window of the libraries): the open tab lists it at once
addEventListener("mzlab-libs", () => S.libs?.());
/** The search mode of the tab: `exact` (identity, ranked by entropy) or `analog` (shifted spectra, ranked by the modified cosine, the shift named). */
const MODE = { v: /** @type {"exact" | "analog"} */ ("exact") };
/** The engine's checks of the spectrum (purity chip, as HTML) and of the candidates' formulas (the row and the items asked), set after the answers arrive. */
const CHK = /** @type {{ pur: string, key: string, iso: any, items: string[], gen: number }} */ ({ pur: "", key: "", iso: null, items: [], gen: 0 });
/** What the last load left out: files not read (`miss`: [name, why]) and files read with spectra skipped (`part`: [name, why]); `n` = files loaded. */
/** @typedef {{ n: number, miss: [string, string][], part: [string, string][] }} Ign */
const READABLE = /\.(msp|mgf|msl|json|jsonl|ndjson|mzlib)$/i;
const css = `.idn{display:flex;flex-direction:column;gap:6px;font-size:calc(12px*var(--tz,1))}.idn-row{display:flex;gap:6px;align-items:center;flex-wrap:wrap;position:relative}.idn input[type=text].idn-ri{width:6ch;min-width:0}.idn #idn-alk{max-width:16em;min-width:0}.idn .idn-ri[aria-invalid=true]{outline:2px solid var(--bad)}.idn-sc{overflow-x:auto}.idn table{border-collapse:collapse;width:100%}
.idn th,.idn td{padding:3px 4px;text-align:left;border:0;vertical-align:top}.idn thead th{color:var(--muted);font-weight:600}.idn .sub{display:block;font-weight:400;color:var(--muted);white-space:normal;overflow-wrap:anywhere}.idn #idn-res th{white-space:normal}.idn #idn-res tbody th,.idn .idn-sc td:not(.num),.idn #idn-mirh{overflow-wrap:anywhere;white-space:normal}
.idn #idn-res .num{padding-inline:3px}.idn #idn-res td.num{white-space:nowrap}.idn #idn-res thead th.num{white-space:nowrap}
.idn #idn-res tbody th{width:100%}.idn tr.alt th{padding-left:18px}.idn .nsp{margin-left:6px;padding:0 6px;min-height:18px;border:0;border-radius:9px;background:var(--soft);color:var(--muted);font-weight:400}.idn .tol{color:var(--muted);white-space:nowrap}.idn .num{text-align:right;font-variant-numeric:tabular-nums}.idn tr.off{color:var(--muted)}.idn button{min-height:24px;min-width:24px;border-radius:6px}
.idn #idn-go{background:var(--accent);color:var(--panel);border-color:transparent;font-weight:600}.idn #idn-go[aria-disabled=true]{opacity:.45;cursor:not-allowed}
.idn input[role=switch]{appearance:none;-webkit-appearance:none;position:relative;width:28px;height:16px;margin:0;border:0;border-radius:8px;background:var(--line);cursor:pointer;vertical-align:middle}
.idn input[role=switch]::before{content:"";position:absolute;top:2px;left:2px;width:12px;height:12px;border-radius:50%;background:var(--panel);transition:left .15s}.idn input[role=switch]:checked{background:var(--accent)}.idn input[role=switch]:checked::before{left:14px}
.idn input[role=switch]:focus-visible{outline:2px solid var(--ink);outline-offset:2px}.idn .chip{display:inline-block;padding:0 6px;border-radius:9px;background:var(--soft);color:var(--muted);white-space:nowrap}
.idn .sec{color:var(--muted);font-weight:600}.idn .fold{display:flex;justify-content:space-between;gap:6px;width:100%;text-align:left;background:var(--soft);border:0;padding:4px 8px}.idn .fold span{overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
.idn .idn-mode{display:inline-flex;gap:0}.idn .idn-mode button[aria-pressed=true]{background:var(--soft);font-weight:600}.idn .idn-asg{display:flex;flex-direction:column;gap:4px;border-top:1px solid var(--line);padding-top:6px}.idn .idn-card{display:flex;gap:8px;align-items:flex-start}.idn .idn-mol{width:220px;max-width:50%;min-height:60px;color:var(--muted)}.idn .idn-mol svg{width:100%;height:auto}.idn .sel-text{overflow-wrap:anywhere}.idn-pop{position:absolute;top:100%;left:0;z-index:5;display:flex;flex-direction:column;min-width:160px;margin-top:2px;padding:4px;background:var(--panel);border-radius:6px;box-shadow:0 4px 14px rgba(20,30,50,.18)}#idn-menu{display:flex;flex-direction:column}.idn-pop>button,.idn-pop #cat-b{display:flex;gap:6px;align-items:center;border:0;background:none;text-align:left;padding:4px 8px}.idn-pop>button:hover,.idn-pop>button:focus-visible,.idn-pop #cat-b:hover,.idn-pop #cat-b:focus-visible{background:var(--sel)}
.idn #idn-res tbody tr{cursor:pointer}.idn #idn-res tbody tr.sel>*{background:var(--sel)}.idn thead th{white-space:nowrap}.idn #idn-res tbody tr:focus-visible{outline:2px solid var(--accent);outline-offset:-2px}.idn #idn-mir{width:100%;height:240px;display:block;cursor:crosshair}.idn .idn-mute{display:flex;flex-wrap:wrap;gap:6px;align-items:center}
.idn .ign{max-height:200px;overflow:auto;background:var(--soft);border-radius:6px;padding:2px 8px}.idn .ign ul{margin:2px 0;padding-left:18px}.idn .lnk{background:none;border:0;border-bottom:1px dotted currentColor;border-radius:0;padding:0;cursor:pointer}.idn [aria-busy=true]{opacity:.6}
.idn .cont{display:block;margin-top:3px;padding-left:6px;border-left:3px solid var(--accent);font-weight:400;white-space:normal}.idn .cont b{font-weight:600}.idn .cont .lv{display:block;color:var(--muted)}.idn .chip.warn{color:var(--warn);font-weight:600}.idn .chip.iso{margin-left:4px}@media (prefers-reduced-motion:reduce){.idn input[role=switch]::before{transition:none}}@media (pointer:coarse){.idn button,.idn select{min-height:40px;min-width:40px}.idn input[role=switch]{width:40px;height:24px}.idn input[role=switch]::before{width:20px;height:20px}.idn input[role=switch]:checked::before{left:18px}}`;

/** A DIA scan without a chosen MS1 peak: the whole isolation window is searched, there is no precursor, so no Δ and no level (as in «What is it?»). */
const whole = (/** @type {any} */ q) => q?.isolation?.source === "window_center";
const searched = (/** @type {any} */ q) => (whole(q) ? { ...q, prec: null } : q);
/** The line above the buttons: level, RT, precursor and polarity of the spectrum. */
function specLine(/** @type {any} */ q) {
  if (q.ei) return eiLine(q);
  const pol = q.pol > 0 ? "+" : q.pol < 0 ? "−" : "?", w = whole(q) ? q.isolation : null;
  return I18N.t("bn.idn.spec", { rt: q.rt != null ? q.rt.toFixed(2) + " min" : "–", mz: w ? `${+w.lo.toFixed(2)}–${+w.hi.toFixed(2)}` : q.prec != null ? Number(q.prec).toFixed(4) : "–", pol });
}
const levelOf = (/** @type {any} */ l) => (/msn/i.test(`${l.name} ${l.file || ""}`) ? 3 : 2);
const polOf = (/** @type {any} */ l) => (l.pos && !l.neg ? 1 : l.neg && !l.pos ? -1 : 0);
const fmtOf = (/** @type {any} */ l) => String((l.fmt || (String(l.file || "").match(/\.(\w+)$/) || [])[1] || "mzlib")).toLowerCase();
const ROW = /** @type {Record<string, string>} */ ({ ok: "bn.idn.row.ok", pol: "bn.idn.row.pol", lvl: "bn.idn.row.lvl", tech: "bn.idn.row.tech", noSpec: "bn.idn.row.noSpec", userOn: "bn.idn.row.userOn", userOff: "bn.idn.row.userOff" });
/** The state of a library row: `on`, and the key of the tooltip that says why. Without a spectrum the user's choice or «on» (MSⁿ off): compatibility waits for the spectrum. */
function rowState(/** @type {any} */ l, /** @type {any} */ q) {
  if (S.ticks.has(l.id)) return { on: !!S.ticks.get(l.id), why: S.ticks.get(l.id) ? "userOn" : "userOff" };
  if (levelOf(l) > 2) return { on: false, why: "lvl" };
  if (!q) return { on: true, why: "noSpec" };
  if (q.ei && !hasEi(l)) return { on: false, why: "tech" };
  if (q.pol && polOf(l) && polOf(l) !== q.pol) return { on: false, why: "pol" };
  return { on: true, why: "ok" };
}
const isOn = (/** @type {any} */ l, /** @type {any} */ q) => rowState(l, q).on;

/** The engine's answer (libmatch/1, mzlab_lib::libmatch_req) as the rows the tab draws: one row per spectrum with its own name, key and SMILES, the compounds of the document as the groups (best spectrum first, the engine's order).
 * `dprec` is the query precursor minus the library's, in the unit of the tolerance, as in «What is it?» and the CLI; the pairs are the indexes of the query and library peaks the mirror plot joins. */
function adapt(/** @type {any} */ got, /** @type {any} */ q, /** @type {string} */ unit) {
  const none = { libs: got.libs || 0, ids: /** @type {string[]} */ ([]), libraries: /** @type {any[]} */ ([]), results: /** @type {any[]} */ ([]), groups: /** @type {number[][]} */ ([]), query: { mz: /** @type {number[]} */ ([]), it: /** @type {number[]} */ ([]) } };
  if (!got.libs || !got.text) return none;
  const doc = JSON.parse(got.text), qm = /** @type {number[]} */ (doc.query.mz), at = (/** @type {number[]} */ a, /** @type {number} */ m) => a.indexOf(m);
  none.polymer = doc.polymer || null; none.compare = doc.compare || null; none.flags = doc.flags || null; none.query_ri = doc.query_ri; none.skipped = doc.skipped || null; none.query = doc.query; none.libraries = doc.libraries; none.ei = !!q.ei; none.mode = modeOf(q); none.ids = got.ids || [];
  for (const c of doc.compounds) {
    const g = /** @type {number[]} */ ([]);
    for (const s of c.spectra) {
      const pairs = /** @type {number[][]} */ (s.pairs.map((/** @type {any} */ p) => [at(qm, p.query_mz), at(s.library_mz, p.library_mz), p.kind === "shifted" ? 1 : 0, p.frag_df ?? null]).filter((/** @type {number[]} */ p) => p[0] >= 0 && p[1] >= 0));
      g.push(none.results.push({ name: s.name || c.name, ik: s.inchikey, ik14: c.inchikey14, formula: c.formula, smiles: s.smiles, scope: s.evidence_scope, type: s.adduct, libId: none.ids[s.library], lib: doc.libraries[s.library]?.name || "", inst: s.instrument, ce: s.ce, accession: s.accession,
        ent: s.entropy, cos: s.cosine, measured: s.measured && { ent: s.measured.entropy, cos: s.measured.cosine }, ...(q.ei ? { score: s.score, rev: s.reverse, ri: s.ri } : {}), shared: s.matched, dm: s.delta_mz, df: s.delta_formula || "", dprec: q.ei || !(q.prec > 0) ? null : unit === "ppm" ? s.delta_ppm : s.delta_mz, nlib: s.library_mz.length, explained: s.explained, entDn: s.entropy_denoised, version: doc.libraries[s.library]?.version, license: s.licence, zq: s.query_charge, zl: s.library_charge, zoff: s.charge_check === "mismatch", prec: s.library_prec, pairs, spec: s.specific ?? null, mz: s.library_mz, it: s.library_it, env: c.envelope, cont: c.contaminant, drt: s.drt, hint: doc.libraries[s.library]?.rt_hint }) - 1);
    }
    none.groups.push(g);
  }
  return none;
}
/** What the engine left out because it is damaged (`skipped` of libmatch/1, LIB-SKIPPED-UI): the answer below comes from the rest. */
function skippedHtml(/** @type {any} */ res) {
  const s = res && res.skipped, names = s ? s.libraries.map((/** @type {number} */ i) => res.libraries[i]?.name || "?") : [];
  return !s || !(names.length || s.entries) ? "" : h`<p class="sm fail" id="idn-skip" role="status">${[names.length ? I18N.t("bn.idn.skipLib", { l: names.join(", ") }) : "", s.entries ? I18N.t("bn.idn.skipEnt", { n: s.entries }) : "", I18N.t("bn.idn.skipDo")].filter(Boolean).join(" ")}</p>`;
}
/** The mode of the search: an EI spectrum or a whole DIA window has no precursor to shift, so it is always exact. */
const modeOf = (/** @type {any} */ q) => (q && (q.ei || whole(q)) ? "exact" : MODE.v);
/** One search of the engine for the spectrum `q` over the libraries `use`; `compare` names the compounds whose telling peaks are wanted (LIB-ISOMER-COMPARE); `run` drops the ticks and searches plain when the engine refuses them (a compound not in this answer). */
const askMatch = (/** @type {any} */ LIBS, /** @type {any} */ q, /** @type {any} */ prof, /** @type {string[]} */ use, /** @type {{ tolx?: number, adduct?: string }} */ extra, /** @type {string[] | undefined} */ compare, /** @type {any} */ fl = undefined) => LIBS.call("match", { ...(q.ei ? eiFields() : {}), fl, peaks: livePeaks(q.peaks), prec: q.prec, isolation: q.isolation, charge: q.charge, pol: q.pol, tol: { v: prof.v * (extra.tolx || 1), unit: prof.unit }, frag: prof.hr ? 0.01 : 0.5, ids: use, top: 15, rt: q.rt, chrom: S.chrom, mode: modeOf(q), adduct: extra.adduct, compare, contEnt: contCut().entropy_min, contPeaks: contCut().peaks_min_few });
/** The key of a group (its first entry): the first block of the InChIKey, else the name. */
const keyOf = (/** @type {any} */ r) => String(r.ik14 || r.ik || "").slice(0, 14).toUpperCase() || "n:" + String(r.name || "").toLowerCase().replace(/[^a-z0-9]+/g, "");
/** Version and SHA-256 a library states about itself (the last search's document, else the list): what an annotation needs to be reproduced; empty when it says nothing. */
/** The result entry of a library: matched by id (two libraries can share a display name), in the order the engine answered. */
const resLib = (/** @type {any} */ l) => { const k = S.res && S.res.ids ? S.res.ids.indexOf(l.id) : -1; return k >= 0 ? S.res.libraries[k] : null; };
const provOf = (/** @type {any} */ l) => { const r = resLib(l), v = (r && r.version) || l.version || "", d = (r && r.sha256) || l.sha256 || ""; return [v && `v${v}`, d && `SHA-256 ${String(d).slice(0, 12)}…`].filter(Boolean).join(" · "); };
/** What the last search says of the retention times of a library: comparable with this file or why not (empty before a search). */
const RT_WHY = /** @type {Record<string, string>} */ ({ comparable: "bn.idn.rt.comparable", different: "bn.idn.rt.different", library_unstated: "bn.idn.rt.libUnstated", query_unstated: "bn.idn.rt.queryUnstated" });
/** The chromatography of the file, typed by the user: the retention hint needs it to match the one a library states. */
const chromRow = () => h`<div class="idn-row sm"><label for="idn-chrom" class="muted" title="${I18N.t("bn.idn.chromTip")}">${I18N.t("bn.idn.chrom")}</label><input type="text" id="idn-chrom" maxlength="200" value="${S.chrom}" placeholder="${I18N.t("bn.idn.chromPh")}" title="${I18N.t("bn.idn.chromTip")}" autocomplete="off"></div>`;
const rtTip = (/** @type {any} */ l) => { const r = resLib(l); return r && r.rt_hint && S.chrom ? ` · ${I18N.t(RT_WHY[r.rt_hint] || RT_WHY.query_unstated)}` : ""; };
// the retention hint: the signed difference when the library states the chromatography given above; «unavailable» only once one was given
const rtOf = (/** @type {any} */ r) => (r.drt != null ? I18N.t("bn.idn.drt", { d: (r.drt >= 0 ? "+" : "") + r.drt.toFixed(2) }) : S.chrom ? I18N.t("bn.idn.drtNA") : "");
/** A library name without the adduct some sources append («… [M+H]+»). */
const bare = (/** @type {string} */ n) => { const w = String(n || "").trim().split(/\s+/); if (w.length > 1 && /^\[?M[+-]/i.test(w[w.length - 1])) w.pop(); return w.join(" "); };
/** Links to PubChem and CompTox by InChIKey (opened in a new tab; nothing is fetched from the page). */
const linksOf = (/** @type {any} */ r) => (r && /^[A-Z]{14}-[A-Z]{10}-[A-Z]$/.test(String(r.ik || "")) ? h` · <a href="https://pubchem.ncbi.nlm.nih.gov/#query=${r.ik}" target="_blank" rel="noopener noreferrer" title="${I18N.t("bn.idn.pubchem")}">${I18N.t("bn.idn.pubchemL")}</a> · <a href="https://comptox.epa.gov/dashboard/search-results?input_type=inchikey&amp;inputs=${r.ik}" target="_blank" rel="noopener noreferrer" title="${I18N.t("bn.idn.comptox")}">${I18N.t("bn.idn.comptoxL")}</a>` : "");
/** The line above the mirror: library, instrument, collision energy and cosine of the chosen spectrum (what explains intensities that differ). */
const mirHead = (/** @type {any} */ r, /** @type {boolean} */ analog) => (r ? [bare(r.name), r.lib, r.inst, r.ce ? `${r.ce}${/^[\d.]+$/.test(String(r.ce)) ? " eV" : ""}` : "", `${I18N.t(analog ? "lib.an.mcos" : "lib.col.cosine")} ${r.cos.toFixed(2)}`].filter(Boolean).join(" · ") : "");
/** The one-click next steps of an empty answer: the user starts each one, each states its parameter in its tooltip; the adducts are those of the engine's table for the polarity. */
function stepsHtml(/** @type {any} */ res) {
  const adducts = res.pol < 0 ? ["[M+Cl]-", "[M+HCOO]-", "[M+CH3COO]-"] : ["[M+Na]+", "[M+NH4]+", "[M+K]+"], v = res.tolv, w = v * 2;
  const btn = (/** @type {string} */ attrs, /** @type {string} */ lab, /** @type {string} */ tip) => h`<button type="button" class="idn-step" ${raw(attrs)} title="${tip}">${lab}</button>`;
  return h`<div class="idn-row sm" id="idn-steps" role="group" aria-label="${I18N.t("bn.idn.steps")}"><span class="muted">${I18N.t("bn.idn.steps")}</span>${raw(
    (res.mode === "analog" ? "" : btn('data-step="analog"', I18N.t("bn.idn.step.analog"), I18N.t("bn.idn.step.analogTip")))
    + (res.tolx ? "" : btn('data-step="tol"', I18N.t("bn.idn.step.tol"), I18N.t("bn.idn.step.tolTip", { v: w, w: v, unit: res.unit })))
    + (res.adduct ? "" : adducts.map(a => btn(`data-step="adduct" data-adduct="${a}"`, I18N.t("bn.idn.step.adduct", { a }), I18N.t("bn.idn.step.adductTip", { a }))).join(""))
  )}</div>`;
}

/** The cut of the contaminant level: the thresholds in force (`entropy_min`, `peaks_min_few` of the confidence settings), sent with the request. */
const contCut = () => /** @type {any} */ (window).LIVELLI?.thresholds?.() || {};
/** Known contaminant (CONT-MS2-TAG, #5927): the flag of the compound and, in identity mode, the engine's level of its best spectrum (`libmatch/1` `contaminant.level`; the CLI gives the same):
 * «Spectrum matches» or «Spectrum differs», with the scores and no verdict. «Mass only» is not a level of a hit (the lists by mass, `liste.js`). Nothing is hidden or reordered. */
function contHtml(/** @type {any} */ r) {
  if (!r.cont) return "";
  const cls = (r.cont.classes || []).map((/** @type {string} */ c) => c.replace(/_/g, " ")).join(", "), lv = r.cont.level === "spectrum_matches" ? "confirmed" : r.cont.level === "spectrum_differs" ? "differs" : "";
  return h`<span class="cont" title="${I18N.t("bn.idn.contTip")}"><b>${cls ? I18N.t("bn.idn.cont", { cls }) : I18N.t("bn.idn.contNo")}</b>${raw(lv ? h`<span class="lv">${I18N.t("bn.idn.contLv." + lv, { e: r.ent.toFixed(2), c: r.cos.toFixed(2) })}</span>` : "")}</span>`;
}

/** The polymer series of the query spectrum (`polymer` of libmatch/1, CONT-POLYMER, #5927): a flag line above the table, nothing is hidden or moved. */
function polyHtml(/** @type {any} */ p) {
  return p ? h`<p class="sm cont" role="status" title="${I18N.t("bn.idn.polyTip")}"><b>${I18N.t("bn.idn.poly", { name: p.name, unit: p.unit, delta: p.delta.toFixed(4), steps: p.steps })}</b></p>` : "";
}

/** The candidates: entropy (the order) and cosine side by side, Δ precursor, matched peaks over the peaks of the spectrum; under the name formula · adduct · library. */
const displayName = (/** @type {any} */ l) => l.catalogName || l.name;
function tableOf(/** @type {any[]} */ installed, /** @type {any} */ res, /** @type {string} */ unit, /** @type {any} */ camp = null) {
  if (!res) return "";
  if (!res.libs) return h`<p class="muted" role="status">${I18N.t("bn.idn.none")}</p>`;
  const note = polyHtml(res.polymer) + (res.step ? h`<p class="sm muted" id="idn-step" role="status">${res.step}</p>` : "");
  if (!res.results.length) return h`${raw(note)}<p class="muted" role="status">${I18N.t(res.ei ? "bn.idn.ei.noRes" : "bn.idn.noRes")}</p>${raw(res.ei || res.whole ? "" : stepsHtml(res))}`;
  // Document library order follows the selected ids, even for equal file stems.
  const byId = new Map(installed.map(l => [l.id, l]));
  const source = (/** @type {any} */ r) => byId.get(r?.libId);
  const title = (/** @type {any} */ r) => source(r)?.catalogName || r?.lib;
  const an = res.mode === "analog", dm = (/** @type {any} */ r) => `${(r.dm >= 0 ? "+" : "") + r.dm.toFixed(4)}${r.df ? ` (${r.df})` : ""}`;
  const dp = (/** @type {number} */ d) => deltaText(d, unit);
  const of = res.query ? res.query.mz.length : 0;
  // the head of a group names its libraries' count when they are several: the same compound found in more than one library
  const sub = (/** @type {any} */ r, /** @type {number[]} */ g) => { const libs = [...new Set(g.map(i => res.results[i].libId ?? res.results[i].lib))]; return [r.formula, r.type, libs.length > 1 ? I18N.t("bn.idn.libsN", { n: libs.length }) : title(r)].filter(Boolean).join(", "); };
  const subOf = (/** @type {any} */ r) => [title(r), r.inst, r.ce ? `CE ${r.ce}` : ""].filter(Boolean).join(" · ");
  const groups = res.groups.slice(0, 15);
  const tr = (/** @type {number} */ i, /** @type {boolean} */ head, /** @type {number[]} */ g) => { const r = res.results[i], open = S.openG.has(keyOf(r));
    const badge = head && g.length > 1 ? h`<button type="button" class="nsp" data-g="${keyOf(r)}" aria-expanded="${String(open)}" title="${I18N.t("bn.idn.grpTip", { n: g.length })}">×${g.length}</button>` : "";
    return h`<tr data-i="${i}" tabindex="0" class="${(i === S.pick ? "sel" : "") + (head ? "" : " alt")}" aria-selected="${String(i === S.pick)}" title="${I18N.t("bn.idn.resRow")}"><th scope="row">${raw(head && cmpable(keyOf(r)) ? h`<input type="checkbox" data-cmp="${keyOf(r)}" ${raw(cmpChecked(keyOf(r)) ? "checked" : "")} ${raw(cmpFull(keyOf(r)) ? "disabled" : "")} aria-label="${I18N.t("bn.idn.cmpPick", { name: bare(r.name) })}" title="${I18N.t("bn.idn.cmpPickTip")}"> ` : "")}${isAssigned(res.key, r) ? "✓ " : ""}${head ? bare(r.name) : ""}${raw(badge)}<span class="sub" title="${source(r)?.file || r.lib || ""}">${[head ? sub(r, g) : subOf(r), an || r.dprec == null ? "" : `Δ ${dp(r.dprec)} ${unit}`, r.zoff ? I18N.t("lw.charge.different", { file: r.zq, library: r.zl }) : "", res.ei ? riOf(r) : rtOf(r)].filter(Boolean).join(" · ")}</span>${raw(isoHtml(CHK.iso, itemOf(r), CHK.items))}${raw(head ? contHtml(r) : "")}</th>${raw(an ? h`<td class="num" title="${I18N.t("bn.idn.dmzTip")}">${dm(r)}</td>` : "")}<td class="num" title="${measuredText(r)}">${(res.ei ? r.score : r.ent).toFixed(2)}</td><td class="num" title="${measuredText(r)}">${(res.ei ? r.rev : r.cos).toFixed(2)}</td><td class="num" title="${I18N.t("bn.idn.peaksTip")}">${r.shared}/${of}</td></tr>`; };
  const rows = groups.map(g => tr(g[0], true, g) + (S.openG.has(keyOf(res.results[g[0]])) ? g.slice(1).map(i => tr(i, false, g)).join("") : "")).join("");
  return h`${raw(note)}<div class="sec">${I18N.t("bn.idn.resN", { n: res.groups.length })}</div><div class="idn-sc"><table><caption class="sr-only">${I18N.t("bn.idn.res")}</caption><thead><tr><th scope="col">${I18N.t("lib.col.name")}</th>${raw(an ? h`<th scope="col" class="num" title="${I18N.t("bn.idn.dmzTip")}">${I18N.t("bn.idn.dmz")}</th>` : "")}${raw(res.ei ? eiHeads() : h`<th scope="col" class="num" title="${I18N.t(an ? "bn.idn.entAnalogTip" : "bn.idn.entTip")}">${I18N.t("lib.col.entropy")}${an ? "" : "\u00a0▾"}</th><th scope="col" class="num" title="${I18N.t(an ? "bn.idn.cosAnalogTip" : "bn.idn.cosTip")}">${I18N.t("lib.col.cosine")}${an ? "\u00a0▾" : ""}</th>`)}<th scope="col" class="num" title="${I18N.t("lib.col.shared")}">${I18N.t("bn.idn.col.peaks")}</th></tr></thead><tbody>${raw(rows)}</tbody></table></div>${raw(flagsHtml(res.flags, bare(res.results[res.groups[0] ? res.groups[0][0] : 0]?.name || "")))}<div class="sm muted" id="idn-mirh" title="${source(res.results[S.pick])?.file || ""}">${mirHead({ ...res.results[S.pick], lib: title(res.results[S.pick]) }, an)}${raw(linksOf(res.results[S.pick]))}</div><canvas id="idn-mir"></canvas>${raw(toolsHtml(S.loss, !res.ei))}<div class="sm muted" id="idn-env"></div><div class="sm idn-cmp" id="idn-cmp"></div><div class="sm idn-mute" id="idn-mute"></div>${raw(assignHtml(res, S.pick, camp))}`;
}

/** The library switches; after a search they fold into one line that names the libraries on. */
function libsHtml(/** @type {any[]} */ libs, /** @type {any} */ q, /** @type {any[]} */ on) {
    const rows = libs.map((/** @type {any} */ l) => { const st = rowState(l, q), label = displayName(l), tip = I18N.t(ROW[st.why], { name: label, n: Number(l.n).toLocaleString() }) + ` · ${fmtOf(l)}` + (provOf(l) ? ` · ${provOf(l)}` : "") + rtTip(l) + (l.catalogName ? " · " + l.file : "");
    return h`<tr class="${st.on ? "" : "off"}" title="${tip}"><td><input type="checkbox" role="switch" data-id="${l.id}" ${raw(st.on ? "checked" : "")} aria-label="${label}" title="${tip}"></td><td>${label}</td><td class="num">${Number(l.n).toLocaleString()}</td><td><span class="chip">${levelOf(l) === 3 ? "MSⁿ" : polOf(l) > 0 ? "+" : polOf(l) < 0 ? "−" : "±"}</span></td></tr>`; }).join("");
  return !libs.length ? h`<div class="idn-row"><span class="muted">${I18N.t("bn.idn.none")}</span><button type="button" id="idn-get">${I18N.t("bn.idn.getLibrary")}</button></div>`
    : S.fold && S.res ? h`<button type="button" class="fold" id="idn-fold" aria-expanded="false" title="${I18N.t("bn.idn.foldTip")}"><span>${I18N.t("bn.idn.onN", { on: on.length, n: libs.length })} · ${on.map(displayName).join(", ")}</span><span aria-hidden="true">▸</span></button>`
    : h`${raw(S.res ? h`<button type="button" class="fold" id="idn-fold" aria-expanded="true" title="${I18N.t("bn.idn.foldTip")}"><span>${I18N.t("bn.idn.onN", { on: on.length, n: libs.length })}</span><span aria-hidden="true">▾</span></button>` : h`<div class="sec">${I18N.t("bn.idn.onN", { on: on.length, n: libs.length })}</div>`)}<div class="idn-sc"><table><caption class="sr-only">${I18N.t("bn.idn.libs")}</caption><thead class="sr-only"><tr><th scope="col">${I18N.t("bn.idn.col.on")}</th><th scope="col">${I18N.t("lib.col.name")}</th><th scope="col">${I18N.t("lib.col.spectra")}</th><th scope="col">${I18N.t("lib.col.polarity")}</th></tr></thead><tbody>${raw(rows)}</tbody></table></div>`;
}

/** The mirror of the chosen candidate (LIB.mirror, with its data table) and a diamond on the axis at the precursor of the spectrum. */
function drawMirror(/** @type {HTMLElement} */ b, /** @type {any} */ q, /** @type {any} */ prof, /** @type {any} */ LIBS, /** @type {any} */ sp = null) {
  const cv = /** @type {HTMLCanvasElement | null} */ (b.querySelector("#idn-mir")), r = S.res && S.res.results[S.pick];
  if (!cv || !r || !q || !S.res.query || !S.res.query.mz.length) return;
  if (sp) mirrorTools(b, sp, q, prof, LIBS);
  LIBS.mirror(cv, { ...S.res.query, prec: q.prec, frag: prof.hr ? 0.01 : 0.5, hr: prof.hr, loss: S.loss }, r);
  paintEnvelope(cv, r.env); if (S.loss && S.res.key === keyOfQ(q)) paintLoss(cv, () => drawMirror(b, q, prof, LIBS)); else delete cv.dataset.loss; const note = b.querySelector("#idn-env"); if (note) note.textContent = envelopeNote(r.env);
  paintCompare(cv, S.res.compare, keyOf(r)); compareTable(b.querySelector("#idn-cmp"), S.res.compare, k => { const g = S.res.groups.find((/** @type {number[]} */ x) => keyOf(S.res.results[x[0]]) === k); return g ? bare(S.res.results[g[0]].name) : ""; }, prof.hr ? 4 : 2);
  const m = /** @type {any} */ (cv)._mg, g = cv.getContext("2d"); if (!m || !g || !(q.prec > 0)) return;
  const x = m.X(q.prec), y = m.mid; g.fillStyle = getComputedStyle(cv).getPropertyValue("--accent"); g.beginPath(); g.moveTo(x, y - 5); g.lineTo(x + 4, y); g.lineTo(x, y + 5); g.lineTo(x - 4, y); g.closePath(); g.fill();
  cv.dataset.prec = String(q.prec);
}

/** Draws the tab in `b` for the spectrum panel `sp` (null when the cell has none). `stale()` tells if a newer draw has replaced this one. */
/** The isotope checks of the candidates of a search: the items and the engine's answer are kept together, and a later search wins over an earlier one. */
async function checksOf(/** @type {any} */ q, /** @type {boolean} */ hr, /** @type {any} */ res) {
  const gen = ++CHK.gen; let items = /** @type {string[]} */ ([]), iso = null;
  if (hr) { items = /** @type {string[]} */ ([...new Set(res.groups.slice(0, 15).flatMap((/** @type {number[]} */ g) => g.map(i => itemOf(res.results[i]))).filter(Boolean))]).slice(0, 40); if (items.length) iso = await askChecks(q, true, items); }
  if (gen === CHK.gen) { CHK.items = items; CHK.iso = iso; }
}

/** The mode switch and the next-step buttons of an empty answer: each click starts one search (`run`), or draws the tab again when there is no answer to search anew. */
function wireModes(/** @type {HTMLElement} */ b, /** @type {any} */ LIBS, /** @type {any} */ q, /** @type {() => void} */ draw, /** @type {(user: boolean, extra?: { tolx?: number, adduct?: string }) => void} */ run) {
  b.querySelector("#idn-get")?.addEventListener("click", () => LIBS.open());
  if (q) import("./libreria-msn.js").then(m => { const box = b.querySelector(".idn"); if (box) m.mountMsn(/** @type {HTMLElement} */ (box), q.f); }).catch(() => {});   // MS3+ file: the MSn tree search, the block of the window (lazy)
  b.querySelectorAll("[data-mode]").forEach(m => { const e = /** @type {HTMLElement} */ (m); e.onclick = () => { const v = e.dataset.mode === "analog" ? "analog" : "exact"; if (v === MODE.v) return; MODE.v = v; if (S.res && q) run(false); else draw(); const nb = /** @type {HTMLElement | null} */ (b.querySelector(`[data-mode="${v}"]`)); if (nb) nb.focus(); }; });
  b.querySelectorAll("button[data-step]").forEach(t => { const e = /** @type {HTMLElement} */ (t); e.onclick = () => { const k = e.dataset.step; if (k === "analog") { MODE.v = "analog"; run(true); } else if (k === "tol") run(true, { tolx: 2 }); else run(true, { adduct: String(e.dataset.adduct) }); }; });
}

/** The buttons under the mirror: the switch redraws it, «Enlarge» opens the «What is it?» window of the same spectrum. */
function mirrorTools(/** @type {HTMLElement} */ b, /** @type {any} */ sp, /** @type {any} */ q, /** @type {any} */ prof, /** @type {any} */ LIBS) {
  wireTools(b, { sp, lossOn: () => S.loss, setLoss: on => { S.loss = on; }, redraw: () => drawMirror(b, q, prof, LIBS), enlarge: () => LIBS.whatIs(sp),
    pick: () => { const r = S.res && S.res.key === keyOfQ(q) && S.res.results[S.pick]; return r ? { r, unit: prof.unit, nq: S.res.query.mz.length, bare: bare(r.name) } : null; } });
}

/** The key of a spectrum: a result carries the key of the spectrum it was searched for. */
const keyOfQ = (/** @type {any} */ q) => (q ? `${q.f ? idOf(q.f) : ""}|${q.f && q.f.k}|${q.sid ?? ""}|${q.prec}|${q.rt}|${q.peaks.length}` : "");
/** The chromatography typed belongs to the file it was typed for: another file starts empty, another scan of the same file keeps it. */
const CF = { id: /** @type {string | number} */ ("") };
function fileChrom(/** @type {any} */ q) { const id = q && q.f ? idOf(q.f) : ""; if (q && CF.id !== id) { if (CF.id) S.chrom = ""; CF.id = id; } }

/** «Loaded: n · ignored: m»; the count of ignored files opens the list when there is something to list. */
const msgHtml = () => {
  const g = S.ign; if (!g) return h`${S.msg}`;
  const txt = I18N.t("bn.idn.ignN", { m: g.miss.length });
  return h`${I18N.t("bn.idn.loadedN", { n: g.n })} · ${raw(g.miss.length + g.part.length ? h`<button type="button" class="lnk" id="idn-ign" aria-expanded="${String(S.open)}" aria-controls="idn-ignl">${txt}</button>` : h`${txt}`)}`;
};
const group = (/** @type {string} */ title, /** @type {[string, string][]} */ list) => {
  const by = new Map(); for (const [n, w] of list) by.set(w, [...(by.get(w) || []), n]);
  return [...by].map(([w, ns]) => h`<details><summary>${title}: ${w} · ${ns.length}</summary><ul>${raw(ns.slice(0, 200).map((/** @type {string} */ n) => h`<li>${n}</li>`).join(""))}${raw(ns.length > 200 ? h`<li>${I18N.t("bn.idn.ign.more", { n: ns.length - 200 })}</li>` : "")}</ul></details>`).join("");
};
const ignHtml = () => (S.ign && S.open ? h`<div class="ign" id="idn-ignl" role="region" aria-label="${I18N.t("bn.idn.ign.title")}">${raw(group(I18N.t("bn.idn.ign.miss"), S.ign.miss))}${raw(group(I18N.t("bn.idn.ign.part"), S.ign.part))}</div>` : "");

// Keep the old table visible during a search. Its groups disappear with the next reply.
function lockGroups(/** @type {HTMLElement} */ b) {
  const results = b.querySelector("#idn-res");
  results?.setAttribute("aria-busy", "true");
  results?.querySelectorAll("button.nsp").forEach(el => el.setAttribute("disabled", ""));
}

function wireRows(/** @type {HTMLElement} */ b, /** @type {() => void} */ draw) {
  if (S.busy) lockGroups(b);
  b.querySelectorAll("#idn-res tbody tr[data-i]").forEach(t => {
    const r = /** @type {HTMLElement} */ (t);
    const pick = () => {
      S.pick = Number(r.dataset.i);
      draw();
      const n = /** @type {HTMLElement | null} */ (b.querySelector(`#idn-res tr[data-i="${S.pick}"]`));
      n?.focus();
    };
    r.onclick = e => {
      const nb = /** @type {HTMLElement} */ (e.target).closest(".nsp");
      if (!nb) return pick();
      if (S.busy) return;
      const k = String(/** @type {HTMLElement} */ (nb).dataset.g);
      if (S.openG.has(k)) S.openG.delete(k); else S.openG.add(k);
      draw();
    };
    r.onkeydown = e => {
      if (e.target === r && (e.key === "Enter" || e.key === " ")) { e.preventDefault(); pick(); }
    };
  });
}

function libraryTrigger(/** @type {HTMLElement} */ b) {
  const add = /** @type {HTMLButtonElement} */ (b.querySelector("#idn-add")), pop = /** @type {HTMLElement} */ (b.querySelector("#idn-pop"));
  const setPop = (/** @type {boolean} */ o) => { S.pop = o; if (!o) S.cat = false; pop.hidden = !o; add.setAttribute("aria-expanded", String(o)); if (o) window.CLOSABLE?.add(pop, () => { setPop(false); add.focus(); }, add, { x: false }); };
  add.onclick = e => {
    setPop(pop.hidden);
    if (!pop.hidden && !e.detail) pop.querySelector("button")?.focus();
  };
  return setPop;
}

export async function render(/** @type {HTMLElement} */ b, /** @type {any} */ sp, /** @type {() => boolean} */ stale, /** @type {any} */ camp = null) {
  if (!document.getElementById("idn-css")) { const st = document.createElement("style"); st.id = "idn-css"; st.textContent = css; document.head.appendChild(st); }
  const LIBS = /** @type {any} */ (window).LIB, q = sp && sp.level === 2 ? (sp._q || searched(LIBS.queryOf(sp))) : await eiQuery(sp, LIBS); if (stale()) return; fileChrom(q); if (q && q.ei) riFor(keyOfQ(q));
  const prof = q && q.ei ? { hr: false, v: EI_FRAG, unit: "Da" } : q ? (q.prof || LIBS.profOf(q.f)) : { hr: false, v: 0.5, unit: "Da" };
  let libs = [];
  try { libs = (await LIBS.call("list")).libs || []; } catch (e) { libs = []; }
  if (stale()) return; Object.assign(b, { _idnP: sp, _idnD: sp?._a?.data?.[0]?.d });      // the spectrum of this search: banco.js draws the tab again when it shows another scan
  const key = keyOfQ(q);
  const ids = () => libs.filter((/** @type {any} */ l) => q && isOn(l, q)).map((/** @type {any} */ l) => l.id);
  const draw = () => {
    const on = libs.filter((/** @type {any} */ l) => isOn(l, q)), why = !q ? "bn.idn.goNoSpec" : !on.length ? "bn.idn.goNoLib" : "bn.idn.goTip";
    const ei = !!(q && q.ei), libTable = (ei ? riRow(S.res) + eiHint(libs) : chromRow()) + libsHtml(libs, q, on), focusBack = holdFocus(b);
    b.innerHTML = h`<div class="idn"><div class="idn-row muted" role="status"><span>${q ? (camp && (sp.title || q.title) ? (sp.title || q.title) + " · " : "") + specLine(q) : I18N.t("bn.idn.needMs2")}</span><span id="idn-pur-slot">${raw(CHK.pur)}</span>${raw(whole(q) ? h`<span>${I18N.t("lw.dia.choose")}</span>` : q ? h`<span class="tol" title="${ei ? I18N.t("bn.idn.ei.tolTip") : I18N.t("bn.idn.tolTip", { f: prof.hr ? "0.01" : "0.5" })}">± ${prof.v} ${prof.unit}</span>` : "")}</div><div class="idn-row sm" id="idn-trend" hidden></div>
      <div class="idn-row"><button type="button" id="idn-go" aria-disabled="${String(why !== "bn.idn.goTip")}" title="${I18N.t(why)}">${I18N.t("bn.idn.search")}</button><span class="idn-mode" role="group" aria-label="${I18N.t("bn.idn.mode")}" ${raw(ei || whole(q) ? "hidden" : "")}>${raw([["exact", "bn.idn.mode.exact", "bn.idn.mode.exactTip"], ["analog", "bn.idn.mode.analog", "bn.idn.mode.analogTip"]].map(([k, lab, tip]) => h`<button type="button" data-mode="${k}" aria-pressed="${String(MODE.v === k)}" title="${I18N.t(tip)}">${I18N.t(lab)}</button>`).join(""))}</span><button type="button" id="idn-add" aria-expanded="${String(S.pop)}" aria-controls="idn-pop" aria-haspopup="menu" title="${I18N.t("bn.idn.addTip")}">${I18N.t("bn.idn.add")} ▾</button>
        <div class="idn-pop" id="idn-pop" role="menu" ${raw(S.pop ? "" : "hidden")}><span id="idn-menu"></span><button type="button" role="menuitem" id="idn-file">${I18N.t("bn.idn.loadFile")}</button><button type="button" role="menuitem" id="idn-dir">${I18N.t("bn.idn.loadDir")}</button></div>
        <input type="file" id="idn-fin" accept=".msp,.mgf,.msl,.json,.jsonl,.ndjson,.mzlib" multiple hidden><input type="file" id="idn-din" webkitdirectory multiple hidden></div>
      <div class="sm muted" id="idn-msg" role="status" aria-live="polite">${raw(msgHtml())}</div>${raw(ignHtml())}${raw(libTable)}
      <div id="idn-res" aria-busy="${S.busy}">${raw(skippedHtml(S.res))}${raw(tableOf(libs, S.res, prof.unit, camp))}</div></div>`;
    b.querySelectorAll("input[data-id]").forEach(c => { const i = /** @type {HTMLInputElement} */ (c); i.onchange = () => { S.ticks.set(String(i.dataset.id), i.checked); draw(); }; }); wireRi(b, () => (S.res || S.busy ? run(false) : draw())); const ch = /** @type {HTMLInputElement | null} */ (b.querySelector("#idn-chrom")); if (ch) ch.onchange = () => { S.chrom = ch.value.trim(); S.res || S.busy ? run(false) : draw(); };
    const ig = b.querySelector("#idn-ign"); if (ig) ig.addEventListener("click", () => { S.open = !S.open; draw(); const nb = /** @type {HTMLElement | null} */ (b.querySelector("#idn-ign")); if (nb) nb.focus(); });
    /** @type {HTMLElement} */ (b.querySelector("#idn-pur-slot")).onclick = e => { const x = /** @type {HTMLElement} */ (e.target).closest("[data-better]"); if (x && sp) /** @type {any} */ (window).DDA.selectMs2(sp, Number(/** @type {HTMLElement} */ (x).dataset.better), { zoom: false }); }; const fd = b.querySelector("#idn-fold"); if (fd) fd.addEventListener("click", () => { S.fold = !S.fold; draw(); const nf = /** @type {HTMLElement | null} */ (b.querySelector("#idn-fold")); if (nf) nf.focus(); }); wireModes(b, LIBS, q, draw, run);
    const go = /** @type {HTMLButtonElement} */ (b.querySelector("#idn-go")); go.onclick = () => (why === "bn.idn.goTip" ? run(true) : say(I18N.t(why)));
    const setPop = libraryTrigger(b);
    const fin = /** @type {HTMLInputElement} */ (b.querySelector("#idn-fin")), din = /** @type {HTMLInputElement} */ (b.querySelector("#idn-din"));
    /** @type {HTMLElement} */ (b.querySelector("#idn-file")).onclick = () => { setPop(false); fin.click(); }; /** @type {HTMLElement} */ (b.querySelector("#idn-dir")).onclick = () => { setPop(false); din.click(); };
    fin.onchange = () => { load([...(fin.files || [])]); fin.value = ""; }; din.onchange = () => { load([...(din.files || [])]); din.value = ""; };
    catalogMenu(/** @type {HTMLElement} */ (b.querySelector("#idn-menu")), S);
    wireRows(b, draw);
    drawMirror(b, q, prof, LIBS, camp ? null : sp); wireMute(b, q, () => run(false)); wireCompare(b, () => run(false)); wireAssign(b, S.res, S.pick, draw, camp, q, mutedList()); mountTrend(b, q, prof); focusBack();
  };
  const say = (/** @type {string} */ t) => { S.msg = t; S.ign = null; const m = b.querySelector("#idn-msg"); if (m) m.textContent = t; };
  /** Reads what the engine knows (msp, mgf, json, mzlib); the rest of a folder is counted and listed with the reason, never dropped silently. */
  async function load(/** @type {File[]} */ files) {
    /** @type {Ign} */ const g = { n: 0, miss: [], part: [] }, seen = new Set(libs.map((/** @type {any} */ l) => l.file || ""));
    for (const f of files) {
      if (!READABLE.test(f.name)) { g.miss.push([f.name, I18N.t("bn.idn.ign.format")]); continue; }
      if (seen.has(f.name)) { g.miss.push([f.name, I18N.t("bn.idn.ign.dup")]); continue; }
      seen.add(f.name);
      say(`${f.name}: ${I18N.t("lib.reading")}`);
      try {
        const r = await LIBS.call("add", { file: f }, (/** @type {any} */ m) => say(`${f.name}: ${I18N.t("lib.readN", { n: Number(m.n).toLocaleString(), pct: Math.round(m.read / m.total * 100) })}`));
        g.n++; const i = (r && r.info) || {};
        if (i.noPrec || i.noPeaks || i.broken) g.part.push([f.name, I18N.t("bn.idn.ign.partD", { p: i.noPrec || 0, k: i.noPeaks || 0, b: i.broken || 0 })]);
      } catch (e) { g.miss.push([f.name, e instanceof Error ? e.message : String(e)]); }
    }
    S.ign = g; S.open = false; S.msg = ""; S.fold = false;
    if (!stale()) render(b, sp, stale, camp);
  }
  async function run(/** @type {boolean} */ user, /** @type {{ tolx?: number, adduct?: string }} */ extra = {}) {
    if (!q) return;
    const use = ids(); if (!use.length) { say(I18N.t("bn.idn.noSel")); return; }
    if (use.length > 16) { say(I18N.t("bn.idn.max", { n: 16 })); return; }
    if (user) S.auto = true;
    const cu = S.chrom, my = ++S.seq; S.busy = true; S.wait = null; lockGroups(b);
    // each search has a number; only the latest one writes, so a slow older answer never covers a newer peak list
    let res = null, msg = "";
    try { const fl = camp || q.ei || whole(q) ? undefined : await flagsRequest(q, !!prof.hr), ask = (/** @type {string[] | undefined} */ c) => askMatch(LIBS, q, prof, use, extra, c, fl); res = adapt(await ask(cmpKeys()).catch((/** @type {any} */ e) => { if (!cmpKeys()) throw e; clearCmp(); return ask(undefined); }), q, prof.unit);
      if (res) { Object.assign(res, { hr: !!prof.hr, whole: whole(q), pol: q.pol, tolv: prof.v, unit: prof.unit, tolx: extra.tolx || 0, adduct: extra.adduct || "", step: extra.tolx ? I18N.t("bn.idn.step.noteTol", { v: prof.v * extra.tolx, w: prof.v, unit: prof.unit }) : extra.adduct ? I18N.t("bn.idn.step.noteAdduct", { a: extra.adduct }) : "" }); } }
    catch (e) { msg = e instanceof Error ? e.message : String(e); }
    if (my !== S.seq) return;
    if (res) { S.res = res; S.res.key = key; S.msg = ""; S.pick = 0; S.openG.clear(); if (user) S.fold = res.results.length > 0;
      if (prof.hr && !camp) checksOf(q, true, res).then(() => { if (!stale() && S.res === res) draw(); }); }
    else { S.res = null; S.msg = msg; }                    // a failed latest search leaves no older table on screen
    S.busy = false; S.key = key;
    const next = /** @type {(() => void) | null} */ (S.wait); S.wait = null;
    if (next) return next();                               // a scan was picked while this search ran: its automatic search starts now
    if (S.chrom !== cu && !stale()) return run(false);
    if (!stale()) draw();
  }
  // the purity of the precursor comes from the engine once per spectrum; the chip fills its slot when the answer arrives
  const ck = q ? `${q.f ? idOf(q.f) : ""}|${q.f && q.f.k}|${q.prec}|${q.rt}` : "";
  if (CHK.key !== ck) { CHK.key = ck; clearMuted(); clearCmp(); CHK.pur = ""; CHK.iso = null; CHK.items = []; CHK.gen++; }
  if (q && !q.ei && !camp && !CHK.pur) askChecks(q, prof.hr).then(c => { if (CHK.key !== ck) return; CHK.pur = purityHtml(c); const sl = b.querySelector("#idn-pur-slot"); if (sl && !stale()) sl.innerHTML = CHK.pur; });
  draw();
  // the table follows the cell: a new spectrum is searched again by itself once the user has asked for a search (the old table stays until the new one arrives)
  // the newest render owns the queue: when the busy search ends it searches its scan, or only redraws; an obsolete render does nothing
  const again = () => { if (!stale()) (key !== S.key ? run(false) : Promise.resolve()).then(() => { if (!stale() && b.querySelector("#idn-res")?.getAttribute("aria-busy") === "true") draw(); }); };
  if (q && S.auto) { if (S.busy) S.wait = again; else if (key !== S.key) run(false); }
  S.libs = async () => { let l = null; try { l = (await LIBS.call("list")).libs || []; } catch (e) { return; } if (!stale()) { libs = l; draw(); } };
}
/** The tab for a feature of a campaign (opened from the Bench 2b): its MS2 is the query and «Assign» saves into the campaign. `rev` is the review of the feature, `camp` the campaign (ident-campagna.js). */
const renderFeature = (/** @type {HTMLElement} */ b, /** @type {any} */ rev, /** @type {any} */ camp, /** @type {() => boolean} */ stale) => render(b, featureSpectrum(rev), stale, camp);
/** @type {any} */ (window).IDP = { render, renderFeature };
