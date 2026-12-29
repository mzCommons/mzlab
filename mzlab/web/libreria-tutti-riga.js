// @ts-check
// The table of «Identify all the MS2» (libreria-finestra.js): sort helpers, the row, the header and the fold of one compound across RT (LIB-ALL-GROUP).
import { measuredText } from "./libreria-misurato.js";
const W_ = /** @type {any} */ (window);
const t = (/** @type {string} */ k, /** @type {any} */ a) => W_.I18N.t(k, a);
const EHt = (/** @type {unknown} */ s) => EH(s == null ? "" : s);
const LV = () => W_.LIVELLI;
export const thSort = (/** @type {string} */ key, /** @type {string} */ label, /** @type {any} */ so, /** @type {string} */ cls = "") => {
  const on = so.key === key, dir = on ? (so.dir < 0 ? "descending" : "ascending") : "none";
  return `<th scope="col" class="${cls}" aria-sort="${dir}"><button type="button" data-sort="${key}" title="${EHt(t("lw.sort", { col: label.replace(/<[^>]+>/g, "") }))}">${label}<span aria-hidden="true">${on ? (so.dir < 0 ? "▾" : "▴") : ""}</span></button></th>`;
};
export const cmp = (/** @type {any} */ a, /** @type {any} */ b) => (typeof a === "string" || typeof b === "string" ? String(a ?? "").localeCompare(String(b ?? "")) : (a ?? -Infinity) - (b ?? -Infinity));
export const phys = (/** @type {any} */ f) => (f && f.file ? f.file.split("#")[0] : "");
export const lvCell = (/** @type {any} */ res) => { const lv = LV().shown(res); return !lv ? `<span title="${EHt(res.decisive)}">–</span>` : `<span class="lvb ${LV().cls(lv)}" title="${EHt(LV().sentence(lv) + " · " + res.decisive)}">${EHt(LV().tag(lv))}</span>`; };
/** A library name without the adduct some sources append («… M+H», «… [M-H]-»): the adduct has its own field. */
export const cleanName = (/** @type {string | undefined} */ n) => String(n || "").replace(/\s+\[?M[+-][A-Za-z0-9]*\]?[+-]?\s*$/, "").trim();
/** Library records with no real name («unknown», «NA», empty): shown only with «Show all». */ export const UNNAMED = /^(?:unknown\b.*|n\/?a|null|)$/i;
/** The value a column sorts on. */ export const valOf = (/** @type {any} */ x, /** @type {string} */ k) => (k === "rt" ? x.g.rt : k === "prec" ? x.g.prec : k === "name" ? x.g.best.name || "" : k === "ent" ? x.g.best.ent : k === "cos" ? x.g.best.cos : k === "shared" ? x.g.best.shared : k === "int" ? x.int : k === "dprec" ? Math.abs(x.g.best.dprec) : k === "n" ? x.g.n : LV().rank(LV().shown(x.v)));
/** One row of the «Identify all the MS2» table: the MS1 cell has a bar as long as its share of the largest intensity shown. */
export function allRow(/** @type {any} */ x, /** @type {number} */ i, /** @type {number} */ sel, /** @type {number} */ top, /** @type {boolean} */ hasK, /** @type {boolean} */ dock, dec = "") {
  const b = x.g.best, smi = String(b.smiles || ""), f2 = (/** @type {number | null} */ v) => (v != null ? v.toFixed(2) : "");
  const st = smi ? h`<td class="st"><button type="button" class="lw-th" data-smi="${smi}" aria-label="${t("lw.th.aria", { name: b.name || "" })}"><span aria-hidden="true">…</span></button></td>` : h`<td class="st">–</td>`;
  const sub = h`<span class="lw-sub">${raw([b.formula ? fmtFormula(b.formula) : "", EHt(b.type || ""), EHt(b.lib || "")].filter(Boolean).join(", "))}</span>`;
  const w = x.int != null && top > 0 ? Math.max(2, Math.round(100 * x.int / top)) : 0;
  const fd = x.fold, badge = fd && fd.n > 1 && !fd.follow ? h`<button type="button" class="lw-fold" data-fold="${fd.key}" aria-expanded="${fd.open}" title="${t("lw.fold.tip", { n: fd.n, rts: fd.rts })}">×${fd.n}</button>` : "";
  const ms1 = x.int != null ? h`<td class="num lw-int" style="--w:${w}%">${W_.LIBALL.fInt(x.int)}</td>` : h`<td class="num">–</td>`;
  return h`<tr class="row${i === sel ? " sel" : ""}${fd && fd.follow ? " lw-fw" : ""}" tabindex="0" data-i="${i}" title="${raw(t(dock ? "lib.all.dockRow" : "lib.all.openBest"))}"><td class="num">${x.g.rt.toFixed(2)}</td><td class="num">${x.g.prec.toFixed(4)}</td>${raw(st)}<td class="nm" title="${b.ik || ""}">${cleanName(b.name)}${raw(badge)}${raw(sub)}</td><td class="num" title="${measuredText(b)}">${f2(b.ent)}</td><td class="num" title="${measuredText(b)}">${f2(b.cos)}</td><td class="num">${b.shared != null ? b.shared : ""}</td>${raw(ms1)}<td class="num">${b.dprec != null ? b.dprec.toFixed(1) : ""}</td><td title="${t("lib.all.lvTip", { why: x.v.decisive || "", n: x.g.n })}">${raw(lvCell(x.v))}</td>${raw(hasK ? h`<td class="bg" title="${x.k || ""}">${x.kc || ""}</td>` : "")}${raw(dec)}</tr>`;
}
export const allHead = (/** @type {any} */ so, /** @type {boolean} */ hasK) => thSort("rt", "RT", so, "num") + thSort("prec", "<i>m/z</i>", so, "num") + h`<th scope="col">${raw(t("lw.col.struct"))}</th>` + thSort("name", t("lib.col.name"), so) + thSort("ent", t("lib.col.entropy"), so, "num") + thSort("cos", t("lib.col.cosine"), so, "num") + thSort("shared", t("lib.col.peaks"), so, "num")
  + thSort("int", `<span title="${EHt(t("lib.all.ms1Tip"))}">${t("lib.col.ms1")}</span>`, so, "num") + thSort("dprec", t("lw.col.dppm"), so, "num") + thSort("lv", t("lw.col.level"), so) + (hasK ? h`<th scope="col">${raw(t("lib.all.contaminant"))}</th>` : "");
