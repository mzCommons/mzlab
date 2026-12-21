// @ts-strict
// @ts-noany
// The rows of the feature table of the page as markers on the RT x m/z map (module, loaded the first time the switch «features» is turned on).
// One marker per row that is detected or gap-filled in the file shown; only the rows inside the view are drawn, up to a cap, and the map says how many are hidden.
// With the class columns of table.kinetic_class the shape says the trend against time 0; the filters of «Options» narrow what is drawn (the one for known background ions is the chip of the table: the markers are its rows).
// The table is read through window.FEATMAP (published by TP_Mine/js/37_feature_table.js); nothing is computed here: rows, states and RT edges come from the engine.
/**
 * @typedef {{ id: number, mz: number, rt: number, lo: number | null, hi: number | null, states: string[], cls?: string, grp?: number | null }} FeatRow
 * @typedef {{ names: string[], roles?: string[] | null, kin?: { ref: string } | null, groups?: boolean, bg?: { ready: boolean } | null, rows: () => FeatRow[], open: (id: number) => boolean, openId: () => number | null, alive: () => boolean }} FeatBridge
 * @typedef {{ row: FeatRow, x: number, y: number, filled: boolean, k: string, s: string }} FeatDot
 */
/** @param {string} k @param {Record<string, any>} [o] */
const T = (k, o) => I18N.t(k, o);
const CAP = 1500;                                       // markers drawn at most (the rest is counted, never silently dropped)
const HIT = 9;                                          // px around a marker that count as a click on it
/** @type {Set<any>} */ const panels = new Set();
const base = (/** @type {string} */ s) => String(s || "").replace(/\.(mzml|mzidx|raw|d|wiff2?)$/i, "").toLowerCase();
/** the marker of a class against time 0 (table.kinetic_class): up = more than the reference, down = less, bg = background, plain = no class */
const KIND = /** @type {Record<string, string>} */ ({ rising: "up", bell: "up", decreasing: "down", background: "bg" });
/** the filters of the options (remembered): absent at time 0, hide background, in a blank, in the dark control */
const FILTERS = ["t0", "bg", "kbg", "blank", "dark"];
/** the shapes of the RT groups, in turn (none of them is a shape of a class) */
const GSHAPE = ["square", "circle", "cross"];
const flt = () => /** @type {Record<string, boolean>} */ (MAPPA.prefs.featF || {});
const bridge = () => /** @type {FeatBridge | null} */ ((/** @type {any} */ (window)).FEATMAP && FEATMAP.alive() ? FEATMAP : null);

/** the column of the table that is the file of the map, or -1 */
function column(/** @type {FeatBridge} */ b, /** @type {any} */ p) {
  const f = p._a && p._a.f; if (!f) return -1;
  const want = base(f.label || f.name); return b.names.findIndex(n => base(n) === want);
}
/** the columns of a role (t0, blank, dark) from the sample list of the table; empty without one */
const roleCols = (/** @type {FeatBridge} */ b, /** @type {string} */ k) => (b.roles || []).flatMap((r, i) => (r === k ? [i] : []));
const seen = (/** @type {FeatRow} */ r, /** @type {number[]} */ cols) => cols.some(i => r.states[i] === "detected");
/** the label, tooltip and «cannot act» reason of each filter */
const FK = /** @type {Record<string, string[]>} */ ({ t0: ["mappa.feat.f.t0", "mappa.feat.f.t0.title", "mappa.feat.f.not0"], bg: ["mappa.feat.f.bg", "mappa.feat.f.bg.title", "mappa.feat.f.noclass"],
  kbg: ["mappa.feat.f.kbg", "mappa.feat.f.kbg.title", "mappa.feat.f.nokbg"], blank: ["mappa.feat.f.blank", "mappa.feat.f.blank.title", "mappa.feat.f.noblank"], dark: ["mappa.feat.f.dark", "mappa.feat.f.dark.title", "mappa.feat.f.nodark"] });
