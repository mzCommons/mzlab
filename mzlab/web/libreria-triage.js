// @ts-check
// Search, filters and row decisions of «Identify all the MS2» (libreria-finestra.js, LIB-ALL-TRIAGE). The filters only choose which rows are listed. A decision is
// always the analyst's (a key or a button on one row) and goes to the session ledger the «Assign» button writes to; levels, scores and order never change.
import { sessionLedger } from "./libreria-registro.js";
import { UNNAMED, cleanName } from "./libreria-tutti-riga.js";

const W_ = /** @type {any} */ (window);
const t = (/** @type {string} */ k, /** @type {any} */ a) => W_.I18N.t(k, a);
/** The decisions: key, ledger status, sign and texts. */
const MARKS = [
  { key: "a", status: "assigned", sign: "✓", tip: () => t("lw.tri.accept"), word: () => t("lw.tri.accept.state"), only: (/** @type {number} */ n) => t("lw.tri.accept.only", { n }) },
  { key: "x", status: "rejected", sign: "✕", tip: () => t("lw.tri.reject"), word: () => t("lw.tri.reject.state"), only: (/** @type {number} */ n) => t("lw.tri.reject.only", { n }) },
  { key: "s", status: "provisional", sign: "?", tip: () => t("lw.tri.review"), word: () => t("lw.tri.review.state"), only: (/** @type {number} */ n) => t("lw.tri.review.only", { n }) },
];
/** Decisions of a file, kept while the page is open: scan + library entry -> status. A new search that proposes another entry starts undecided.
 * @type {WeakMap<object, Map<string, string>>} */
const DONE = new WeakMap();

const refOf = (/** @type {any} */ b) => String(b.accession || b.ik || b.name || "");
const canMark = (/** @type {any} */ g) => !!(g.best && g.best.lib && refOf(g.best));
const keyOf = (/** @type {any} */ g) => JSON.stringify([g.best.key, g.best.lib, refOf(g.best)]);
const number = (/** @type {string} */ s) => { const v = parseFloat(String(s).replace(",", ".")); return Number.isFinite(v) ? v : null; };

/** Whether the row passes the filters `F` {q, ent, peaks, lib, named, only}; `status` is its decision. Pure. */
export function passes(/** @type {any} */ g, /** @type {any} */ F, /** @type {string | undefined} */ status) {
  const b = g.best, q = String(F.q || "").trim().toLowerCase(), ent = number(F.ent), peaks = number(F.peaks);
  if (q && ![b.name, b.formula, b.ik, g.prec.toFixed(4)].some(x => String(x ?? "").toLowerCase().includes(q))) return false;
  if (ent != null && !(b.ent >= ent)) return false;
  if (peaks != null && !(b.shared >= peaks)) return false;
  if (F.lib && b.lib !== F.lib) return false;
  if (F.named && UNNAMED.test(cleanName(b.name))) return false;
  return !F.only || status === F.only;
}

/** The ledger event of a decision on the best candidate of a row, with the scores and the thresholds it was taken on. */
function record(/** @type {any} */ f, /** @type {any} */ x, /** @type {string} */ next, /** @type {number} */ pol, /** @type {any} */ params) {
  const g = x.g, b = g.best;
  return {
    status: next, mode: "identity", file: (f.file && f.file.name) || (typeof f.file === "string" ? f.file.split("#")[0] : f.label) || null, scan: b.key, rtMin: b.rt ?? g.rt, precursorMz: b.prec ?? g.prec, polarity: pol,
    library: b.lib, accession: b.accession ?? null, name: b.name ?? null, formula: b.formula ?? null, adduct: b.type ?? null, inchiKey: b.ik ?? null, smiles: b.smiles ?? null, entropy: b.ent ?? null, cosine: b.cos ?? null, shared: b.shared ?? null,
    evidenceScope: b.scope ?? null, proposedLevel: x.v.proposed || null, checks: x.v.gates ?? null, massError: b.dprec ?? null, massErrorUnit: b.dprec == null ? null : "ppm", tolerancePpm: params.ppm, fragmentDa: params.frag, thresholds: W_.LIVELLI?.thresholds?.() ?? null,
  };
}

