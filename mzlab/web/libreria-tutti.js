// @ts-check
// Helpers of «Identify all the MS2» (libreria-finestra.js), loaded with it: the precursor MS1 intensities, the Excel sheets and the window
// beside the chromatogram (owner's choice, 11 Dec 2026). Docked: the same window, shown without a backdrop as a column at the right
// of the Data view, so the panels stay in view and usable; one click brings back the window over the page. The choice is remembered. Docked, a row
// moves the MS2 panel of the DDA trio (and so the chromatogram cursor) to its scan, and the hovered row marks its time on the chromatogram.

import { measuredColumns } from "./libreria-misurato.js";
const W_ = /** @type {any} */ (window);
const t = (/** @type {string} */ k, /** @type {any} */ a) => W_.I18N.t(k, a);
const IC_DOCK = '<svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round" aria-hidden="true"><rect x="1.5" y="2.5" width="13" height="11" rx="1.5"/><path d="M9.5 2.5v11" /><path d="M10.5 4.5h3M10.5 6.5h3M10.5 8.5h3" stroke-width="1.1"/></svg>';
const dockBtn = (/** @type {boolean} */ on) => `<button type="button" id="li-dock" class="lw-ic" aria-pressed="${on}" title="${t(on ? "lib.all.undock" : "lib.all.dock")}" aria-label="${t("lib.all.dockAria")}">${IC_DOCK}</button>`;
/** A query of the run: its peaks stay two arrays of numbers, the [m/z, intensity] pairs are made only for who asks (an export, the window of one scan).
 * @param {any} q @param {ArrayLike<number>} mz @param {ArrayLike<number>} it */
const query = (q, mz, it) => Object.defineProperties(q, { mz: { value: mz }, it: { value: it }, peaks: { get: () => Array.from(mz, (m, j) => [m, it[j]]) } });
/** What stands for the precursor of a scan: its ion; or in a DIA file the whole window, `half` Da on each side of the centre, which is no ion and has no charge.
 * @param {any} f @param {any} dda @param {number} i @param {number} pr */
function precursor(f, dda, i, pr) {
  const isolation = dda.lo && dda.hi ? W_.LIB.isolationQuery(f, dda.lo[i], dda.hi[i], pr) : null;
  if (isolation?.source !== "window_center") return { isolation, prec: pr, half: 0, z: dda.z?.[i] };
  return { isolation, prec: isolation.search_mz, half: (isolation.hi - isolation.lo) / 2, z: null };
}
/** The queries as the worker takes them: the peaks of all in two number arrays (query i owns off[i]..off[i + 1]). A message of millions of small pairs froze the page while it was copied. */
function pack(/** @type {any[]} */ queries) {
  const off = new Uint32Array(queries.length + 1); queries.forEach((q, i) => { off[i + 1] = off[i] + q.mz.length; });
  const mz = new Float64Array(off[queries.length]), it = new Float64Array(mz.length);
  queries.forEach((q, i) => { mz.set(q.mz, off[i]); it.set(q.it, off[i]); });
  return { queries: queries.map(q => ({ ...q })), mz, it, off };      // the arrays of a query are not enumerable: only its small fields go
}
const fInt = (/** @type {number} */ v) => (v >= 1e4 ? v.toExponential(1).replace("e+", "e") : String(Math.round(v)));
/** Precursor MS1 intensity of every MS2 scan of the file (Rust `api/dda_window`, every parent survey scan read: `parents=0`); empty when unknown. */
async function intensities(/** @type {number} */ k2) {
  /** @type {Map<number, number>} */ const m = new Map();
  try {
    const w = await J(`api/dda_window?k=${k2}&r0=-1&r1=1e9&parents=0`);
    for (const g of w.groups || []) g.sid.forEach((/** @type {number} */ s, /** @type {number} */ i) => { if (g.pint[i] != null) m.set(s, g.pint[i]); });
  } catch (_) { /* no intensities: the column shows dashes */ }
  return m;
}
/** The excel sheets of the table; `word` gives the decision of a row, `which` says which rows these are. */
function allXlsx(/** @type {any} */ f, /** @type {any[]} */ rows, /** @type {number} */ total, /** @type {boolean} */ hasK, /** @type {(g: any) => string} */ word, /** @type {string} */ which) {
  const mc = measuredColumns(rows.map(x => x.g.best));
  dlx(t("lib.all.xlsxPrefix") + String(f.label || f.file || "file").replace(/[^\w.-]+/g, "_") + ".xlsx", [
    { name: t("lib.all.sheetCand"), head: ["RT (min)", t("lib.all.precMz"), t("lib.col.name"), t("lst.col.formula"), t("lib.all.bestEntropy"), t("lib.all.ms1Int"), t("lib.all.scans"), t("lv.proposed"), t("lv.decided"), t("lv.evidence"), t("lib.col.adduct"), t("lib.col.library"), "InChIKey", "SMILES", t("lib.col.supports"), t("lib.col.stereo")].concat(hasK ? [t("lib.all.contaminant")] : [], [t("lw.tri.col")], mc.head), rows: rows.map((/** @type {any} */ x) => [+x.g.rt.toFixed(3), +x.g.prec.toFixed(5), x.g.best.name || "", x.g.best.formula || "", x.g.best.ent != null ? +x.g.best.ent.toFixed(3) : "", x.int != null ? x.int : "", x.g.n, x.v.proposed, x.v.decided || "", x.v.lines.concat([x.v.decisive]).join(" | "), x.g.best.type || "", x.g.best.lib || "", x.g.best.ik || "", x.g.best.smiles || "", x.g.best.scope?.supported_resolution || "", x.g.best.scope?.stereochemistry || ""].concat(hasK ? [x.k || ""] : [], [word(x.g)], mc.cells(x.g.best))), widths: [10, 14, 40, 20, 14, 14, 10, 12, 12, 60, 12, 20, 28, 30, 18, 18] },
    { name: t("lib.all.sheetPar"), head: [t("lib.all.parameter"), t("lib.all.value")], rows: [[t("lib.table.file"), f.label || f.file || ""], [t("lib.all.precTol"), `${W_.LIBWIN.winOf(f).ppm} ppm`], [t("lib.all.peakTol"), `${W_.LIBWIN.winOf(f).frag} Da`], [t("lib.all.shown"), t("lib.all.shownVal", { n: rows.length, total })], [t("lib.all.level"), t("lib.all.levelVal")], [t("lw.tri.xlsxFilter"), which]], widths: [28, 70] }], { table: "library-all", file: String(f.label || f.file || "") });
}

