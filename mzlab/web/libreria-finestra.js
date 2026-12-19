// @ts-check
// «What is it?» and «Identify all the MS2» (high resolution): one large resizable window, master/detail. Left the candidates (or the analogs, or the precursors
// of the file) as a sortable table, right the selected one: 2D structure, mirror plot with hover, evidence behind «Details». Rare settings in «Options…»,
// copy and Excel in the download button. A match is a candidate with evidence, never a verdict. Loaded on first use by libreria.js (LIB.whatIs, LIB.identifyAll).
import { candidateFields, copyCss } from "./libreria-copia.js";
import { reviewButton } from "./libreria-review.js";
import { wireStrip, lossCands } from "./libreria-fascia.js";
import { smilesSvg } from "./mol-svg.js";
const W_ = /** @type {any} */ (window);
const t = (/** @type {string} */ k, /** @type {any} */ a) => W_.I18N.t(k, a);
const EHt = (/** @type {unknown} */ s) => EH(s == null ? "" : s);
const LIB = () => W_.LIB, LV = () => W_.LIVELLI;
const THR_KEYS = ["entropy_min", "peaks_min", "precursor_ppm_max", "scans_min", "margin_min", "entropy_provisional", "analog_mcos_min"];
/** @type {Record<string, string>} */
const THR_NUM = { entropy_min: "0:1", peaks_min: "0: i", precursor_ppm_max: ">0", scans_min: "0: i", margin_min: "0:1", entropy_provisional: "0:1", analog_mcos_min: "0:1" };
// neutral change between a query and an analogue: the usual transformations first, then the simplest formula within 3 mDa (the composition of the engine)
const TRANSF = () => [[15.9949146, t("lib.tr.hydroxylation")], [-2.01565, t("lib.tr.dehydrogenation")], [13.97926, "+O −2H"], [-26.01565, "−C₂H₂"], [1.97926, "−CH₂ +O"], [-56.0626, t("lib.tr.dealkylation")],
  [18.010565, "+H₂O"], [-18.010565, "−H₂O"], [-27.9949146, "−CO"], [2.01565, "+2H"], [-14.01565, t("lib.tr.demethylation")], [14.01565, t("lib.tr.methylation")], [-43.98983, "−CO₂"], [31.98983, "+O₂"]];
const sgn = (/** @type {number} */ v, d = 4) => (v >= 0 ? "+" : "−") + Math.abs(v).toFixed(d);
const deltaKnown = (/** @type {number} */ dm) => { const x = TRANSF().find(([m]) => Math.abs(/** @type {number} */ (m) - dm) <= 0.003); return x ? String(x[1]) : null; };
/** @type {Map<number, Promise<string | null>>} */ const dfCache = new Map();
function deltaFormula(/** @type {number} */ dm) {
  const k = Math.round(dm * 1e4);
  if (!dfCache.has(k)) dfCache.set(k, (async () => {
    try {
      const j = await J(`api/composition?mz=${Math.abs(dm) - 0.000548579909}&ion=${encodeURIComponent("M+.")}&tol=3&unit=mda&max=30&elements=${encodeURIComponent("C:0-12,H:0-24,N:0-4,O:0-6,S:0-2")}`);
      const atoms = (/** @type {string} */ f) => [...f.matchAll(/([A-Z][a-z]?)(\d*)/g)].reduce((n, m) => n + (+m[2] || 1), 0);
      const best = j.results.map((/** @type {any} */ r) => [atoms(r.formula), r.formula]).sort((/** @type {any} */ a, /** @type {any} */ b) => a[0] - b[0])[0];
      return best ? (dm < 0 ? "−" : "+") + best[1] + " " + t("lib.simplest") : null;
    } catch (_) { return null; }
  })());
  return /** @type {Promise<string | null>} */ (dfCache.get(k));
}
// common neutral losses and gains as molecular formulas (true subscripts), for the label of a paired peak; the engine's composition search covers the rest
const LOSSES = /** @type {[number, string][]} */ ([[2.01565, "H₂"], [14.01565, "CH₂"], [15.994915, "O"], [16.0313, "CH₄"], [17.026549, "NH₃"], [18.010565, "H₂O"], [20.006229, "HF"], [26.01565, "C₂H₂"], [27.010899, "HCN"], [27.994915, "CO"],
  [28.0313, "C₂H₄"], [29.997989, "NO"], [30.010565, "CH₂O"], [31.989829, "O₂"], [32.026215, "CH₃OH"], [35.976678, "HCl"], [41.026549, "C₂H₃N"], [42.010565, "C₂H₂O"], [42.04695, "C₃H₆"], [43.989829, "CO₂"], [44.026215, "C₂H₄O"],
  [45.992904, "NO₂"], [46.005479, "CH₂O₂"], [49.99681, "CF₂"], [56.0626, "C₄H₈"], [58.041865, "C₃H₆O"], [60.021129, "C₂H₄O₂"], [63.961901, "SO₂"], [79.956815, "SO₃"], [79.966331, "HPO₃"], [97.976896, "H₃PO₄"], [99.99362, "C₂F₄"]]);