/** The bar over the table: search, filters, count, one counter per decision and (docked) the buttons for the selected row. */
const barHtml = (/** @type {string[]} */ libs) => h`<div id="li-tri" class="lw-tools" role="group" aria-label="${t("lw.tri.bar")}"><input type="search" id="li-q" placeholder="${t("lw.tri.search")}" aria-label="${t("lw.tri.search")}">
  <label title="${t("lw.tri.entTip")}">${t("lib.col.entropy")} ≥ <input data-tri="ent" inputmode="decimal"></label><label title="${t("lw.tri.peaksTip")}">${t("lib.col.peaks")} ≥ <input data-tri="peaks" inputmode="numeric"></label>
  <select data-tri="lib" aria-label="${t("lib.col.library")}" title="${t("lw.tri.libTip")}"><option value="">${t("lw.tri.allLibs")}</option>${raw(libs.map(l => h`<option value="${l}">${l}</option>`).join(""))}</select>
  <label title="${t("lw.tri.namedTip")}"><input type="checkbox" data-tri="named"> ${t("lw.tri.named")}</label><button type="button" id="li-reset">${t("lw.tri.reset")}</button><output id="li-n"></output>
  <span class="lw-tri" role="group" aria-label="${t("lw.tri.counts")}">${raw(MARKS.map(m => h`<button type="button" data-only="${m.status}"><span aria-hidden="true">${m.sign}</span> <b></b></button>`).join(""))}</span>
  <span class="lw-tri lw-act" role="group" aria-label="${t("lw.tri.act")}">${raw(MARKS.map(m => h`<button type="button" data-act="${m.status}" title="${m.tip()}" aria-label="${m.tip()}">${m.sign}</button>`).join(""))}</span></div>`;