/** The «Background» cell of a row (CONT-MS2-TAG, #5927; the three levels of #4996). The MS2 evidence is the engine's: `b.cont` (`libmatch/1` `contaminant`: classes and `level`, from the thresholds sent with the request),
 * then the MS1 mass match of the lists, which alone is «mass only». `k` is the tooltip and the Excel cell; `kc` leaves the scores out (the row has their columns). Nothing is hidden. */
function bg(/** @type {any} */ b, /** @type {string} */ ms1) {
  const cont = b && b.cont;
  if (!cont) { const x = ms1 ? `${ms1} · ${t("lib.all.massOnly")}` : ""; return { k: x, kc: x }; }
  const ent = b.ent ?? 0, ok = cont.level === "spectrum_matches", c = (cont.classes || []).map((/** @type {string} */ x) => x.replace(/_/g, " ")).join(", ");
  const name = c ? t("bn.idn.cont", { cls: c }) : t("bn.idn.contNo"), lv = cont.level === "spectrum_matches" || cont.level === "spectrum_differs";
  return { k: [name, lv ? t(ok ? "bn.idn.contLv.confirmed" : "bn.idn.contLv.differs", { e: ent.toFixed(2), c: (b.cos ?? 0).toFixed(2) }) : "", ms1].filter(Boolean).join(" · "),
    kc: [t("bn.idn.contNo"), lv ? t(ok ? "lib.all.lvMatches" : "lib.all.lvDiffers") : ""].filter(Boolean).join(" · ") };
}

const KEY = "mzlab.libwhat.dock", NARROW = 900;
const CSS = `#libwhat.lw-dock{position:fixed;inset:calc(var(--hh,40px) + 8px) 8px 8px auto;width:var(--lw-dw);min-width:0;min-height:0;max-width:none;height:auto!important;max-height:none;margin:0;z-index:45;resize:none;box-shadow:0 2px 12px rgba(0,0,0,.18)}
#v-data.lw-docked{padding-right:calc(var(--lw-dw) + 16px)}:root{--lw-dw:clamp(380px,40vw,660px)}
#libwhat.lw-dock .lw-main{grid-template-columns:minmax(0,1fr);overflow:auto}#libwhat.lw-dock .lw-tbl{max-height:none}#libwhat.lw-dock #li-list :is(col,th,td):is(:nth-child(3),:nth-child(9)){display:none}
.lw-mark{position:absolute;width:0;border-left:2px solid var(--accent);pointer-events:none;z-index:4;opacity:.8}
@media (max-width:${NARROW - 0.02}px){#li-dock{display:none}}`;