/** The formula of a mass difference (signed), from the table of usual losses, or null. */
const lossFormula = (/** @type {number} */ dm) => { const x = LOSSES.find(([m]) => Math.abs(m - Math.abs(dm)) <= 0.003); return x ? (dm < 0 ? "−" : "+") + x[1] : null; };
const subs = (/** @type {string} */ f) => f.replace(/\d+/g, n => [...n].map(c => "₀₁₂₃₄₅₆₇₈₉"[+c]).join(""));
const polTxt = (/** @type {number} */ v) => t(v > 0 ? "lib.what.pol.pos" : v < 0 ? "lib.what.pol.neg" : "lib.what.pol.unk");
// one compound (LIVELLI.same: first InChIKey block, or name without adduct and case), whatever the library: the best entry heads the group
function groupsOf(/** @type {any[]} */ rs) {
  rs.forEach((r, i) => { r._i = i; });
  return /** @type {any[][]} */ (LV().groupOf(rs));
}
const CSS = `#libwhat{width:96vw;height:92vh;max-width:none;max-height:none;min-width:min(640px,96vw);min-height:420px;resize:both;overflow:hidden;padding:12px 14px;box-sizing:border-box}
#libwhat[open]{display:flex;flex-direction:column;gap:6px}#libwhat .lw-head{display:flex;flex-wrap:wrap;align-items:center;gap:8px 12px}#libwhat h3{margin:0;font-size:calc(16px*var(--tz,1))}
#libwhat .lw-q{flex:1;min-width:120px}#libwhat .lw-prec input{width:96px}#libwhat button,#libwhat summary,#libwhat select,#libwhat input{min-height:24px}#libwhat input{margin:0}#libwhat input[type=checkbox]{width:auto}
#libwhat .lw-pop{position:relative}#libwhat .lw-pop>summary{list-style:none;cursor:pointer;border:1px solid var(--line);border-radius:6px;padding:2px 8px;display:inline-flex;align-items:center;min-width:24px;background:var(--panel)}
#libwhat .lw-pop>summary::-webkit-details-marker{display:none}#libwhat .lw-menu{position:absolute;right:0;top:calc(100% + 4px);z-index:5;background:var(--panel);color:var(--ink);border:1px solid var(--line);border-radius:8px;padding:10px;min-width:260px;box-shadow:0 6px 20px color-mix(in srgb,var(--ink) 18%,transparent);display:flex;flex-direction:column;gap:6px;font-size:calc(12px*var(--tz,1))}
#libwhat .lw-menu label{display:flex;justify-content:space-between;gap:10px;align-items:center}#libwhat .lw-menu input{width:72px}#libwhat .lw-menu hr{border:0;border-top:1px solid var(--line);margin:4px 0;width:100%}
#libwhat .lw-vd{border:1px solid var(--line);border-radius:8px;padding:6px 10px;font-size:calc(13px*var(--tz,1))}#libwhat .lw-vd .lvb{font-size:calc(13px*var(--tz,1))}#libwhat .lw-vd ul{margin:4px 0;padding-left:18px}#libwhat .lw-vd summary{cursor:pointer;font-size:calc(12px*var(--tz,1));width:max-content}
#libwhat .lw-main{flex:1;min-height:0;display:grid;grid-template-columns:minmax(380px,52%) minmax(0,1fr);gap:12px}#libwhat .lw-left,#libwhat .lw-right{min-height:0;min-width:0;display:flex;flex-direction:column;gap:6px}
#libwhat .lw-right{overflow:auto}#libwhat [role=tablist]{display:flex;gap:4px;border-bottom:1px solid var(--line)}#libwhat [role=tab]{border:1px solid transparent;border-bottom:0;border-radius:6px 6px 0 0;background:none;padding:4px 12px;cursor:pointer;color:var(--muted)}
#libwhat [role=tab][aria-selected=true]{border-color:var(--line);background:var(--panel);color:var(--ink);font-weight:600;margin-bottom:-1px}#libwhat .lw-tbl{flex:1;min-height:0;overflow:auto;border:1px solid var(--line);border-radius:6px}
#libwhat table{border-collapse:collapse;width:100%}#libwhat .lw-tbl table{table-layout:fixed}#libwhat td,#libwhat th{padding:4px 8px;border-bottom:1px solid var(--line);text-align:left;font-size:calc(12px*var(--tz,1));vertical-align:top}
#libwhat .lw-tbl td{overflow:hidden;text-overflow:ellipsis;white-space:nowrap}#libwhat .lw-tbl td.nm{white-space:normal;overflow-wrap:anywhere}#libwhat .lw-tbl td.bg{white-space:normal;overflow-wrap:anywhere}#libwhat .lw-sub{display:block;color:var(--muted);font-size:.92em}#libwhat td.lw-int{background:linear-gradient(to left,var(--tint) var(--w),transparent var(--w))}#libwhat .lw-ic{display:inline-grid;place-items:center;min-width:28px;padding:2px 4px}#libwhat .lw-ic[aria-pressed=true]{color:var(--accent);background:var(--tint)}#libwhat .num{text-align:right;font-variant-numeric:tabular-nums;white-space:nowrap}
#libwhat .lw-tbl th{position:sticky;top:0;background:var(--panel);z-index:1;font-weight:600;vertical-align:bottom}#libwhat th button{all:unset;cursor:pointer;display:inline-block;max-width:100%;white-space:normal;min-height:24px;line-height:1.2}
#libwhat th button:focus-visible,#libwhat tr.row:focus-visible{outline:2px solid var(--accent);outline-offset:-2px}#libwhat tr.row{display:table-row;cursor:pointer}#libwhat tr.row:hover,#libwhat tr.row.sel{background:var(--sel)}
#libwhat [data-grp]{font-size:calc(11px*var(--tz,1));padding:0 6px;margin-left:4px}#libwhat .lw-id{display:flex;gap:12px;align-items:flex-start}#libwhat .lw-mol{flex:none;width:240px;height:170px;border:1px solid var(--line);border-radius:8px;display:grid;place-items:center;overflow:hidden;background:var(--panel)}
#libwhat .lw-mol svg{width:100%;height:100%}#libwhat .lw-meta{min-width:0;font-size:calc(12px*var(--tz,1));display:flex;flex-direction:column;gap:2px}#libwhat .lw-meta h4{margin:0 0 2px;font-size:calc(15px*var(--tz,1));overflow-wrap:anywhere}
#libwhat .lw-plot{position:relative}#libwhat canvas{width:100%;height:clamp(300px,42vh,520px);display:block;border:1px solid var(--line);border-radius:6px}#libwhat .lw-strip{min-height:1.4em;margin-top:4px}#libwhat canvas:focus-visible{outline:2px solid var(--accent);outline-offset:2px}#libwhat .lw-pin{position:absolute;top:0;bottom:0;width:0;border-left:1px dashed var(--accent);pointer-events:none}#libwhat .lw-tip{position:absolute;pointer-events:none;background:var(--panel);color:var(--ink);border:1px solid var(--line);border-radius:4px;padding:2px 6px;font-size:calc(12px*var(--tz,1));white-space:nowrap;z-index:2}
#libwhat .lw-more table{width:auto}#libwhat .lw-more dl{display:grid;grid-template-columns:max-content 1fr;gap:2px 12px;margin:4px 0}#libwhat .lw-more dt{color:var(--muted)}#libwhat .lw-more dd{margin:0;overflow-wrap:anywhere}
#libwhat .lw-more summary{cursor:pointer}@media (max-width:900px){#libwhat .lw-main{grid-template-columns:minmax(0,1fr);overflow:auto}#libwhat .lw-tbl{max-height:45vh}}
#libwhat .lw-th{display:block;width:56px;height:40px;padding:0;border:1px solid var(--line);border-radius:4px;background:var(--panel);color:var(--muted);cursor:zoom-in;overflow:hidden}#libwhat .lw-th svg{width:100%;height:100%;display:block}#libwhat td.st{padding:2px 4px}
#libwhat .lw-big{position:fixed;top:50%;left:50%;transform:translate(-50%,-50%);z-index:5;display:flex;flex-direction:column;gap:6px;align-items:flex-end;padding:10px;max-width:min(92vw,400px);background:var(--panel);color:var(--ink);border:1px solid var(--line);border-radius:8px;box-shadow:0 6px 24px rgba(0,0,0,.35)}#libwhat .lw-big .lw-bigsvg{width:360px;max-width:100%;height:260px;display:grid;place-items:center}#libwhat .lw-big svg{width:100%;height:100%}#libwhat .lw-big code{align-self:stretch;-webkit-user-select:text;user-select:text;overflow-wrap:anywhere;font-size:calc(12px*var(--tz,1))}
@media (pointer:coarse){#libwhat button,#libwhat summary,#libwhat select,#libwhat input,#libwhat tr.row td{min-height:40px}}`;
function ensureCss() {
  if (document.getElementById("lwcss")) return;
  const s = document.createElement("style"); s.id = "lwcss"; s.textContent = CSS + copyCss; document.head.appendChild(s);
}
const SIZE = "mzlab.libwhat.size", CHUNK = 120;
const sizeRead = () => { try { return JSON.parse(localStorage.getItem(SIZE) || "null"); } catch (_) { return null; } };
const sizeSave = (/** @type {number} */ w, /** @type {number} */ hh) => { try { localStorage.setItem(SIZE, JSON.stringify({ w, h: hh })); } catch (_) { /* no storage */ } };
/** The window (created once), emptied for a new use; Esc closes an open popup before the window. */
function dialog() {
  ensureCss();
  let d = /** @type {HTMLDialogElement | null} */ (document.getElementById("libwhat"));
  if (!d) {
    d = document.createElement("dialog"); d.id = "libwhat"; d.setAttribute("aria-labelledby", "lw-t"); document.body.appendChild(d);
    const dd = d, sz = sizeRead();
    if (sz && sz.w > 0 && sz.h > 0) { d.style.width = Math.min(sz.w, innerWidth * 0.98) + "px"; d.style.height = Math.min(sz.h, innerHeight * 0.98) + "px"; }
    // the size the user drags to is remembered (not the default, not the maximised one)
    let tm = 0; FRAME.ro(d, () => { if (!dd.open || !dd.style.width || dd.classList.contains("lw-dock")) return; clearTimeout(tm); tm = setTimeout(() => sizeSave(dd.offsetWidth, dd.offsetHeight), 300); });
    d.addEventListener("cancel", e => { if (dd.querySelector("#li-big")) { e.preventDefault(); closeBig(dd); return; } const o = dd.querySelector(".lw-pop[open]"); if (o) { e.preventDefault(); o.removeAttribute("open"); /** @type {HTMLElement} */ (o.querySelector("summary")).focus(); } });
    // one popup at a time; a click outside closes it
    d.addEventListener("toggle", e => { const x = /** @type {HTMLDetailsElement} */ (e.target); if (x.classList && x.classList.contains("lw-pop") && x.open) dd.querySelectorAll(".lw-pop[open]").forEach(o => { if (o !== x) o.removeAttribute("open"); }); }, true);
    d.addEventListener("click", e => { const tg = /** @type {HTMLElement} */ (e.target); dd.querySelectorAll(".lw-pop[open]").forEach(o => { if (!o.contains(tg)) o.removeAttribute("open"); }); });
  }
  return Object.assign(d, { _lwOwn: null });   // whoever opens the shared dialog again takes it over
}
// Options is the gear alone (owner, 11 Dec 2026: an icon or a word, never both), named by its tooltip
const gearIcon = () => (typeof AZIONI_ICONE !== "undefined" ? AZIONI_ICONE.svg("gear") : "⚙");
const dlIcon = () => (typeof IC_DL === "string" ? IC_DL.replace(";margin-right:4px", "") : "↓");
// `named`: the face has visible text, which is then the accessible name (the title only describes it).
const pop = (/** @type {string} */ id, /** @type {string} */ face, /** @type {string} */ label, /** @type {string} */ body, named = false) =>
  `<details class="lw-pop" id="${id}"><summary title="${EHt(label)}"${named ? "" : ` aria-label="${EHt(label)}"`}>${face}</summary><div class="lw-menu">${body}</div></details>`;
const head = (/** @type {string} */ title, /** @type {string} */ sub, /** @type {string} */ mid, /** @type {string} */ opts, /** @type {string} */ dls) => `<div class="lw-head"><h3 id="lw-t">${title}</h3><span class="lw-q sm muted" id="lw-q">${sub}</span>${mid}
  ${pop("lw-opt", gearIcon(), t("lw.opt"), opts)}${pop("lw-dl", dlIcon(), t("lw.dl"), dls)}<button type="button" class="x" id="lw-x" title="${t("common.close")}" aria-label="${t("common.close")}">&times;</button></div>`;