/** The search state of one run of the window. `redraw` draws the table again; `d` is the window. */
export function triage(/** @type {HTMLElement} */ d, /** @type {any} */ f, /** @type {any[]} */ groups, /** @type {number} */ pol, /** @type {any} */ params, /** @type {() => void} */ redraw) {
  const done = DONE.get(f) || new Map(); DONE.set(f, done);
  const none = () => ({ q: "", ent: "", peaks: "", lib: "", named: false, only: "" });
  let F = /** @type {any} */ (none()), shown = [0, 0];
  const $ = (/** @type {string} */ s) => /** @type {any} */ (d.querySelector(s));
  const statusOf = (/** @type {any} */ g) => (canMark(g) ? done.get(keyOf(g)) : undefined);
  const count = (/** @type {string} */ s) => groups.reduce((n, g) => n + (statusOf(g) === s ? 1 : 0), 0);
  const word = (/** @type {string | undefined} */ s) => { const m = MARKS.find(x => x.status === s); return m ? m.word() : ""; };
  const libs = [...new Set(groups.map(g => g.best && g.best.lib).filter(Boolean))].sort();

  /** Sets, changes or (the same mark again) clears the decision of a row, and appends it to the ledger. */
  function mark(/** @type {any} */ x, /** @type {string} */ status) {
    const g = x.g, b = g.best; if (!canMark(g)) return;
    const k = keyOf(g), next = done.get(k) === status ? "cleared" : status;
    sessionLedger.append({ file: f, query: String(b.key), library: b.lib, reference: refOf(b) }, record(f, x, next, pol, params));
    if (next === "cleared") done.delete(k); else done.set(k, next);
  }

  /** The bar over the table: built once per shell of the window, so typing keeps the focus while the table is drawn again. */
  function bar() {
    if (!$("#li-tri")) {
      $("#li-body").insertAdjacentHTML("beforebegin", barHtml(libs));
      const box = $("#li-tri"); $("#li-q").value = F.q;
      box.querySelectorAll("[data-tri]").forEach((/** @type {HTMLInputElement} */ e) => {
        const k = String(e.dataset.tri); if (e.type === "checkbox") e.checked = F[k]; else e.value = F[k];
        e.oninput = () => { F[k] = e.type === "checkbox" ? e.checked : e.value; redraw(); };
      });
      $("#li-q").oninput = (/** @type {Event} */ e) => { F.q = /** @type {HTMLInputElement} */ (e.target).value; redraw(); };
      $("#li-reset").onclick = () => { F = none(); box.remove(); redraw(); $("#li-q").focus(); };
      box.querySelectorAll("[data-only]").forEach((/** @type {HTMLElement} */ e) => e.onclick = () => { F.only = F.only === e.dataset.only ? "" : e.dataset.only; redraw(); });
    }
    $("#li-n").textContent = t("lw.tri.shown", { n: shown[0], total: shown[1] });
    for (const m of MARKS) {
      const e = $(`#li-tri [data-only="${m.status}"]`), n = count(m.status), tip = m.only(n);
      e.querySelector("b").textContent = String(n); e.title = tip; e.setAttribute("aria-label", tip); e.setAttribute("aria-pressed", String(F.only === m.status));
    }
    const acc = $("#li-xlsx-ok"), n = count("assigned");
    if (acc) { acc.setAttribute("aria-disabled", String(!n)); acc.title = n ? "" : t("lw.tri.noneAccepted"); }
  }

  /** The decision cell of a row: three toggles (out of the tab order: the row itself takes A, X and S). */
  function cell(/** @type {any} */ x) {
    if (!canMark(x.g)) return h`<td class="lw-dec"></td>`;
    const st = statusOf(x.g), name = cleanName(x.g.best.name) || x.g.prec.toFixed(4);
    return h`<td class="lw-dec" data-dec="${st || ""}"><span class="lw-tri" role="group" aria-label="${t("lw.tri.of", { name })}">${raw(MARKS.map(m => h`<button type="button" tabindex="-1" data-mark="${m.status}" aria-pressed="${st === m.status}" title="${m.tip()}" aria-label="${m.tip()}">${m.sign}</button>`).join(""))}</span></td>`;
  }

  /** Clicks and keys of the drawn table; `vis` are its rows, `docked` whether a click selects instead of opening. */
  function bind(/** @type {HTMLElement} */ box, /** @type {any[]} */ vis, /** @type {() => boolean} */ docked) {
    const rowOf = (/** @type {EventTarget | null} */ e) => /** @type {HTMLElement | null} */ (e instanceof Element ? e.closest("tr.row") : null);
    const set = (/** @type {HTMLElement} */ tr, /** @type {string} */ status) => {
      const x = vis[Number(tr.dataset.i)], old = tr.querySelector("td.lw-dec"), rows = [...box.querySelectorAll("tr.row")], at = rows.indexOf(tr); if (!x || !old) return;
      mark(x, status);
      if (F.only) { redraw(); const all = d.querySelectorAll("#li-list tr.row"), n = /** @type {HTMLElement | undefined} */ (all[Math.min(at, all.length - 1)]); if (n) n.focus(); else $("#li-q").focus(); return; }
      old.outerHTML = cell(x); bar(); tr.focus();
    };
    box.addEventListener("click", e => {
      const b = /** @type {HTMLElement | null} */ (e.target instanceof Element ? e.target.closest("[data-mark]") : null), tr = rowOf(e.target);
      if (b && tr) { e.stopPropagation(); set(tr, String(b.dataset.mark)); }
    }, true);
    box.addEventListener("keydown", e => {
      const tr = rowOf(e.target); if (!tr || e.ctrlKey || e.metaKey || e.altKey) return;
      const m = MARKS.find(x => x.key === (e.key || "").toLowerCase());
      if (m) { e.preventDefault(); e.stopPropagation(); if (!e.repeat) set(tr, m.status); return; }
      if (docked() || (e.key !== "ArrowDown" && e.key !== "ArrowUp")) return;      // over the page a row is opened with Enter: the arrows only move, or a review could not go down the list
      e.preventDefault(); e.stopPropagation();
      const n = /** @type {HTMLElement | null} */ (e.key === "ArrowDown" ? tr.nextElementSibling : tr.previousElementSibling); if (n) n.focus();
    }, true);
    d.querySelectorAll("#li-tri [data-act]").forEach(e => { const b = /** @type {HTMLElement} */ (e); b.onclick = () => { const tr = /** @type {HTMLElement | null} */ (box.querySelector("tr.row.sel")); if (tr) set(tr, String(b.dataset.act)); else W_.toast(t("lw.tri.pick")); }; });
  }

  return {
    bar, cell, bind, statusOf,
    word: (/** @type {any} */ g) => word(statusOf(g)),
    /** The rows that pass, with the count shown in the bar. */
    filter: (/** @type {any[]} */ rows) => { const out = rows.filter(x => passes(x.g, F, statusOf(x.g))); shown = [out.length, rows.length]; return out; },
    filtered: () => shown[0] !== shown[1],
    head: () => h`<th scope="col" class="lw-dec"><span title="${t("lw.tri.colTip")}">${t("lw.tri.col")}</span></th>`,
  };
}
