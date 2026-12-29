// @ts-strict
// The «N MS²» button of the Full Scan of a DDA trio: how many MS2 started from the scan(s) shown and their list, one row per precursor
// (/api/dda_window, Rust; one row per isolation window in a DIA file). Click, Enter or Space opens the list; ↑ ↓ Home End move, Enter shows the most intense MS2 of the precursor, Esc closes.
// Also «▲ MS²», the switch of the triangles of the MS2 on the chromatogram of the trio (`tri`). Loaded by dda-marcatori.js on the first drawing of a DDA Full Scan; `I` is the inside of DDA. An MS2 is shown as acquired: no compound name.
const T = (/** @type {string} */ k, /** @type {any} */ o = {}) => I18N.t(k, o);

let II = /** @type {Bag | null} */ (null);   // the inside of DDA, given by the last sync: the registry action `panel.ddaw` (azioni-barra.js) opens the list through `open` below

/** The text of the button for the answer of the window (null = not here yet); `why` = the reason of an empty MS2 panel.
 * @param {Bag} I @param {Bag} p @param {Bag | null} w @param {string} why */
export function sync(I, p, w, why) {
  II = I;
  const n = w ? w.n : 0, one = w && w.ms1 === 1, txt = T("dda.win.btn", { n });
  const cut = w && w.pintCut ? ". " + T("dda.win.cut", { n: w.pintCut }) : "";             // past these parents the precursor intensities stay unread
  const tip = (!w ? T("dda.win.wait") : !n ? why : one ? T("dda.win.one") : T("dda.win.avg", { n: w.ms1 })) + (n ? cut : "");
  p._dwUi = { txt, tip, n }; p._dws = true;   // `panel.ddaw` shows its button with this text
  AZIONI.refresh({ view: "spec", p });
}
/** @param {Bag} p @param {boolean} [back] focus returns to the button (Esc, a chosen row) */
function close(p, back = false) {
  const pop = p.el.querySelector(".dw-pop"); if (!pop) return;
  if (p._dwOff) p._dwOff();
  pop.remove();
  AZIONI.expanded(p, "ddaw", false);
  if (back) AZIONI.btn(p, "ddaw")?.focus({ preventScroll: true });
}
/** The list under the button (the run of `panel.ddaw`). @param {Bag} p @param {HTMLButtonElement} b */
export function open(p, b) {
  const I = II; if (!I) return;
  const w = p._dw; if (!w || !w.n) return;
  if (p.el.querySelector(".dw-pop")) { close(p, true); return; }
  const s2 = I.target(p), dec = HR.prof(E.files[s2 ? s2.k : p.k], 2).dec, f = E.files[p.k], D = f && I.ready(f.k), dia = !!(D && window.DDAMARK && window.DDAMARK.dia(f));
  const pop = document.createElement("div");
  pop.className = "sp-pop dw-pop"; pop.setAttribute("role", "listbox"); pop.tabIndex = 0; pop.setAttribute("aria-label", T("dda.win.list", { n: w.n }));
  /** @type {HTMLElement[]} */
  const opts = w.groups.map((/** @type {Bag} */ q, /** @type {number} */ i) => {
    const o = document.createElement("div"), a = minOf(q.rt), z = maxOf(q.rt);
    o.id = `dw${p.id}-${i}`; o.setAttribute("role", "option"); o.setAttribute("aria-selected", "false");
    const j = dia ? D.idx.get(q.sid[0]) : null, win = j != null && D.lo[j] != null && D.hi[j] != null;          // a DIA row names its isolation window: no ion was picked
    o.textContent = win ? T(q.sid.length > 1 ? "dda.win.diaN" : "dda.win.dia1", { i: i + 1, lo: D.lo[j].toFixed(1), hi: D.hi[j].toFixed(1), n: q.sid.length, rt: a.toFixed(2), rt1: z.toFixed(2) })
      : T(q.sid.length > 1 ? "dda.win.rowN" : "dda.win.row1", { i: i + 1, prec: q.prec.toFixed(dec), n: q.sid.length, rt: a.toFixed(2), rt1: z.toFixed(2) });
    o.onclick = () => choose(I, p, q);
    return o;
  });
  let at = 0;
  const move = (/** @type {number} */ i) => { opts[at].setAttribute("aria-selected", "false"); at = Math.max(0, Math.min(opts.length - 1, i)); opts[at].setAttribute("aria-selected", "true"); pop.setAttribute("aria-activedescendant", opts[at].id); opts[at].scrollIntoView({ block: "nearest" }); };
  if (w.pintCut) {                                    // one calm line over the rows, read with the list (a listbox holds only options)
    const note = document.createElement("small"); note.id = `dw${p.id}-cut`; note.setAttribute("aria-hidden", "true");
    note.textContent = T("dda.win.cut", { n: w.pintCut }); pop.append(note); pop.setAttribute("aria-describedby", note.id);
  }
  pop.append(...opts);
  pop.addEventListener("keydown", e => {
    const k = e.key, step = { ArrowDown: at + 1, ArrowUp: at - 1, Home: 0, End: opts.length - 1 }[k];
    if (step != null) move(step);
    else if (k === "Enter" || k === " ") choose(I, p, w.groups[at]);
    else if (k === "Escape") close(p, true);
    else if (k === "Tab") { close(p); return; }
    else return;
    e.preventDefault(); e.stopPropagation();
  });
  const pr = p.el.getBoundingClientRect(), br = (p.el.contains(b) ? b : p.el.querySelector(".hd") || p.el).getBoundingClientRect();   // a button in the bar is far from the panel: the list goes under the header
  pop.style.top = AZIONI.popTop(p, br.bottom) + "px"; pop.style.left = Math.max(8, Math.round(br.left - pr.left)) + "px";
  p.el.append(pop); AZIONI.expanded(p, "ddaw", true); move(0); pop.focus();
  const ac = new AbortController(); p._dwOff = () => ac.abort();
  p._ac.signal.addEventListener("abort", () => ac.abort(), { once: true, signal: ac.signal });   // the panel closing ends the listener too (the floor is Safari 16.4)
  document.addEventListener("pointerdown", e => { const t = /** @type {HTMLElement} */ (e.target); if (!t.closest(".dw-pop") && !t.closest('[data-a="ddaw"], .ms2row .tag')) close(p); }, { capture: true, signal: ac.signal });   // pointerdown: a tap on a plain area of iPad Safari gives no mousedown
}
/** The most intense MS2 of a precursor in the MS2 panel; the Full Scan stays as it is. @param {Bag} I @param {Bag} p @param {Bag} q */
function choose(I, p, q) {
  close(p, true);
  const s2 = I.target(p); if (!s2) return;
  const b = q.pint.reduce((/** @type {number} */ m, /** @type {number | null} */ v, /** @type {number} */ i) => ((v ?? -1) > (q.pint[m] ?? -1) ? i : m), 0);
  I.selectMs2(s2, q.sid[b], { parent: false, zoom: false });
}
/** «▲ MS²» (the action `panel.ms2tri`, first among the buttons of the chromatogram or followed XIC of the trio): shown from now on, its pressed state from the panel.
 * @param {Bag | null} c */
export function tri(c) {
  if (!c || !c.el) return;
  c._tri = true; AZIONI.refresh({ view: c.type, p: c });
}
/** The click of `panel.ms2tri`. @param {Bag} c */
export function flip(c) { COMMANDS.run("spec.display", c, () => { c.ms2tri = !c.ms2tri; }); ctl(c); draw(c); uiSave(); tri(c); }
window.DDAELENCO = { sync, tri, open, flip };