const thrHtml = () => { const T = LV().thresholds(); return `<b>${t("lv.thr.title")}</b>${THR_KEYS.map(k => `<label>${t(`lv.thr.${k}`)} <input data-thr="${k}" data-num="${THR_NUM[k]}" inputmode="decimal" value="${String(T[k])}"></label>`).join("")}<button type="button" id="lw-thr-reset">${t("lv.thr.reset")}</button>`; };
function thrBind(/** @type {HTMLElement} */ root, /** @type {() => void} */ again) {
  root.querySelectorAll("[data-thr]").forEach(el => { const i = /** @type {HTMLInputElement} */ (el); i.onchange = () => { const v = numIt(i.value); if (v >= 0) { LV().setThreshold(i.dataset.thr, v); again(); } }; });
  const rs = /** @type {HTMLElement | null} */ (root.querySelector("#lw-thr-reset"));
  if (rs) rs.onclick = () => { LV().reset(); const T = LV().thresholds(); root.querySelectorAll("[data-thr]").forEach(el => { const i = /** @type {HTMLInputElement} */ (el); i.value = String(T[/** @type {string} */ (i.dataset.thr)]); }); again(); };
}
async function copyTable(/** @type {string[]} */ h, /** @type {any[][]} */ rs, /** @type {any} */ meta, /** @type {(s: string) => void} */ msg) {
  if (!rs.length) return msg(t("lib.nothingCopy"));
  const f = (/** @type {unknown} */ v) => (typeof v === "number" ? String(+v.toFixed(3)) : String(v ?? ""));
  const tsv = PROV.tsv(h.join("\t") + "\n" + rs.map(r => r.map(f).join("\t")).join("\n"), meta);      // not awaited: Safari takes the clipboard only while the click runs
  const html = `<table><tr>${h.map(x => `<th>${EHt(x)}</th>`).join("")}</tr>${rs.map(r => `<tr>${r.map(v => `<td>${EHt(f(v))}</td>`).join("")}</tr>`).join("")}</table>`;
  try {
    await clipboardCopy({ "text/plain": tsv, "text/html": html });
    msg(t("lib.copied", { n: rs.length }));
  } catch (_) { msg(t("lib.noCopy")); }
}
/** Rows of a table move with the arrows and are chosen with Enter or Space. */
function rowKeys(/** @type {HTMLElement} */ box) {
  box.onkeydown = e => {
    const tr = /** @type {HTMLElement} */ (e.target).closest("tr.row"); if (!tr || /** @type {HTMLElement} */ (e.target).closest("button")) return;
    if (e.key === "Enter" || e.key === " ") { e.preventDefault(); /** @type {HTMLElement} */ (tr).click(); return; }
    if (e.key !== "ArrowDown" && e.key !== "ArrowUp") return;
    e.preventDefault();
    const rows = [...box.querySelectorAll("tr.row:not([hidden])")], i = rows.indexOf(tr), n = rows[i + (e.key === "ArrowDown" ? 1 : -1)];
    if (n) { /** @type {HTMLElement} */ (n).focus(); /** @type {HTMLElement} */ (n).click(); }
  };
}
const thSort = (/** @type {string} */ key, /** @type {string} */ label, /** @type {any} */ so, /** @type {string} */ cls = "") => {
  const on = so.key === key, dir = on ? (so.dir < 0 ? "descending" : "ascending") : "none";
  return `<th scope="col" class="${cls}" aria-sort="${dir}"><button type="button" data-sort="${key}" title="${EHt(t("lw.sort", { col: label.replace(/<[^>]+>/g, "") }))}">${label}<span aria-hidden="true">${on ? (so.dir < 0 ? "▾" : "▴") : ""}</span></button></th>`;
};
function sortBind(/** @type {HTMLElement} */ box, /** @type {any} */ so, /** @type {() => void} */ again) {
  box.querySelectorAll("[data-sort]").forEach(b => { const el = /** @type {HTMLElement} */ (b); el.onclick = () => { const k = String(el.dataset.sort); so.dir = so.key === k ? -so.dir : (k === "name" || k === "lib" || k === "type" || k === "dprec" || k === "rt" || k === "prec" ? 1 : -1); so.key = k; again(); const n = /** @type {HTMLElement | null} */ (box.querySelector(`[data-sort="${k}"]`)); if (n) n.focus(); }; });
}
const cmp = (/** @type {any} */ a, /** @type {any} */ b) => (typeof a === "string" || typeof b === "string" ? String(a ?? "").localeCompare(String(b ?? "")) : (a ?? -Infinity) - (b ?? -Infinity));

// the peak pairs behind the score of the selected candidate (query peak, library peak, difference); `an` adds the column of the precursor shift
function pairsTable(/** @type {any[][]} */ ps, /** @type {any} */ q, /** @type {any} */ l, /** @type {boolean} */ an) {
  if (!ps.length) return `<p class="muted">${t("lib.pairs.none")}</p>`;
  const rows = ps.slice().sort((a, b) => q.mz[a[0]] - q.mz[b[0]]).map(pr => {
    const dm = l.mz[pr[1]] - q.mz[pr[0]];
    return `<tr><td class="num">${q.mz[pr[0]].toFixed(4)}</td><td class="num">${l.mz[pr[1]].toFixed(4)}</td><td class="num">${sgn(dm)}</td><td class="num">${q.it[pr[0]].toFixed(3)}</td><td class="num">${l.it[pr[1]].toFixed(3)}</td>${an ? `<td>${pr[2] ? t("lib.pairs.yes") : ""}</td>` : ""}</tr>`;
  }).join("");
  return `<table class="lib-pairs"><caption>${t("lib.pairs.title", { n: ps.length })}</caption><tr><th scope="col" class="num">${t("lib.pairs.q")}</th><th scope="col" class="num">${t("lib.pairs.l")}</th><th scope="col" class="num">&Delta;m/z</th><th scope="col" class="num">${t("lib.pairs.qi")}</th><th scope="col" class="num">${t("lib.pairs.li")}</th>${an ? `<th scope="col">${t("lib.pairs.shift")}</th>` : ""}</tr>${rows}</table>`;
}

// hover on the mirror: the peak nearest to the pointer (experimental above the axis, library below) with its m/z, intensity and partner
function hover(/** @type {HTMLCanvasElement} */ cv, /** @type {HTMLElement} */ tip) {
  const hide = () => { tip.hidden = true; };
  cv.onpointerleave = hide;
  cv.onpointermove = e => {
    const g = /** @type {any} */ (cv)._mg; if (!g) return hide();
    const b = cv.getBoundingClientRect(), x = e.clientX - b.left, y = e.clientY - b.top, up = y < g.mid, s = up ? g.q : g.r;
    let best = -1, bd = 7;
    s.mz.forEach((/** @type {number} */ m, /** @type {number} */ i) => { const dx = Math.abs(g.X(m) - x); if (dx < bd) { bd = dx; best = i; } });
    if (best < 0) return hide();
    const pr = (g.r.pairs || []).find((/** @type {number[]} */ p) => p[up ? 0 : 1] === best), sh = (up ? g.shq : g.shl).has(best), nl = (up ? g.nlq : g.nll).has(best);
    const o = up ? g.r : g.q, mate = pr ? o.mz[pr[up ? 1 : 0]] : null;
    const dm = mate != null ? mate - s.mz[best] : 0, f = Math.abs(dm) > 0.005 ? lossFormula(dm) : null, key = `${up}${best}`;
    const what = mate != null ? t("lw.hover.pair", { mz: mate.toFixed(4), d: sgn(dm) + (f ? " = " + f : "") }) + (sh ? " · " + t("lw.hover.shift") : "") : nl ? t("lw.hover.nl") : t("lw.hover.none");
    const head = t(up ? "lw.hover.exp" : "lw.hover.lib", { mz: s.mz[best].toFixed(4), it: Math.round(s.it[best] * 100) });
    tip.textContent = head + " · " + what; tip.dataset.k = key;
    // a difference outside the table: the simplest formula within 3 mDa (as for the analogs), marked «≈» as an inference, added when it arrives and only if the pointer is still on that peak
    if (mate != null && !f && Math.abs(dm) > 0.005) deltaFormula(dm).then(x => { if (x && tip.dataset.k === key && !tip.hidden) tip.textContent = head + " · " + t("lw.hover.pair", { mz: mate.toFixed(4), d: sgn(dm) + " ≈ " + subs(x.split(" ")[0]) }) + (sh ? " · " + t("lw.hover.shift") : ""); });
    tip.hidden = false;
    tip.style.left = Math.max(0, Math.min(x + 12, b.width - tip.offsetWidth - 4)) + "px"; tip.style.top = Math.max(0, y - 30) + "px";
  };
}

/** @typedef {{ peaks: number[][], sid?: number, prec: number | null, pol: number, f: any, rt: number | null, title: string }} Query */
/** @typedef {{ q: Query, ctx: any, d: HTMLDialogElement, L: any, st: any, $: (s: string) => any, msg: (x?: string) => void, pics: Map<string, Promise<string | null>> }} View */
const selOf = (/** @type {any} */ st) => { const A = st.sel.k === "an" ? st.an : st.res; return st.tab === st.sel.k && A && A.results[st.sel.i] ? A.results[st.sel.i] : null; };

// the headline (badge + best candidate) and, behind «Details», the evidence and the chemist's decision
function showVerdict(/** @type {View} */ V) {
  const { L, st, q, $ } = V;
  const R = st.res, vd = $("#lw-verdict");
  const prev = vd.querySelector(".lw-why"); if (prev) st.why = /** @type {HTMLDetailsElement} */ (prev).open;   // the toggle event is async: a redraw right after the click must not close «Details»
  if (!R || !R.libs) { vd.innerHTML = ""; return; }
  const lv0 = L.assess(R.results, { nScans: st.n, analogs: st.an && st.an.results }); if (st.decided) LV().decide(lv0, st.decided);
  const r0 = st.sel.k === "id" ? R.results[st.sel.i] : null, cvs = r0 && st.lo != null ? L.cosVis({ it: R.query.it }, r0, st.lo) : null;
  // a proof only: it never changes the level
  if (cvs != null) lv0.lines = lv0.lines.concat([t("lib.what.cosVis", { lo: st.lo, cos: cvs.toFixed(2) })]);
  st.lv = lv0; if (W_.RAPPORTO) W_.RAPPORTO.note(lv0, q);
  const lv = LV().shown(lv0), b = lv0.best || lv0.nearest || lv0.analog, has = b && lv0.proposed !== "5" && lv0.proposed !== "0", other = !!(has && r0 && b !== r0 && !(b._i != null && b._i === r0._i));   // the level belongs to the winner, not to another selected row
  vd.innerHTML = h`<div class="vd lw-vd"><span class="lvb ${LV().cls(lv)}" title="${LV().sentence(lv)}">${LV().tag(lv)}</span> <span class="lw-hl">${raw(has ? t("lw.best", { name: h`<b>${b.name || ""}</b>` }) : t("lw.noBest"))}</span> <span class="muted">· ${LV().name(lv)}</span>${raw(other ? h` <span class="lw-other sm" role="note">${raw(t("lw.vd.other", { name: h`<b>${b.name || ""}</b>` }))}</span>` : "")}
    <details class="lw-why"${raw(st.why ? " open" : "")}><summary>${raw(t("lw.details"))}</summary><div class="sm"><b>${raw(t("lv.evidence"))}</b><ul>${lv0.lines.length ? lv0.lines.map((/** @type {string} */ x) => raw(h`<li>${x}</li>`)) : raw("<li>–</li>")}</ul><div>${lv0.decisive}</div>
    <div style="margin-top:4px">${raw(t("lv.proposed"))}: <b>${LV().tag(lv0.proposed)}</b> · <label>${raw(t("lv.decided"))} <select id="lv-dec"><option value="">${raw(t("lv.decided.none"))}</option>${LV().ORDER.map((/** @type {string} */ x) => raw(h`<option value="${x}"${raw(lv0.decided === x ? " selected" : "")}>${LV().tag(x)}</option>`))}</select></label> <span class="err" id="lv-msg" role="status"></span></div></div></details></div>`;
  $(".lw-why").ontoggle = () => { st.why = $(".lw-why").open; };
  const s = $("#lv-dec");
  // the chemist's decision: 2b is only written here
  s.onchange = () => { const r = LV().decide(lv0, s.value); if (!r.ok) { s.value = lv0.decided || ""; $("#lv-msg").textContent = r.msg; } else { st.decided = lv0.decided || ""; showVerdict(V); $("#lv-dec").focus(); } };
}

