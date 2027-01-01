// @ts-strict
// XWC: the trace of the DAD at a band of wavelengths, extracted like an XIC. A split button on the TWC/XWC panel and on the UV spectrum: the main part opens
// the band the engine proposes (api/uvpropose: λmax of the strongest UV peak, or of the spectrum in view), Shift adds it to the XWC panel as one more trace
// (`p.xw`, undoable), the arrow opens a popover with λ and bandwidth. Loaded on first use (eventi.js wlCtl, uv-spettro.js, grafici.js); hidden without a matrix.
const T = (/** @type {string} */ k, /** @type {any} */ o = undefined) => I18N.t(k, o);
const g = /** @type {any} */ (window);
const num = (/** @type {string} */ v) => Number(String(v).trim().replace(",", "."));

/** The proposal of file k (window rt0..rt1 or none): {nm, bw, rt, n}, or null when the file has no matrix (the answer is kept per file and window). @param {number} k @param {number[] | null} [w] */
export function propose(k, w) {
  const f = E.files[k];
  if (!f) return Promise.resolve(null);
  const q = w ? `&rt0=${w[0]}&rt1=${w[1]}` : "", m = (f._xwc ||= {});
  return (m[q] ||= fetch(`api/uvpropose?k=${k}${q}`).then(r => r.json()).then(j => j && !j.error && isFinite(j.nm) ? j : null, () => null));
}

/** The files of a panel that can have a matrix (the files of its tab with a DAD, the one of a UV spectrum first). @param {any} p @returns {any[]} */
const dadFiles = p => {
  const fs = (typeof shownFor === "function" ? shownFor(p) : E.files).filter((/** @type {any} */ f) => f && f.pda && !f.gone);
  const own = p.uv ? E.files[p.k] : null;
  return own ? [own, ...fs.filter((/** @type {any} */ f) => f !== own)] : fs;
};
/** The first file of the panel with a matrix, or null. @param {any} p */
async function fileOf(p) {
  for (const f of dadFiles(p)) if (await propose(f.k)) return f;
  return null;
}

/** The XWC panel a Shift adds to: this one if it is an XWC, else the newest XWC of its tab. @param {any} from */
const target = from => from && from.type === "chrom" && from.kind === "pda" && from.mz0 != null ? from
  : [...E.panels].reverse().find((/** @type {any} */ q) => q.type === "chrom" && q.kind === "pda" && q.mz0 != null && q.tab === (from?.tab || E.tab)) || null;
/** The panel a new XWC goes under: the chromatogram of a UV spectrum. @param {any} from */
const anchor = from => from && from.type === "spec" ? E.panels.find((/** @type {any} */ q) => q.id === (from.link || from.src)) || from : from;

/** Opens the band nm0..nm1 of file k, or with `add` puts it in the XWC panel as one more trace. @param {any} from @param {number} nm0 @param {number} nm1 @param {number} k @param {boolean} add */
export async function band(from, nm0, nm1, k, add) {
  const p = add ? target(from) : null;
  if (!p) return (g.UVSPEC ||= await import("./uv-spettro.js")).openWl(anchor(from), nm0, nm1, k);
  if ((p.mz0 === nm0 && p.mz1 === nm1) || (p.xw || []).some((/** @type {number[]} */ b) => b[0] === nm0 && b[1] === nm1)) return p;
  COMMANDS.run("panel.source", p, () => { p.xw = [...(p.xw || []), [nm0, nm1]]; });
  draw(p); uiSave();
  return p;
}
const ends = (/** @type {number} */ nm, /** @type {number} */ bw) => [+(nm - bw / 2).toFixed(1), +(nm + bw / 2).toFixed(1)];

/** The main part of the button: the band the engine proposes for the panel (a UV spectrum: the one of its time window). @param {any} p @param {boolean} add */
export async function press(p, add) {
  const f = await fileOf(p);
  if (!f) return null;
  const w = p.uv && p.r0 != null ? [p.r0, p.r1 ?? p.r0] : p.type === "chrom" && p.sel ? p.sel : null;
  const j = (w && await propose(f.k, w)) || await propose(f.k);
  const [a, b] = ends(j.nm, j.bw);
  return band(p, a, b, f.k, add);
}

/** A file can have a coarser wavelength grid than another. Keep the requested keys for saved windows.
 * @param {any} p @param {any[]} fl */
export async function series(p, fl) {
  const bands = [[p.mz0, p.mz1], ...(p.xw || [])];
  const out = await Promise.all(bands.flatMap((b, i) => fl.map(async f => {
    const d = await getChrom(f.k, "pda", p.flv ?? f.lv, b[0], b[1], null, p.filt, p.ptol);
    const lo = d.nm0 ?? b[0], hi = d.nm1 ?? b[1] ?? lo;
    const nm = lo === hi ? String(lo) : `${lo}–${hi}`;
    return {
      x: d.rt, y: d.y, color: i ? PAL[i % PAL.length] : f.color, dash: [], w: fwidth(f), k: f.k, time: f.time,
      key: `c|${f.k}|pda` + (i ? `|${b[0]}-${b[1]}` : ""), ion: i ? `${b[0]}–${b[1]} nm` : "XWC",
      name: `${f.label} · ${nm} nm`, tid_label: `${nm} nm`, xwcLabel: T("panel.title.pda", { nm }),
      primaryNm: i ? undefined : nm
    };
  })));
  return out.filter(s => s.x.length);
}