/** what each filter can act on now: the reason it cannot, or "" */
function why(/** @type {FeatBridge} */ b, /** @type {string} */ f) {
  return (f === "bg" ? b.kin : f === "kbg" ? b.bg && b.bg.ready : roleCols(b, f).length) ? "" : T(FK[f][2]);
}
/** the rows present in the file and inside the view, with their pixels; cached until the view, the file, the filters or the table change */
function visible(/** @type {any} */ p) {
  const b = bridge(), a = p._a, s = MAPPA.st(p); if (!b || !a) return null;
  const F = flt(), on = FILTERS.filter(f => f !== "kbg" && F[f] && !why(b, f)), t0 = roleCols(b, "t0"), bl = roleCols(b, "blank"), dk = roleCols(b, "dark");
  const j = column(b, p), rows = b.rows(), key = [j, a.x0, a.x1, a.y0, a.y1, a.W, a.H, on.join(), !!b.kin, !!b.groups].join("|");
  if (s.fmc && s.fmc.key === key && s.fmc.rows === rows) return s.fmc;
  /** @type {FeatDot[]} */ const dots = []; let hidden = 0;
  if (j >= 0) for (const r of rows) {
    const st = r.states[j]; if (st !== "detected" && st !== "filled") continue;
    if (r.rt < a.x0 || r.rt > a.x1 || r.mz < a.y0 || r.mz > a.y1) continue;
    const k = (b.kin && KIND[r.cls || ""]) || "plain";
    if ((on.includes("bg") && k === "bg") || (on.includes("t0") && seen(r, t0)) || (on.includes("blank") && !seen(r, bl)) || (on.includes("dark") && !seen(r, dk))) continue;
    if (dots.length >= CAP) { hidden++; continue; }
    // the rows of one RT group (features.companions) share a shape, in turn; the colour stays the class
    dots.push({ row: r, x: a.X(r.rt), y: a.Y(r.mz), filled: st === "filled", k, s: b.groups && r.grp != null ? GSHAPE[(r.grp - 1) % GSHAPE.length] : k });
  }
  return (s.fmc = { key, rows, dots, hidden, j, kin: !!b.kin, ref: b.kin ? b.kin.ref : "" });
}
/** the outline of a marker: diamond without a class, triangle up / down by the class, a small dot for background */
function path(/** @type {CanvasRenderingContext2D} */ g, /** @type {number} */ x, /** @type {number} */ y, /** @type {string} */ k, /** @type {number} */ r) {
  g.beginPath();
  if (k === "up") { g.moveTo(x, y - r * 1.15); g.lineTo(x + r, y + r * .75); g.lineTo(x - r, y + r * .75); }
  else if (k === "down") { g.moveTo(x, y + r * 1.15); g.lineTo(x + r, y - r * .75); g.lineTo(x - r, y - r * .75); }
  else if (k === "bg") g.arc(x, y, r * .45, 0, 2 * Math.PI);
  else if (k === "square") g.rect(x - r * .8, y - r * .8, r * 1.6, r * 1.6);
  else if (k === "circle") g.arc(x, y, r * .9, 0, 2 * Math.PI);
  else if (k === "cross") { const w = r * .35; g.moveTo(x - w, y - r); g.lineTo(x + w, y - r); g.lineTo(x + w, y - w); g.lineTo(x + r, y - w); g.lineTo(x + r, y + w); g.lineTo(x + w, y + w); g.lineTo(x + w, y + r); g.lineTo(x - w, y + r); g.lineTo(x - w, y + w); g.lineTo(x - r, y + w); g.lineTo(x - r, y - w); g.lineTo(x - w, y - w); }
  else { g.moveTo(x, y - r); g.lineTo(x + r, y); g.lineTo(x, y + r); g.lineTo(x - r, y); }
  g.closePath();
}
/** solid = detected, dashed = gap-filled; the shape carries the class and the colours of the difference map (orange more, blue less) repeat it: never colour alone.
 * A light halo under the line keeps it readable on viridis and on the difference map */