const dp = (/** @type {any} */ r) => sgn(r.dprec, 1);
const idRow = (/** @type {any} */ st, /** @type {any} */ r, /** @type {number} */ g, /** @type {number} */ k, /** @type {number} */ n, /** @type {string[]} */ libs) => `<tr class="row${st.sel.k === "id" && st.sel.i === r._i ? " sel" : ""}${k ? " mem" : ""}" tabindex="0" data-k="id" data-i="${r._i}"${st.sel.k === "id" && st.sel.i === r._i ? ' aria-current="true"' : ""}${k && !st.open.has(g) ? " hidden" : ""}>
  <td class="nm" title="${EHt(r.name)}">${k ? "↳ " : ""}${EHt(k ? r.name : cleanName(r.name))}${!k && n > 1 ? `<button type="button" class="sm" data-grp="${g}" aria-expanded="${st.open.has(g)}" title="${EHt(t("lib.what.group", { n: n - 1 }))}" aria-label="${EHt(t("lib.what.group", { n: n - 1 }))}">${st.open.has(g) ? "▾" : "▸"} +${n - 1}</button>` : ""}</td>
  <td class="num">${r.ent.toFixed(3)}</td><td class="num">${r.cos.toFixed(3)}</td><td class="num">${r.shared}</td><td class="num">${dp(r)}</td><td title="${EHt(r.type)}">${EHt(r.type)}</td>${!k && libs.length > 1 ? `<td title="${EHt(libs.join(" · "))}">${EHt(t("lib.what.libsN", { n: libs.length }))}</td>` : `<td title="${EHt(r.lib)}">${EHt(r.lib)}</td>`}</tr>`;
const anRow = (/** @type {any} */ st, /** @type {any} */ r, /** @type {number} */ i) => `<tr class="row${st.sel.k === "an" && st.sel.i === i ? " sel" : ""}" tabindex="0" data-k="an" data-i="${i}"${st.sel.k === "an" && st.sel.i === i ? ' aria-current="true"' : ""}><td class="nm" title="${EHt(r.name)}">${EHt(r.name)}</td><td class="num">${sgn(r.delta)}</td>
  <td data-dm="${i}" title="${EHt(deltaKnown(r.delta) || "")}">${EHt(deltaKnown(r.delta) || "…")}</td><td class="num">${r.mcos.toFixed(2)}</td><td class="num">${t("lib.an.shifted", { matched: r.matched, shifted: r.shifted })}</td></tr>`;

// the left pane: the candidates (isomers grouped) or the analogs, sortable
function showList(/** @type {View} */ V) {
  const { d, L, st, $ } = V;
  const R = st.res, A = st.an, box = $("#lw-list"), note = $("#lw-note");
  $("#lw-tab-id").textContent = t("lw.tab.cand", { n: R && R.libs ? R.results.length : 0 }); $("#lw-tab-an").textContent = t("lw.tab.an", { n: A ? A.results.length : 0 });
  d.querySelectorAll("[role=tab]").forEach(b => { const on = /** @type {HTMLElement} */ (b).dataset.tab === st.tab; b.setAttribute("aria-selected", String(on)); b.setAttribute("tabindex", on ? "0" : "-1"); });
  box.setAttribute("aria-labelledby", st.tab === "an" ? "lw-tab-an" : "lw-tab-id"); note.textContent = "";
  if (!R) { box.innerHTML = ""; return; }
  if (!R.libs) { box.innerHTML = h`<p style="padding:8px">${raw(t("lib.loadFirst"))}</p><p style="padding:0 8px"><button type="button" id="lw-open">${raw(t("lib.openLibs"))}</button></p>`; $("#lw-open").onclick = () => { d.close(); L.open(); }; return; }
  if (st.tab === "id") {
    if (!R.results.length) { box.innerHTML = h`<p style="padding:8px">${raw(t("lib.what.none"))}</p>`; return; }
    const so = st.sortId, key = (/** @type {any} */ r) => (so.key === "dprec" ? Math.abs(r.dprec) : r[so.key]);
    st.groups = groupsOf(R.results).sort((a, b) => so.dir * cmp(key(a[0]), key(b[0])));
    box.innerHTML = h`<table><colgroup><col><col style="width:4.6em"><col style="width:4.6em"><col style="width:4.6em"><col style="width:5em"><col style="width:5.5em"><col style="width:6.5em"></colgroup><thead><tr>${raw(thSort("name", t("lib.col.name"), so) + thSort("ent", t("lib.col.entropy"), so, "num") + thSort("cos", t("lib.col.cosine"), so, "num") + thSort("shared", t("lib.col.shared"), so, "num") + thSort("dprec", t("lw.col.dppm"), so, "num") + thSort("type", t("lib.col.adduct"), so) + thSort("lib", t("lib.col.library"), so))}</tr></thead>
      <tbody>${raw(st.groups.map((g, gi) => g.map((r, k) => idRow(st, r, gi, k, g.length, [...new Set(g.map(x => String(x.lib)))])).join("")).join(""))}</tbody></table>`;
    box.querySelectorAll("[data-grp]").forEach((/** @type {HTMLElement} */ b) => b.onclick = e => { e.stopPropagation(); const g = Number(b.dataset.grp); if (st.open.has(g)) st.open.delete(g); else st.open.add(g); showList(V); const n = box.querySelector(`[data-grp="${g}"]`); if (n) n.focus(); });
    sortBind(box, so, () => showList(V));
    if (R.massOnly) note.textContent = t("lib.massOnly", { n: R.massOnly });
  } else {
    if (!A) { box.innerHTML = h`<p class="muted" style="padding:8px">${raw(t("lib.an.searching"))}</p>`; return; }
    if (!A.results.length) { box.innerHTML = h`<p style="padding:8px">${raw(t("lib.an.none"))}</p>`; return; }
    const so = st.sortAn, idx = A.results.map((/** @type {any} */ _, /** @type {number} */ i) => i).sort((/** @type {number} */ a, /** @type {number} */ b) => so.dir * cmp(A.results[a][so.key], A.results[b][so.key]));
    box.innerHTML = h`<table><colgroup><col><col style="width:7em"><col style="width:9em"><col style="width:6em"><col style="width:7em"></colgroup><thead><tr>${raw(thSort("name", t("lib.an.name"), so) + thSort("delta", "&Delta;m", so, "num"))}<th scope="col">${raw(t("lib.an.interp"))}</th>${raw(thSort("mcos", t("lib.an.mcos"), so, "num") + thSort("matched", t("lib.an.matched"), so, "num"))}</tr></thead>
      <tbody>${raw(idx.map((/** @type {number} */ i) => anRow(st, A.results[i], i)).join(""))}</tbody></table>`;
    note.textContent = t("lib.an.note");
    A.results.forEach(async (/** @type {any} */ r, /** @type {number} */ i) => { if (!deltaKnown(r.delta)) { const x = await deltaFormula(r.delta), c = box.querySelector(`[data-dm="${i}"]`); if (c) { c.textContent = x || t("lib.an.noFormula"); c.title = c.textContent; } } });
    sortBind(box, so, () => showList(V));
  }
  box.querySelectorAll("tr.row").forEach((/** @type {HTMLElement} */ tr) => tr.onclick = () => {
    st.sel = { k: tr.dataset.k, i: Number(tr.dataset.i) };
    box.querySelectorAll("tr.row").forEach((/** @type {HTMLElement} */ x) => { x.classList.toggle("sel", x === tr); if (x === tr) x.setAttribute("aria-current", "true"); else x.removeAttribute("aria-current"); });
    showDetail(V); if (st.sel.k === "id" && st.lo != null) showVerdict(V);
  });
}