/** Refresh the header after drawing, without replacing the focused controls. @param {any} p */
export function refresh(p) {
  const button = p.el?.querySelector('.ctl [data-o="kind"] .can-bt');
  if (button) {
    const v = TITOLI.di({ ...p, title: "" });
    button.textContent = v;
    button.closest("button")?.setAttribute("aria-label", T("canali.kind.aria", { v }));
  }
  const title = p.el?.querySelector(".ttl");
  if (title) {
    title.textContent = TITOLI.di(p);
    title.title = [title.textContent, title.dataset.tip].filter(Boolean).join("\n");
  }
}

// ---------------------------------------------------------------- the popover: λ and bandwidth; Enter opens (Shift+Enter: one more trace), Esc closes
/** @param {any} p @param {HTMLElement} lb the arrow */
export async function pop(p, lb) {
  if (p._xwPop) { close(p); return; }
  const f = await fileOf(p), j = f && await propose(f.k);
  if (!f || !j) return;
  const el = document.createElement("div"); el.className = "sp-pop xb-pop"; el.setAttribute("role", "dialog"); el.setAttribute("aria-label", T("xwc.pop.aria"));
  const field = (/** @type {string} */ k, /** @type {number} */ v, /** @type {string} */ txt) => { const l = document.createElement("label"), i = document.createElement("input"); i.dataset.f = k; i.setAttribute("inputmode", "decimal"); i.autocomplete = "off"; i.value = String(v); l.append(txt + " ", i); return l; };
  const btn = (/** @type {string} */ k, /** @type {string} */ txt) => { const b = document.createElement("button"); b.type = "button"; b.className = "bt"; b.dataset.f = k; b.textContent = txt; return b; };
  const msg = document.createElement("div"), row = document.createElement("div");
  msg.className = "xb-err"; msg.setAttribute("role", "alert"); row.className = "xb-row";
  row.append(btn("go", T("xicbtn.pop.go")), btn("no", T("xicbtn.pop.close")));
  el.append(field("nm", j.nm, T("xwc.pop.nm")), field("bw", j.bw, T("xwc.pop.bw")), msg, row);
  p._xwLb = lb;
  const pr = p.el.getBoundingClientRect(), br = (p.el.contains(lb) ? lb : p.el.querySelector(".hd") || p.el).getBoundingClientRect();   // an arrow in the bar is far from the panel: the popover goes under the header
  p.el.appendChild(el); p._xwPop = el; AZIONI.expanded(p, "xwcl", true); window.CLOSABLE?.add(el, () => close(p), lb);
  el.style.left = Math.max(4, Math.min(br.left - pr.left, p.el.clientWidth - el.offsetWidth - 6)) + "px"; el.style.top = AZIONI.popTop(p, br.bottom) + "px";
  const [fn, fb] = /** @type {HTMLInputElement[]} */ ([...el.querySelectorAll("input")]);
  const apply = (/** @type {boolean} */ add) => {
    const nm = num(fn.value), bw = num(fb.value), okN = isFinite(nm) && nm > 0, okB = isFinite(bw) && bw >= 0;
    fn.setAttribute("aria-invalid", String(!okN)); fb.setAttribute("aria-invalid", String(!okB));
    msg.textContent = okN && okB ? "" : T("xicbtn.pop.bad");
    if (!okN || !okB) { (okN ? fb : fn).focus(); return; }
    close(p); const [a, b] = ends(nm, bw); band(p, a, b, f.k, add);
  };
  el.addEventListener("keydown", e => {
    if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); close(p); }
    else if (e.key === "Enter" && e.target instanceof HTMLInputElement) { e.preventDefault(); apply(e.shiftKey); }
  });
  /** @type {HTMLElement} */ (el.querySelector('[data-f="go"]')).onclick = e => apply(e.shiftKey);
  /** @type {HTMLElement} */ (el.querySelector('[data-f="no"]')).onclick = () => close(p);
  fn.focus(); fn.select();
}
/** @param {any} p */
function close(p) {
  if (!p._xwPop) return;
  p._xwPop.remove(); p._xwPop = null;
  AZIONI.expanded(p, "xwcl", false);
  AZIONI.btn(p, "xwcl")?.focus({ preventScroll: true });          // the arrow that opened it
  p._xwLb = null;
}

/** Whether the split button shows (a file of the panel has a matrix; a TWC-only file gets none): `p._xwHas` @param {any} p @param {boolean} on */
async function show(p, on) {
  const has = on && !!(await fileOf(p));
  p._xwHas = has; AZIONI.refresh({ view: p.type, p });
  if (!has) close(p);
}

/** The XIC button of a chromatogram panel (wlCtl): on a DAD panel the XWC split button (the actions `panel.xic` and `panel.xwcl`, azioni-barra.js), on another kind the plain XIC button. @param {any} p */
export function dress(p) {
  p._xw = true;
  show(p, p.kind === "pda");
}

/** The XWC split button of a UV spectrum (the actions `panel.xwc` and `panel.xwcs`; uv-spettro.js draw). @param {any} p */
export function dressSpec(p) { show(p, true); }