/** One compound, whatever its retention time (LIB-ALL-GROUP), like LIVELLI.same: the first InChIKey block, else the name without adduct and case (joining the group of that name that has a key). A row with neither stays alone. */
const nameOf = (/** @type {any} */ b) => { const n = cleanName(b.name).toLowerCase().replace(/[^a-z0-9]+/g, ""); return UNNAMED.test(n) ? "" : n; };
const ik14 = (/** @type {any} */ b) => String(b.ik || "").slice(0, 14).toUpperCase();
/** Folds the sorted rows of one compound into one: the first of them (in the sort order) heads the group and carries `fold` {n, rts, open}; the others follow it (`fold.follow`) and are listed only while the group is open (`open` holds the keys). */
export function foldRows(/** @type {any[]} */ rows, /** @type {Set<string>} */ open) {
  /** @type {Map<string, string>} */ const byName = new Map();
  for (const x of rows) { const k = ik14(x.g.best), n = nameOf(x.g.best); if (k && n && !byName.has(n)) byName.set(n, "k" + k); }
  const keyOf = (/** @type {any} */ x) => { const k = ik14(x.g.best), n = nameOf(x.g.best); return k ? "k" + k : n ? byName.get(n) || "n" + n : ""; };
  /** @type {Map<string, any[]>} */ const by = new Map();
  for (const x of rows) { const k = keyOf(x); if (k) { if (!by.has(k)) by.set(k, []); /** @type {any[]} */ (by.get(k)).push(x); } }
  /** @type {any[]} */ const out = [];
  for (const x of rows) {
    const k = keyOf(x), m = k ? by.get(k) || [] : [];
    if (m.length < 2) { out.push(x); continue; }
    if (m[0] !== x) continue;
    const on = open.has(k), rts = m.map(y => y.g.rt.toFixed(2)).join(", ");
    x.fold = { key: k, n: m.length, rts, open: on, follow: false }; out.push(x);
    if (on) for (const y of m.slice(1)) { y.fold = { key: k, n: m.length, rts, open: on, follow: true }; out.push(y); }
  }
  return out;
}