// the right pane: structure, mirror and, behind «Details», the rare fields
function showDetail(/** @type {View} */ V) {
  const { st, L, $, pics } = V;
  const box = $("#lw-detail"), r = selOf(st), an = st.sel.k === "an", tok = ++st.tok;
  if (!box) return;   // a resize after the dialog moved to another view (the «All MS²» list) has no detail pane to draw
  if (!r) { box.innerHTML = ""; return; }
  const q2 = an ? { mz: r.qa.mz, it: r.qa.it } : { mz: st.res.query.mz, it: st.res.query.it }, lib = an ? r.la : r;
  const facts = an ? `<div>&Delta;m ${sgn(r.delta)} · <span data-dmd>${EHt(deltaKnown(r.delta) || "…")}</span></div><div>${t("lib.an.mcos")} ${r.mcos.toFixed(2)} · ${t("lib.an.matched")} ${t("lib.an.shifted", { matched: r.matched, shifted: r.shifted })}</div>`
    : `<div>${t("lib.col.entropy")} ${r.ent.toFixed(3)} · ${t("lib.col.cosine")} ${r.cos.toFixed(3)} · ${t("lib.col.shared")} ${r.shared} · ${t("lw.col.dppm")} ${dp(r)}</div>`;
  box.innerHTML = h`<div class="lw-id"><div class="lw-mol" id="lw-mol" role="img" aria-label="${t("lw.mol.aria", { name: r.name || "" })}"><span class="sm muted">…</span></div>
    <div class="lw-meta"><h4>${r.name || ""}</h4>${raw(facts)}<div class="muted">${r.lib || ""}</div></div></div>
    <div class="lw-plot"><canvas id="lw-cv" aria-label="${t("lw.strip.aria")}"></canvas><div class="lw-tip" hidden></div><div class="lw-pin" hidden></div></div><div class="lw-strip sm" id="lw-strip" role="status"></div><div class="sm muted">${raw(t("lib.what.legend"))}</div>
    <details class="lw-more" id="lw-more"${raw(st.more ? " open" : "")}><summary class="sm">${raw(t("lw.details"))}</summary><div class="sm" id="lw-more-in"></div></details>`;
  candidateFields($(".lw-meta"), r, () => V.d.open && selOf(st) === r);
  reviewButton($(".lw-meta"), V, r);
  $("#lw-more").ontoggle = () => { st.more = $("#lw-more").open; };
  const cv = $("#lw-cv");
  L.mirror(cv, { ...q2, hr: true, prec: st.prec, frag: st.frag }, an ? { mz: r.la.mz, it: r.la.it, prec: r.prec, name: r.name, shared: r.matched, pairs: r.pairs } : r);
  hover(cv, $(".lw-tip"));
  wireStrip(cv, $("#lw-strip"), $(".lw-pin"), (up, i) => {
    const g = cv._mg, pr = (g?.r.pairs || []).find((/** @type {number[]} */ p) => p[up ? 0 : 1] === i);
    return pr ? t("lw.hover.pair", { mz: (up ? g.r : g.q).mz[pr[up ? 1 : 0]].toFixed(4), d: sgn((up ? g.r : g.q).mz[pr[up ? 1 : 0]] - (up ? g.q : g.r).mz[i]) }) : null;
  }, lossCands);
  if (an && !deltaKnown(r.delta)) deltaFormula(r.delta).then(x => { const c = box.querySelector("[data-dmd]"); if (c && tok === st.tok) c.textContent = x || t("lib.an.noFormula"); });
  // behind «Details»: the rare fields, the shared neutral losses, the attribution and the peak pairs
  /** @type {number[]} */ const nls = [];
  JSON.parse(cv.dataset.nl || "[]").forEach((/** @type {[number]} */ [i]) => nls.push(+(/** @type {number} */ (st.prec) - q2.mz[i]).toFixed(4)));
  (r.pairs || []).forEach((/** @type {number[]} */ pr) => { const v = +(/** @type {number} */ (st.prec) - q2.mz[pr[0]]).toFixed(4); if (v > 0.5 && !nls.includes(v)) nls.push(v); });
  const kv = /** @type {[string, unknown][]} */ (an ? [] : [[t("lib.col.reverse"), r.reverse != null ? r.reverse.toFixed(3) : ""], [t("lib.col.explained"), r.explained != null ? Math.round(r.explained * 100) + "%" : ""], [t("lib.col.pol"), polTxt(r.polarity)], ["CE", r.ce], [t("lib.col.instrument"), r.inst], [t("lib.col.license"), r.license]]).concat([["InChIKey", r.ik]]);
  const attr = [r.authors, r.accession, r.license].some(x => x) ? `<div>${t("lib.what.attr", { authors: EHt(r.authors || "–"), accession: EHt(r.accession || "–"), license: EHt(r.license || "–") })}</div>` : "";
  $("#lw-more-in").innerHTML = h`<dl>${kv.filter(([, v]) => v != null && v !== "").map(([k, v]) => raw(h`<dt>${k}</dt><dd>${v}</dd>`))}</dl><div>${raw(nls.length ? t("lib.what.nl", { list: nls.sort((a, b) => a - b).map(v => v.toFixed(4)).join(", ") }) : t("lib.what.nlNone"))}</div>${raw(attr + pairsTable(r.pairs || [], q2, lib, an))}`;
  const smi = String(r.smiles || ""), mol = $("#lw-mol");
  const none = h`<span class="sm muted" style="padding:8px;text-align:center">${raw(t("lw.noStruct"))}</span>`;
  if (!smi) { mol.innerHTML = none; return; }
  if (!pics.has(smi)) pics.set(smi, smilesSvg(smi, 240, 170, "lwm"));
  /** @type {Promise<string | null>} */ (pics.get(smi)).then(svg => { if (tok !== st.tok) return; mol.innerHTML = svg || none; });
}

// structures of the «Identify all» rows: drawn once per SMILES and size, only for the rows in view; a click enlarges one (the SMILES stays selectable)
/** @type {Map<string, Promise<string | null>>} */ const thumbs = new Map();
const thumb = (/** @type {string} */ smi, /** @type {number} */ w, /** @type {number} */ hh, /** @type {string} */ id) => {
  const key = `${w}x${hh}:${smi}`; if (!thumbs.has(key)) thumbs.set(key, smilesSvg(smi, w, hh, id));
  return /** @type {Promise<string | null>} */ (thumbs.get(key));
};
/** Draws the thumbnails of `box` when they scroll into view; returns the hooks to watch rows added later and to stop. */
function lazyThumbs(/** @type {HTMLElement} */ box) {
  const draw = (/** @type {Element} */ el0) => {
    const el = /** @type {HTMLElement} */ (el0), smi = el.dataset.smi; if (!smi || el.dataset.done) return; el.dataset.done = "1";
    thumb(smi, 54, 38, "lwt").then(svg => { if (!el.isConnected) return; if (svg) el.innerHTML = h`${raw(svg)}`; else el.textContent = "–"; });
  };
  const watch = (/** @type {ParentNode} */ root) => root.querySelectorAll(".lw-th").forEach(el => io.observe(el));
  const io = new IntersectionObserver(es => es.forEach(e => { if (e.isIntersecting) { io.unobserve(e.target); draw(e.target); } }), { root: box, rootMargin: "80px" });
  watch(box);
  return { watch, stop: () => io.disconnect() };
}
function closeBig(/** @type {HTMLElement} */ d, back = true) {
  const w = d.querySelector("#li-big"); if (!w) return;
  const from = /** @type {HTMLElement | null} */ (d.querySelector(".lw-th[data-big]")); w.remove();
  if (from) { from.removeAttribute("data-big"); if (back) from.focus(); }
}
function bigStructure(/** @type {HTMLElement} */ d, /** @type {HTMLElement} */ from, /** @type {string} */ name) {
  closeBig(d, false); const smi = from.dataset.smi || ""; from.setAttribute("data-big", "1");
  const w = document.createElement("div"); w.className = "lw-big"; w.id = "li-big"; w.setAttribute("role", "dialog");
  w.innerHTML = h`<div class="lw-bigsvg" role="img" aria-label="${t("lw.th.bigAria", { name })}"><span class="sm muted">…</span></div><code tabindex="0">${smi}</code><button type="button" id="li-big-x">${raw(t("common.close"))}</button>`;
  d.appendChild(w); window.CLOSABLE?.add(w, () => closeBig(d), from);
  /** @type {HTMLElement} */ (w.querySelector("#li-big-x")).onclick = () => closeBig(d);
  /** @type {HTMLElement} */ (w.querySelector("#li-big-x")).focus();
  thumb(smi, 360, 260, "lwb").then(svg => { const slot = w.querySelector(".lw-bigsvg"); if (slot && w.isConnected) slot.innerHTML = svg ? h`${raw(svg)}` : h`<span class="sm muted">${raw(t("lw.noStruct"))}</span>`; });
  const away = (/** @type {Event} */ e) => { if (!w.isConnected) { d.removeEventListener("click", away, true); return; } const tg = /** @type {Node} */ (e.target); if (!w.contains(tg) && !(/** @type {HTMLElement} */ (tg)).closest?.(".lw-th")) { closeBig(d, false); d.removeEventListener("click", away, true); } };
  setTimeout(() => d.addEventListener("click", away, true), 0);
}