function mark(/** @type {CanvasRenderingContext2D} */ g, /** @type {FeatDot} */ d, /** @type {boolean} */ on) {
  const r = on ? 6.5 : 4.5; path(g, d.x, d.y, d.s, r);
  g.setLineDash([]); g.lineWidth = on ? 4.4 : 3.2; g.strokeStyle = css("--panel"); g.stroke();
  const col = on ? css("--accent") : d.k === "up" ? css("--diff-pos") : d.k === "down" ? css("--diff-neg") : d.k === "bg" ? css("--muted") : css("--ink");
  g.setLineDash(d.filled ? [2.5, 2] : []); g.lineWidth = on ? 2.4 : d.k === "plain" ? 1.4 : 1.8; g.strokeStyle = col; g.stroke(); g.setLineDash([]);
}
export function overlay(/** @type {any} */ p, /** @type {CanvasRenderingContext2D} */ g) {
  panels.add(p); const v = visible(p), s = MAPPA.st(p); if (!v) { s.fmn = ""; s.fml = ""; return; }
  const sel = bridge()?.openId();
  g.save(); for (const d of v.dots) mark(g, d, d.row.id === sel); g.restore();
  const txt = v.j < 0 ? T("mappa.feat.nofile") : v.hidden ? T("mappa.feat.cap", { n: v.dots.length, h: v.hidden }) : T("mappa.feat.n", { n: v.dots.length });
  // the legend of the classes: the reference and the rule in one line (the sample list names time 0; without it the engine read it from the file names)
  const grp = v.dots.some((/** @type {FeatDot} */ d) => d.s !== d.k) ? T("mappa.feat.legend.grp") : "";
  const leg = [v.kin ? (v.ref ? T("mappa.feat.legend", { ref: v.ref }) : T("mappa.feat.legend.names")) : "", grp].filter(Boolean).join("; ");
  g.save(); g.font = fpx(11); g.textAlign = "left"; g.fillStyle = css("--ink"); g.strokeStyle = css("--panel"); g.lineWidth = 3;
  [txt, leg].forEach((t, i) => { if (!t) return; const x = p._a.W - 8 - g.measureText(t).width, y = 14 + 14 * i; g.strokeText(t, x, y); g.fillText(t, x, y); }); g.restore();
  s.fmn = txt; s.fml = leg;
}
/** the filters in «Options» of the map, and the offer to compute the classes when the table has none; a filter that cannot act is grey with the reason in its tooltip */
export function controls(/** @type {any} */ p, /** @type {HTMLElement} */ slot) {
  const b = bridge(); panels.add(p); MAPPA.st(p).fslot = slot; if (!b) { slot.textContent = ""; return; }
  const F = flt(), esc = (/** @type {string} */ t) => t.replace(/[&<>"]/g, c => /** @type {any} */ ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);
  // «in the blank» and «in the dark control» only when the sample list holds such files
  const box = (/** @type {string} */ f) => { const w = why(b, f); return (f === "blank" || f === "dark") && w ? "" : `<label class="muted" title="${esc(w || T(FK[f][1]))}"><input type="checkbox" data-mzff="${f}"${(f === "kbg" ? F.kbg !== false : F[f]) && !w ? " checked" : ""}${w ? " disabled" : ""}> ${esc(T(FK[f][0]))}</label>`; };
  const ft = MAPPA.st(p).ft, can = !!(ft && ft.F && !ft.busy), kin = b.kin ? "" : `<button type="button" data-mzff="kin"${can ? "" : " disabled"} title="${esc(can ? T("mappa.feat.kin.title") : T("mappa.feat.kin.need"))}">${T("mappa.feat.kin")}</button>`;
  slot.innerHTML = h`<span class="mzff" style="display:flex;flex-wrap:wrap;gap:4px 14px;align-items:center" role="group" aria-label="${T("mappa.feat.f.grp")}">${raw(FILTERS.map(box).join("") + kin)}</span>`;   // every piece is a lang/ text or esc()aped
  slot.querySelectorAll("input[data-mzff]").forEach(i => i.addEventListener("change", () => {
    const e = /** @type {HTMLInputElement} */ (i); MAPPA.prefs.featF = { ...flt(), [/** @type {string} */ (e.dataset.mzff)]: e.checked }; MAPPA.prefSave(); MAPPA.st(p).fmc = null; MAPPA.redraw(p);
    if (e.dataset.mzff === "kbg") dispatchEvent(new Event("featmap:kbg"));      // the table draws its rows again (37_feature_bg.js)
  }));
  const k = slot.querySelector('[data-mzff="kin"]'); if (k) k.addEventListener("click", () => import("./mappa-tabella-run.js").then(m => m.trends(p), console.error));
}
/** the marker under (px, py), or null */
export function hit(/** @type {any} */ p, /** @type {number} */ px, /** @type {number} */ py) {
  const v = visible(p); if (!v) return null; let best = null, bd = HIT * HIT + 1;
  for (const d of v.dots) { const q = (d.x - px) ** 2 + (d.y - py) ** 2; if (q < bd) { bd = q; best = d.row; } }
  return best;
}
/** a click on a marker: the row is chosen in the table and «How it is extracted» opens on it */
export async function click(/** @type {any} */ p, /** @type {number} */ px, /** @type {number} */ py) {
  const r = hit(p, px, py), b = bridge(); if (!r || !b) return false;
  b.open(r.id); await explainRow(p, r); return true;
}
async function explainRow(/** @type {any} */ p, /** @type {FeatRow} */ r) {
  if (!window.MAPEX) { try { window.MAPEX = await import("./mappa-estrai.js"); } catch (e) { console.error(e); nearMsg(T("mapex.err")); return; } }
  MAPEX.startAt(p, { rt: r.rt, mz: r.mz, w: r.lo != null && r.hi != null ? r.hi - r.lo : 0 });
}
/** a row chosen in the table: every map with markers on centres on it */
function chosen(/** @type {number} */ id) {
  const b = bridge(), r = b && b.rows().find(x => x.id === id); if (!r) return;
  for (const p of panels) { if (!p.el || !p.el.isConnected) { panels.delete(p); continue; } if (MAPPA.prefs.feat && p._a && p._a.map) MAPPA.follow(p, r, true); }
}
/** the table changed (new rows, new filters): the markers are drawn again */
function changed() { for (const p of panels) { if (!p.el || !p.el.isConnected) { panels.delete(p); continue; } const s = MAPPA.st(p); s.fmc = null; if (s.fslot && s.fslot.isConnected) controls(p, s.fslot); MAPPA.redraw(p); } }
/** the marker filters in «Options» of every map (called by mappa.js once the table of the page is there, and after the controls are drawn again) */
export function slots() { for (const q of E.panels) { const sl = q.type === "map" && q.el && q.el.querySelector('[data-mzslot="feat"]'); if (sl) controls(q, sl); } }
addEventListener("featmap", changed);
addEventListener("featmap:open", (/** @type {any} */ e) => chosen(e.detail));