function css() {
  if (document.getElementById("lwdcss")) return;
  const s = document.createElement("style"); s.id = "lwdcss"; s.textContent = CSS; document.head.appendChild(s);
}
const wanted = () => { try { return localStorage.getItem(KEY) === "1"; } catch (_) { return false; } };
const keep = (/** @type {boolean} */ on) => { try { localStorage.setItem(KEY, on ? "1" : "0"); } catch (_) { /* no storage */ } };
const view = () => document.getElementById("v-data");
const is = (/** @type {HTMLDialogElement} */ d) => d.classList.contains("lw-dock") && d.open;

/** The window docked (`on`) or over the page; its content stays as it is. */
function set(/** @type {HTMLDialogElement} */ d, /** @type {boolean} */ on) {
  css(); bind(d);
  if (d.open) d.close();
  d.classList.toggle("lw-dock", on);
  d.toggleAttribute("data-cl-nooutside", on);
  const v = view(); if (v) v.classList.toggle("lw-docked", on);
  if (on) d.show(); else d.showModal();
  keep(on); mark(null, undefined);
}
/** Closed (× or Esc) while docked: the Data view takes its width back. The `close` of a switch arrives once the window is open again. */
function bind(/** @type {HTMLDialogElement} */ d) {
  if (/** @type {any} */ (d)._dock) return;
  /** @type {any} */ (d)._dock = true;
  d.addEventListener("close", () => { if (d.open) return; d.classList.remove("lw-dock"); d.removeAttribute("data-cl-nooutside"); const v = view(); if (v) v.classList.remove("lw-docked"); mark(null, undefined); });
}
/** Opens the window as the user left it (docked only in a window wide enough for both). */
function open(/** @type {HTMLDialogElement} */ d) {
  css(); bind(d);
  if (d.open) return;
  if (wanted() && innerWidth >= NARROW) set(d, true);
  else { d.classList.remove("lw-dock"); d.removeAttribute("data-cl-nooutside"); d.showModal(); }
}

/** The DDA trio of the page: its Full Scan panel, MS2 panel and chromatogram (any of them may be missing). */
/** The physical file behind a file entry (a Full Scan and its MS2 entry share it): the name of the file without the part after the hash sign. */
const phys = (/** @type {number | undefined} */ k) => { const f = k == null ? null : E.files[k]; return f && f.file ? String(f.file).split("#")[0] : "k" + k; };
function trio(/** @type {string | undefined} */ pf) {
  const byId = (/** @type {any} */ id) => E.panels.find((/** @type {any} */ q) => q.id === id && q.el);
  const s1 = E.panels.find((/** @type {any} */ q) => q.type === "spec" && q.duo != null && q.el && (pf == null || phys(q.k) === pf)), s2 = s1 && byId(s1.duo);
  const c = (s1 && byId(s1.link)) || E.panels.find((/** @type {any} */ q) => q.type === "chrom" && q.el && q._a);
  return { s1, s2, c };
}
/** Docked row choice: the MS2 panel shows the scan `sid` and the chromatogram cursor goes to its parent; false without a DDA trio, or when the scan could not be selected. */
async function pick(/** @type {string | number} */ sid, /** @type {string | undefined} */ pf) {
  const { s2 } = trio(pf);
  if (!s2 || !W_.DDA) return false;
  return (await W_.DDA.selectMs2(s2, sid)) === true;
}

/** @type {HTMLElement | null} */ let line = null;
/** A thin line at `rt` (min) over the chromatogram; null removes it. */
function mark(/** @type {number | null} */ rt, /** @type {string | undefined} */ pf) {
  if (line) { line.remove(); line = null; }
  if (rt == null) return;
  const { c } = trio(pf), a = c && c._a, cv = c && c.cv;
  if (!a || !a.X || !cv || rt < a.x0 || rt > a.x1 || !(cv.offsetParent instanceof HTMLElement) || !a.W) return;
  const x = cv.offsetLeft + a.X(rt) * cv.clientWidth / a.W;
  line = document.createElement("div"); line.className = "lw-mark"; line.setAttribute("aria-hidden", "true");
  line.style.left = x + "px"; line.style.top = cv.offsetTop + "px"; line.style.height = cv.clientHeight + "px";
  cv.offsetParent.appendChild(line);
}

W_.LIBALL = { query, precursor, pack, open, set, is, pick, mark, dockBtn, fInt, intensities, bg, xlsx: allXlsx };