// Copy and Excel of the download button
function dlBind(/** @type {View} */ V) {
  const { q, ctx, st, $, msg } = V;
  // with a panel the provenance takes the file from it; otherwise from the query
  const p = ctx.p, file = p ? undefined : String((q.f && (q.f.label || q.f.file)) || ""), meta = { p, table: "library-analogs", file };
  const hd = ["#", t("lib.col.name"), t("lib.col.entropy"), t("lib.col.cosine"), t("lib.col.reverse"), t("lib.col.shared"), t("lib.col.explained"), t("lib.col.dprec") + " (ppm)", t("lib.col.adduct"), t("lib.col.pol"), "CE", t("lib.col.instrument"), t("lib.col.library"), t("lib.col.license"), "InChIKey", t("lv.proposed"), t("lv.decided")];
  const rowsOf = () => { const [pr, de] = st.lv ? [st.lv.proposed, st.lv.decided || ""] : ["", ""]; return st.res && st.res.libs ? st.res.results.map((/** @type {any} */ r, /** @type {number} */ i) => [i + 1, r.name, r.ent, r.cos, r.reverse ?? "", r.shared, r.explained ?? "", r.dprec, r.type, polTxt(r.polarity), r.ce, r.inst, r.lib, r.license || "", r.ik || "", i === 0 ? pr : "", i === 0 ? de : ""]) : []; };
  $("#lw-copy").onclick = () => { $("#lw-dl").removeAttribute("open"); copyTable(hd, rowsOf(), meta, msg); };
  $("#lw-xlsx").onclick = () => {
    $("#lw-dl").removeAttribute("open");
    const rs = rowsOf(); if (!rs.length) return msg(t("lib.nothingSave"));
    const an = st.an ? st.an.results.map((/** @type {any} */ r, /** @type {number} */ i) => [i + 1, r.name, +r.delta.toFixed(4), deltaKnown(r.delta) || "", r.mcos, r.matched, r.shifted, r.lib]) : [];
    dlx((ctx.p && typeof plotName === "function" ? plotName(ctx.p) : t("lib.xlsx.fallback")) + t("lib.xlsx.suffix"), [{ name: t("lib.xlsx.sheet"), head: hd, rows: rs, widths: [5, 30, 10, 10, 10, 10, 12, 14, 12, 10, 8, 14, 20, 14, 28, 10, 10] },
      { name: t("lib.what.sheetAn"), head: ["#", t("lib.an.name"), "Δm", t("lib.an.interp"), t("lib.an.mcos"), t("lib.an.matched"), t("lw.col.shifted"), t("lib.col.library")], rows: an, widths: [5, 30, 10, 24, 12, 12, 10, 20] }], { p, table: "library-analogs", file });
  };
}

/**
 * The «What is it?» view of one MS2 spectrum in the window: identity and analogs together, level and evidence.
 * `ctx.p` the spectrum panel (provenance, number of scans, scan window); `ctx.nScans` when known; `ctx.back` adds «← All MS²».
 * @param {Query} q @param {{ p?: any, k?: number, nScans?: number, back?: () => void, show?: () => void }} ctx
 */
function showQuery(q, ctx) {
  const d = dialog(), L = LIB(), prof = L.profOf(q.f), top = q.peaks.reduce((x, y) => Math.max(x, y[0]), 0);
  /** @type {any} */
  const st = { prec: q.prec != null ? +q.prec.toFixed(4) : null, v: prof.v, frag: Math.max(0.005, +(10e-6 * top).toFixed(4)), res: null, an: null, tab: "id", sel: { k: "id", i: 0 },
    n: ctx.nScans || 1, lo: null, decided: "", open: new Set(), why: false, sortId: { key: "ent", dir: -1 }, sortAn: { key: "mcos", dir: -1 }, tok: 0 };
  const opts = `<label>${t("lib.search.tol")} (ppm) <input id="lw-tol" data-num=">0" inputmode="decimal" value="${st.v}"></label><label>${t("lib.search.peaksWithin")} (Da) <input id="lw-frag" data-num=">0" inputmode="decimal" value="${st.frag}"></label><hr>${thrHtml()}<p class="sm muted" id="lw-score">${t("lw.opt.scoring")}</p><hr><button type="button" id="lw-libs">${t("lib.libs")}</button>`;
  const dls = `<button type="button" id="lw-copy" title="${t("lib.copy.title")}">${t("lib.copy")}</button><button type="button" id="lw-xlsx">Excel</button>`;
  const mid = `${ctx.back ? `<button type="button" id="lw-back">${t("lw.all.back")}</button>` : ""}<label class="lw-prec">${t("lib.search.prec")} <input id="lw-prec" data-num=">0" inputmode="decimal" value="${st.prec ?? ""}"></label>
    <button type="button" id="lw-go" class="pri">${t("lib.search.go")}</button><span class="sm muted" id="lw-msg" role="status"></span><span class="sm" id="lw-iso" role="status"></span>${ctx.back ? `<button type="button" id="lw-goto">${t("lw.all.show")}</button>` : ""}`;
  d.innerHTML = head(t("lib.what.title"), EHt(q.title), mid, opts, dls) + `<div id="lw-verdict"></div>
    <div class="lw-main"><section class="lw-left" aria-label="${t("lw.tabs")}"><div role="tablist"><button type="button" role="tab" id="lw-tab-id" aria-controls="lw-list" data-tab="id"></button><button type="button" role="tab" id="lw-tab-an" aria-controls="lw-list" data-tab="an"></button></div>
      <div class="lw-tbl" id="lw-list" role="tabpanel" tabindex="-1"></div><div class="sm muted" id="lw-note"></div></section>
    <section class="lw-right" id="lw-detail" aria-live="polite"></section></div>`;
  import("./libreria-msn.js").then(m => m.mountMsn(d, q.f)).catch(() => {});   // MS3+ file: the tree search of the MSn library, lazy
  const $ = (/** @type {string} */ s) => /** @type {any} */ (d.querySelector(s));
  const msg = (/** @type {string | undefined} */ x) => { $("#lw-msg").textContent = x || ""; };
  $("#lw-x").onclick = () => d.close(); $("#lw-libs").onclick = () => { d.close(); L.open(); };
  if (ctx.back) { $("#lw-back").onclick = ctx.back; $("#lw-goto").onclick = ctx.show; }
  /** @type {View} */ const V = { q, ctx, d, L, st, $, msg, pics: new Map() };
  d.querySelectorAll("[role=tab]").forEach((/** @type {HTMLElement} */ b) => {
    b.onclick = () => { st.tab = String(b.dataset.tab); const A = st.tab === "an" ? st.an : st.res; if (A && A.results && A.results.length && st.sel.k !== st.tab) st.sel = { k: st.tab, i: st.tab === "id" ? (st.groups && st.groups[0] ? st.groups[0][0]._i : 0) : 0 }; showList(V); showDetail(V); };
    b.onkeydown = e => { if (e.key === "ArrowRight" || e.key === "ArrowLeft") { e.preventDefault(); const o = /** @type {HTMLElement} */ (d.querySelector(`[data-tab="${b.dataset.tab === "id" ? "an" : "id"}"]`)); o.click(); o.focus(); } };
  });
  rowKeys($("#lw-list"));

  let search = 0;
  const run = async () => {
    const num = (/** @type {string} */ id) => numIt(String($(id).value));
    st.prec = num("#lw-prec"); st.v = num("#lw-tol"); st.frag = num("#lw-frag");
    if (!(st.prec > 0) || !(st.v > 0) || !(st.frag > 0)) return msg(t("lib.checkTol"));
    const id = ++search, detail = $("#lw-detail"); import("./libreria-isolamento.js").then(m => m.mountIsolation(V)).catch(() => {});   // the isolation chip, lazy; it only reads
    msg(t("lib.searching")); const t0 = performance.now(); st.an = null; st.res = null; st.sel = { k: "id", i: 0 }; st.tab = "id";
    showVerdict(V); showList(V); showDetail(V);
    try {
      const [a, b] = await Promise.all([L.call("search", { peaks: q.peaks, prec: st.prec, pol: q.pol, tol: { v: st.v, unit: "ppm" }, frag: st.frag }), L.call("analogs", { peaks: q.peaks, prec: st.prec, pol: q.pol, frag: st.frag, maxDelta: 200, max: 10 })]);
      if (id !== search || !detail.isConnected) return;
      st.res = a; st.an = b; msg(a.libs ? t("lib.results", { n: a.results.length, ms: Math.round(performance.now() - t0) }) : "");
      // no identity candidate: the analogs open first
      if (a.libs && (!a.results.length || st.tab === "an") && b && b.results.length) { st.tab = "an"; st.sel = { k: "an", i: 0 }; }
    } catch (e) { if (id !== search || !detail.isConnected) return; st.res = null; msg(t("lib.error", { message: /** @type {Error} */ (e).message })); }
    showVerdict(V); showList(V); showDetail(V);
  };
  thrBind(d, () => { showVerdict(V); });
  $("#lw-go").onclick = run;
  ["#lw-prec", "#lw-tol", "#lw-frag"].forEach(id => { const i = $(id); i.onkeydown = (/** @type {KeyboardEvent} */ e) => { if (e.key === "Enter") { i.blur(); i.focus(); if (i.getAttribute("aria-invalid") !== "true") run(); } }; });   // the blur lets the gate refuse first
  ["#lw-tol", "#lw-frag"].forEach(id => { $(id).onchange = () => { if (st.res) run(); }; });
  dlBind(V);
  if (!d.open) d.showModal();
  showList(V);
  const redraw = () => { if (d.open && selOf(st)) showDetail(V); };
  if (!(/** @type {any} */ (d))._ro) /** @type {any} */ (d)._ro = FRAME.ro(d, () => { if (/** @type {any} */ (d)._redraw) /** @type {any} */ (d)._redraw(); });
  /** @type {any} */ (d)._redraw = redraw;
  if (ctx.p) L.scansOf(ctx.p).then((/** @type {number} */ n) => { if (n !== st.n) { st.n = n; if (st.res) showVerdict(V); } });
  const k = ctx.p ? ctx.p.k : ctx.k;
  if (k != null) J(`api/method?k=${k}`).then((/** @type {any} */ f) => { const sp = f && f.scan_params, lo = sp && sp.ms2 && sp.ms2.window_lo; if (lo > 0) { st.lo = lo; if (st.res) showVerdict(V); } }).catch(() => {});
  if (st.prec) run(); else msg(t("lib.typePrec"));
}

/** «What is it?» of the MS2 spectrum of the panel `p`, or of the peaks `q0` (the remainder of «A − B», spettro-residuo.js) with `p` = `{k}` of the file. */
async function whatIs(/** @type {any} */ p, /** @type {Query} [q0] */ q0) {
  const q = q0 || LIB().queryOf(p);
  if (q && !q0 && !p.avg?.length) q.sid = p.sid ?? p._a?.data?.[0]?.d?.scan?.sid;
  if (!q || !q.peaks.length) return info(t("lib.pickMs2"));
  if (await noLibrary(() => whatIs(p, q0))) return;
  showQuery(q, q0 ? { k: p.k } : { p });
}
/** Without any loaded library the search windows have nothing to show: «Libraries» opens instead, with a toast that says why. */
async function noLibrary(/** @type {() => unknown} [again] */ again) {
  const L = LIB(); let n = 1;
  try { n = ((await L.call("list")).libs || []).length; } catch (_) { n = 1; }
  if (n) return false;
  toast(t("lib.loadFirstToast")); if (again) L.pending = again; L.open(); return true;
}

// «Identify all the MS2»: the MS2 of each scan are read in blocks of 60 (api/scanbin); the worker answers with the best library entry of each; the scans of
// one precursor (10 ppm) and one peak (RT within 0.2 min) are one row; a row opens «What is it?» of its best scan in the same window, «← All MS²» comes back
const phys = (/** @type {any} */ f) => (f && f.file ? f.file.split("#")[0] : "");
const lvCell = (/** @type {any} */ res) => { const lv = LV().shown(res); return `<span class="lvb ${LV().cls(lv)}" title="${EHt(LV().sentence(lv) + " · " + res.decisive)}">${EHt(LV().tag(lv))}</span>`; };
/** A library name without the adduct some sources append («… M+H», «… [M-H]-»): the adduct has its own field. */
const cleanName = (/** @type {string | undefined} */ n) => String(n || "").replace(/\s+\[?M[+-][A-Za-z0-9]*\]?[+-]?\s*$/, "").trim();
/** Library records with no real name («unknown», «NA», empty): shown only with «Show all». */ const UNNAMED = /^(?:unknown\b.*|n\/?a|null|)$/i;
/** The value a column sorts on. */ const valOf = (/** @type {any} */ x, /** @type {string} */ k) => (k === "rt" ? x.g.rt : k === "prec" ? x.g.prec : k === "name" ? x.g.best.name || "" : k === "ent" ? x.g.best.ent : k === "cos" ? x.g.best.cos : k === "shared" ? x.g.best.shared : k === "int" ? x.int : k === "dprec" ? Math.abs(x.g.best.dprec) : k === "n" ? x.g.n : LV().rank(LV().shown(x.v)));
/** One row of the «Identify all the MS2» table: the MS1 cell has a bar as long as its share of the largest intensity shown. */
function allRow(/** @type {any} */ x, /** @type {number} */ i, /** @type {number} */ sel, /** @type {number} */ top, /** @type {boolean} */ hasK, /** @type {boolean} */ dock) {
  const b = x.g.best, smi = String(b.smiles || ""), f2 = (/** @type {number | null} */ v) => (v != null ? v.toFixed(2) : "");
  const st = smi ? h`<td class="st"><button type="button" class="lw-th" data-smi="${smi}" aria-label="${t("lw.th.aria", { name: b.name || "" })}"><span aria-hidden="true">…</span></button></td>` : h`<td class="st">–</td>`;
  const sub = h`<span class="lw-sub">${raw([b.formula ? fmtFormula(b.formula) : "", EHt(b.type || ""), EHt(b.lib || "")].filter(Boolean).join(" · "))}</span>`;
  const w = x.int != null && top > 0 ? Math.max(2, Math.round(100 * x.int / top)) : 0;
  const ms1 = x.int != null ? h`<td class="num lw-int" style="--w:${w}%">${W_.LIBALL.fInt(x.int)}</td>` : h`<td class="num">–</td>`;
  return h`<tr class="row${i === sel ? " sel" : ""}" tabindex="0" data-i="${i}" title="${raw(t(dock ? "lib.all.dockRow" : "lib.all.openBest"))}"><td class="num">${x.g.rt.toFixed(2)}</td><td class="num">${x.g.prec.toFixed(4)}</td>${raw(st)}<td class="nm" title="${b.ik || ""}">${cleanName(b.name)}${raw(sub)}</td><td class="num">${f2(b.ent)}</td><td class="num">${f2(b.cos)}</td><td class="num">${b.shared != null ? b.shared : ""}</td>${raw(ms1)}<td class="num">${b.dprec != null ? b.dprec.toFixed(1) : ""}</td><td title="${t("lib.all.lvTip", { why: x.v.decisive || "", n: x.g.n })}">${raw(lvCell(x.v))}</td>${raw(hasK ? h`<td class="bg" title="${x.k || ""}">${x.kc || ""}</td>` : "")}</tr>`;
}
const allHead = (/** @type {any} */ so, /** @type {boolean} */ hasK) => thSort("rt", "RT", so, "num") + thSort("prec", "<i>m/z</i>", so, "num") + h`<th scope="col">${raw(t("lw.col.struct"))}</th>` + thSort("name", t("lib.col.name"), so) + thSort("ent", t("lib.col.entropy"), so, "num") + thSort("cos", t("lib.col.cosine"), so, "num") + thSort("shared", t("lib.col.peaks"), so, "num")
  + thSort("int", `<span title="${EHt(t("lib.all.ms1Tip"))}">${t("lib.col.ms1")}</span>`, so, "num") + thSort("dprec", t("lw.col.dppm"), so, "num") + thSort("lv", t("lw.col.level"), so) + (hasK ? h`<th scope="col">${raw(t("lib.all.contaminant"))}</th>` : "");
/** The MS2 of the file as library queries, read in blocks of 60 (api/scanbin) with their DDA targets (api/dda). */
async function readQueries(/** @type {() => number} */ slot, /** @type {number} */ pol, /** @type {(x: string, v: number, m: number) => void} */ say) {
  const dda = await J(`api/dda?k=${slot()}`), tgt = new Map(dda.sid.map((/** @type {any} */ s, /** @type {number} */ i) => [s, dda.tgt[i]])), /** @type {any[]} */ queries = [];
  for (let n = 1, i0 = 0; i0 < n; i0 += 60) {
    const b = typeof scBin === "function" ? await scBin(`api/scanbin?k=${slot()}&i0=${i0}&i1=${i0 + 59}&level=2`) : await J(`api/spectra?k=${slot()}&i0=${i0}&i1=${i0 + 59}&level=2`); n = b.n;
    slot(); // Reject a page returned after the file slots changed.
    for (const s of b.scans) { const pr = tgt.get(s.sid); if (pr && s.mz.length) queries.push({ key: s.sid, rt: s.rt, prec: pr, pol, peaks: s.mz.map((/** @type {number} */ m, /** @type {number} */ j) => [m, s.y[j]]) }); }
    say(t("lib.all.readingN", { i: Math.min(i0 + 60, n), n }), Math.min(i0 + 60, n), n);
  }
  return queries;
}
async function identifyAll(/** @type {number} */ k) {
  const L = LIB(), f = E.files[k]; if (!f) return;
  if (await noLibrary(() => identifyAll(k))) return;
  const file = f.file && W_.DDA?.ms2Item(f), k2 = file?.k;
  if (k2 == null || file.gone || f.gone || E.files[k] !== f || E.files[k2] !== file) return info(t("lib.noMs2"));
  const slot = () => { if (!file || file.gone || E.files[k2] !== file || E.files[k] !== f || f.gone) throw new Error(t("lib.noMs2")); return k2; };
  await loadScript("m:libreria-tutti.js");
  const d = dialog(), $ = (/** @type {string} */ s) => /** @type {any} */ (d.querySelector(s)), DK = W_.LIBALL, tok = (/** @type {any} */ (d)._lwOwn = {}), live = () => /** @type {any} */ (d)._lwOwn === tok;   // the dialog is shared: another run (or «What is it?») takes it over and this one stops writing
  const shell = () => {
    d.innerHTML = head(t("lib.all.title"), h`<span title="${t("lib.all.sub", { ppm: L.profOf(f).v })}">${f.label || f.file}</span>`, `<span class="sm" id="li-st" role="status"></span>${DK.dockBtn(DK.is(d))}`,
      `<label style="justify-content:flex-start"><input type="checkbox" id="li-all"> ${t("lib.all.showAll", { n: 0 })}</label><hr>${thrHtml()}<hr><button type="button" id="lw-libs">${t("lib.libs")}</button>`,
      `<button type="button" id="li-xlsx">Excel</button><button type="button" id="li-mgf">${t("lib.all.exportMgf")}</button><button type="button" id="li-msp">${t("lib.all.exportMsp")}</button>`) + `<div id="li-body" class="lw-left" style="flex:1;min-height:0"></div>`;
    $("#lw-x").onclick = () => d.close(); $("#lw-libs").onclick = () => { d.close(); L.open(); };
    $("#li-dock").onclick = () => { DK.set(d, !DK.is(d)); shell(); if (show) show(); };
  };
  /** @type {(() => void) | null} */ let show = null;
  shell(); if (!d.open) { DK.open(d); shell(); }
  const say = (/** @type {string} */ x, /** @type {number} */ v, /** @type {number} */ m) => { if (!live()) return; $("#li-st").innerHTML = h`${x}${m ? raw(h` <progress max="${m}" value="${v}"></progress>`) : ""}`; };
  try {
    say(t("lib.all.reading"), 0, 1);
    const pint = DK.intensities(slot()), queries = await readQueries(slot, file.polarity === "negative" || f.polarity === "negative" ? -1 : 1, say);
    const t0 = performance.now(); if (!live()) return;
    say(t("lib.all.comparing"), 0, queries.length);
    const r = await L.call("searchAll", { queries, tol: { v: L.profOf(f).v, unit: "ppm" }, frag: 0.01, contEnt: W_.LIVELLI?.thresholds?.().entropy_min, contPeaks: W_.LIVELLI?.thresholds?.().peaks_min_few }, (/** @type {any} */ m) => say(t("lib.all.comparingN", { i: m.read, n: m.total }), m.read, m.total));
    const ms = Math.round(performance.now() - t0), PI = await pint; if (!live()) return; slot();
    if (W_.LISTE) await W_.LISTE.ready(); if (!live()) return;
    // contaminant exclusions (liste.js): candidates whose precursor is a contaminant the student excluded stay out of the list, counted, until «Show»
    let showHid = false, all = false, sel = -1, /** @type {{ watch: (r: ParentNode) => void, stop: () => void } | null} */ lazy = null;
    const so = { key: "rt", dir: 1 }, groups = L.groupRows(r.rows);
    // the MS1 intensity of a row: the highest of the precursor intensities of its scans
    const intOf = (/** @type {any} */ g) => g.rows.reduce((/** @type {number | null} */ a, /** @type {any} */ x) => { const v = PI.get(x.key); return v != null && (a == null || v > a) ? v : a; }, null);
    show = () => {
      const hidOf = (/** @type {any} */ g) => { const c = W_.LISTE ? W_.LISTE.compat(g.prec, f.polarity, UIP.hrPpm) : null; return !!(c && c.hid); };
      const base = groups.map((/** @type {any} */ g) => ({ g, v: L.groupAssess(g), ...DK.bg(g.best, W_.LISTE ? W_.LISTE.textFor(g.prec, f.polarity, UIP.hrPpm) : ""), hid: hidOf(g), int: intOf(g) })).filter((/** @type {any} */ x) => all || (x.v.proposed !== "5" && x.v.proposed !== "0" && !UNNAMED.test(cleanName(x.g.best.name))));
      const nHid = base.filter((/** @type {any} */ x) => x.hid).length, rows = (showHid ? base : base.filter((/** @type {any} */ x) => !x.hid)), hasK = rows.some((/** @type {any} */ x) => x.k);
      rows.sort((a, b) => so.dir * cmp(valOf(a, so.key), valOf(b, so.key)));
      const cnt = nHid ? h`<div class="sm cont-cnt" role="status">${raw(t(showHid ? "cont.cnt.shown" : "cont.cnt", { n: nHid }))} · <button type="button" id="li-chid">${raw(t(showHid ? "cont.hide" : "cont.show"))}</button></div>` : "";
      const top = rows.reduce((m, x) => Math.max(m, x.int || 0), 0), dock = DK.is(d);
      const trs = rows.map((x, i) => allRow(x, i, sel, top, hasK, dock));
      // hundreds of precursors: the rows arrive in chunks while scrolling (always up to the selected one)
      let n = Math.max(CHUNK, Math.ceil((sel + 1) / CHUNK) * CHUNK);
      const body = trs.slice(0, n).join("") || h`<tr><td colspan="14" class="muted">${raw(t("lib.all.noMatch"))}</td></tr>`;
      $("#li-body").innerHTML = h`${raw(cnt)}<div class="lw-tbl" id="li-list"><table><colgroup><col style="width:52px"><col style="width:84px"><col style="width:74px"><col><col style="width:64px"><col style="width:64px"><col style="width:56px"><col style="width:66px"><col style="width:58px"><col style="width:58px">${raw(hasK ? "<col style=\"width:120px\">" : "")}</colgroup>
        <thead><tr>${raw(allHead(so, hasK))}</tr></thead><tbody>${raw(body)}</tbody></table></div>`;
      $("#li-st").textContent = t("lib.all.summary", { q: queries.length, ms, g: groups.length, r: rows.length });
      const ab = $("#li-all"); ab.checked = all; ab.parentElement.lastChild.textContent = " " + t("lib.all.showAll", { n: groups.length }); ab.onchange = () => { all = ab.checked; if (show) show(); };
      const chid = $("#li-chid"); if (chid) chid.onclick = () => { showHid = !showHid; if (show) show(); };
      $("#li-mgf").onclick = () => { $("#lw-dl").removeAttribute("open"); if (W_.WORKFLOW) W_.WORKFLOW.exportQueriesMgf(queries, f); };
      $("#li-msp").onclick = () => { $("#lw-dl").removeAttribute("open"); if (W_.WORKFLOW) W_.WORKFLOW.exportQueriesMsp(queries, f); };
      $("#li-xlsx").onclick = () => { $("#lw-dl").removeAttribute("open"); DK.xlsx(f, rows, groups.length, hasK); };
      const box = $("#li-list");
      sortBind(box, so, () => { if (show) show(); }); rowKeys(box);
      if (lazy) lazy.stop();
      lazy = lazyThumbs(box);
      box.onscroll = () => { if (n < trs.length && box.scrollTop + box.clientHeight > box.scrollHeight - 200) { const tb = box.querySelector("tbody"), n0 = tb.rows.length; tb.insertAdjacentHTML("beforeend", h`${raw(trs.slice(n, n + CHUNK).join(""))}`); n += CHUNK; for (let j = n0; j < tb.rows.length; j++) lazy.watch(tb.rows[j]); } };
      const detail = (/** @type {HTMLElement} */ tr) => {
        sel = Number(tr.dataset.i); const g = rows[sel].g, b = g.best, qq = queries.find(x => x.key === b.key);
        if (!qq) return;
        const back = () => { shell(); if (show) show(); const x = /** @type {HTMLElement | null} */ (d.querySelector(`#li-list tr.row[data-i="${sel}"]`)); if (x) x.focus(); };
        DK.mark(null);
        showQuery({ peaks: qq.peaks, sid: qq.key, prec: qq.prec, pol: qq.pol, f, rt: qq.rt, title: `${f.label || ""} · RT ${Number(qq.rt).toFixed(2)} min` }, { k: k2, nScans: g.n, back, show: () => gotoScan(b.key, d) });
      };
      // docked: a click (or ↑/↓) shows the row's scan in the DDA trio and keeps the table; Enter or a double click opens its candidates
      const choose = async (/** @type {HTMLElement} */ tr) => {
        if (!DK.is(d) || !(await DK.pick(rows[Number(tr.dataset.i)].g.best.key, phys(f)))) return detail(tr);
        sel = Number(tr.dataset.i); box.querySelectorAll("tr.row.sel").forEach((/** @type {HTMLElement} */ x) => x.classList.remove("sel")); tr.classList.add("sel");
      };
      box.addEventListener("keydown", (/** @type {KeyboardEvent} */ e) => { const tr = /** @type {HTMLElement} */ (e.target).closest("tr.row"); if (e.key === "Enter" && tr && DK.is(d) && !/** @type {HTMLElement} */ (e.target).closest(".lw-th")) { e.preventDefault(); e.stopPropagation(); detail(/** @type {HTMLElement} */ (tr)); } }, true);
      box.ondblclick = (/** @type {MouseEvent} */ e) => { const tr = /** @type {HTMLElement | null} */ (/** @type {HTMLElement} */ (e.target).closest("tr.row")); if (tr && DK.is(d)) detail(tr); };
      box.onmouseover = (/** @type {MouseEvent} */ e) => { const tr = /** @type {HTMLElement | null} */ (/** @type {HTMLElement} */ (e.target).closest("tr.row")); if (DK.is(d)) DK.mark(tr ? rows[Number(tr.dataset.i)].g.rt : null, phys(f)); };
      box.onmouseleave = () => DK.mark(null);
      box.onclick = (/** @type {MouseEvent} */ e) => {
        const th = /** @type {HTMLElement | null} */ (/** @type {HTMLElement} */ (e.target).closest(".lw-th"));
        if (th) { e.stopPropagation(); const rw = /** @type {HTMLElement} */ (th.closest("tr.row")); bigStructure(d, th, rw ? String(rows[Number(rw.dataset.i)].g.best.name || "") : ""); return; }
        const tr = /** @type {HTMLElement | null} */ (/** @type {HTMLElement} */ (e.target).closest("tr.row")); if (tr) choose(tr);
      };
    };
    show();
  } catch (e) { if (live()) $("#li-st").innerHTML = h`<span class="err">${/** @type {Error} */ (e).message}</span>`; }
}
function gotoScan(/** @type {string | number} */ sid, /** @type {HTMLDialogElement} */ d) {   // the MS2 panel of the DDA trio shows that scan
  try {
    const s1 = E.panels.find((/** @type {any} */ q) => q.type === "spec" && q.duo != null && q.el), s2 = s1 && E.panels.find((/** @type {any} */ q) => q.id === s1.duo && q.el);
    if (!s2 || !W_.DDA) return toast(t("lib.all.needDda"));
    if (!(W_.LIBALL && W_.LIBALL.is(d))) d.close();       // docked, the table stays beside the panels
    W_.DDA.selectMs2(s2, sid); s2.el.scrollIntoView({ block: "center", behavior: FRAME.behavior() });
  } catch (_) { toast(t("lib.all.cantOpen")); }
}

W_.LIBWIN = { whatIs, identifyAll };
