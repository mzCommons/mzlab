// @ts-nocheck
// «Samples and blank» of an XIC panel (the button after the XIC button of the bar; module, lazy, loaded on the first click by azioni-barra.js).
// One pop-up with three jobs: (1) show the window of the chosen XIC line in every compatible open file and name the files left out, each with its reason;
// (2) overlay one blank of the sample table (the others are hidden, nothing is subtracted); (3) the area of each integrated window of a sample and of the
// blank over the same RT bounds and baseline, and their ratio: the numbers are the engine's (QUALITA.blankRatio, mzlab_core::blank_ratio, the bytes of
// `mzlab-cli peak area --blank`). A blank that is missing or has no area gives no ratio and says why; a ratio is a measure, never a proof of identity.
const G = window;
const T = (k, p = {}) => G.I18N.t(k, p);
let tok = 0;

const live = () => E.files.filter(f => f && !f.gone);
const isBlank = f => G.SAMPLES_DOC.kindOf(f) === "blank";
const keyOf = (f, t) => "x|" + f.k + "|" + t.mz;
const unhide = (p, f, t) => { delete p.hid[keyOf(f, t)]; delete p.hid["t" + t.mz]; };

/** The files that show the lines of this panel, and the others with the reason; the panel follows the bar's file in "selected only" mode (follow). */
function sort(p) {
  const tab = p.tab || E.tab, fol = follow(tab), ok = [], skipped = [];
  for (const f of live()) {
    const why = !scanFiles([f]).length ? "xblank.skip.mrm" : f.kind !== tab ? (f.kind === ESP.ms2 ? "xblank.skip.ms2" : "xblank.skip.tab") : !f.vis ? "xblank.skip.hidden" : fol && f.k !== E.cur ? "xblank.skip.follow" : "";
    if (why) skipped.push({ f, why }); else ok.push(f);
  }
  return { ok, skipped };
}

/** The blank shown now: the one chosen here, else the first blank file with a visible line. */
function chosen(p, blanks) {
  const t0 = p.traces[p._xt || 0];
  if (p._blk != null && blanks.some(f => f.k === p._blk)) return p._blk;
  return t0 ? (blanks.find(f => !p.hid[keyOf(f, t0)]) || {}).k ?? null : null;
}

/** Shows the line of every compatible file for every trace of the panel (one undoable step). */
function extractAll(p) {
  const { ok } = sort(p);
  COMMANDS.run("series.visibility", p, () => { p.hid = p.hid || {}; for (const f of ok) for (const t of p.traces) unhide(p, f, t); });
  ctl(p); draw(p);
}

/** One blank overlaid (k) or none (null): the other blanks are hidden, one undoable step. */
function overlay(p, k) {
  p._blk = k;
  COMMANDS.run("series.visibility", p, () => {
    p.hid = p.hid || {};
    for (const f of live().filter(isBlank)) for (const t of p.traces) { if (f.k === k) unhide(p, f, t); else p.hid[keyOf(f, t)] = true; }
  });
  draw(p);
}

/** The baseline of a record as the engine asks it: [mode (1 zero, 2 line, 3 edges: each trace between its own), line (with 3: the sample's own, a high-resolution peak)]. */
function baseOf(it) {
  if (it.zero || it.bm === "zero") return [1, []];
  if (it.bm === "line" && it.bl) return [2, it.bl];
  return [3, it.base || []];
}

/** The rows of the table: one per integrated window of a sample file, against the blank `bk`. */
async function rows(p, bk) {
  const sr = await seriesOf(p), out = [];
  const recs = (p.ints || []).filter(it => !it.fol && typeof it.key === "string" && it.key.startsWith("x|") && E.files[it.k] && !isBlank(E.files[it.k]));
  for (const it of recs) {
    const s = sr.find(q => q.k === it.k && q.key === it.key), row = { it, file: E.files[it.k].label, a: Math.min(it.a, it.b), b: Math.max(it.a, it.b) };
    out.push(row);
    if (!s) { row.why = "xblank.why.sample"; continue; }
    if (bk == null) { row.why = "xblank.why.noBlank"; continue; }
    const b = sr.find(q => q.k === bk && q.tid === s.tid);
    if (!b) { row.why = "xblank.why.notDrawn"; continue; }
    const base = baseOf(it);
    if (!G.QUALITA) { row.why = "xblank.why.engine"; continue; }
    const txt = await G.QUALITA.blankRatio(s.name, s.x, s.y, row.a, row.b, base[0], base[1], [{ name: b.name, x: b.x, y: b.y }]);
    let v = null; try { v = txt ? JSON.parse(txt) : null; } catch (_) { v = null; }
    if (!v) { row.why = "xblank.why.engine"; continue; }
    const r = v.blanks[0] || {};
    row.area = v.sample.area; row.blankArea = r.area; row.ratio = r.ratio;
    row.reason = r.reason || v.sample.reason || "";
  }
  return out;
}

/** The engine's reason, in words (literal keys: tools/controlla_i18n.py reads them). */
const REASON = () => ({ "blank empty": T("xblank.why.blankEmpty"), "blank invalid": T("xblank.why.blankInvalid"), "blank area is zero or below": T("xblank.why.zero"),
  "sample unavailable": T("xblank.why.sample"), "sample empty": T("xblank.why.sample"), "sample invalid": T("xblank.why.sample"), "ratio overflows": T("xblank.why.overflow") });
const WHY = () => ({ "xblank.why.sample": T("xblank.why.sample"), "xblank.why.noBlank": T("xblank.why.noBlank"), "xblank.why.notDrawn": T("xblank.why.notDrawn"), "xblank.why.engine": T("xblank.why.engine") });

const rt = v => I18N.fix(v, 2);
function table(list) {
  if (!list.length) return h`<p class="xbl-none">${T("xblank.noWindows")}</p>`;
  const R = REASON(), W = WHY();
  const tr = list.map(r => {
    const ratio = r.ratio != null ? h`<td class="num xbl-ratio">${"\u00d7" + I18N.sci(r.ratio, 2)}</td>` : h`<td class="xbl-why" colspan="1" title="${R[r.reason] || W[r.why] || r.reason || ""}">\u2013 ${R[r.reason] || W[r.why] || r.reason || ""}</td>`;
    return h`<tr><th scope="row">${r.file}</th><td class="num">${rt(r.a)}\u2013${rt(r.b)}</td><td class="num">${I18N.sci(r.area, 2)}</td><td class="num">${I18N.sci(r.blankArea, 2)}</td>${raw(ratio)}</tr>`;
  }).join("");
  return h`<div class="qq-scroll"><table class="qq-tab xbl-tab"><thead><tr><th scope="col">${T("xblank.h.file")}</th><th scope="col">${T("xblank.h.rt")}</th><th scope="col">${T("xblank.h.area")}</th><th scope="col">${T("xblank.h.blank")}</th><th scope="col" title="${T("xblank.h.ratio.tip")}">${T("xblank.h.ratio")}</th></tr></thead><tbody>${raw(tr)}</tbody></table></div>`;
}

function close(p) {
  const pop = p._xblPop; if (!pop) return;
  pop.remove(); p._xblPop = p._xblBody = null; tok++;
  AZIONI.expanded(p, "xblk", false); AZIONI.btn(p, "xblk")?.focus({ preventScroll: true });
}

/** Paints (again) the pop-up of panel p. */
async function paint(p) {
  const pop = p._xblBody; if (!pop) return;
  const mine = ++tok, blanks = live().filter(isBlank), { ok, skipped } = sort(p), bk = chosen(p, blanks), t0 = p.traces[p._xt || 0];
  const opts = `<option value=""${bk == null ? " selected" : ""}>${EH(T("xblank.none"))}</option>` + blanks.map(f => `<option value="${f.k}"${f.k === bk ? " selected" : ""}>${EH(f.label)}</option>`).join("");
  const skip = skipped.length ? h`<p class="xbl-h">${T("xblank.skipped", { n: skipped.length })}</p><ul class="xbl-skip">${raw(skipped.map(s => h`<li><b>${s.f.label}</b> ${T(s.why)}</li>`).join(""))}</ul>` : "";
  const win = t0 ? h`<p class="xbl-win"><i>m/z</i> ${I18N.fix(t0.mz - (t0.w ?? p.tol), 2)}\u2013${I18N.fix(t0.mz + (t0.w ?? p.tol), 2)} \u00b7 ${T("xblank.files", { n: ok.length })}</p>` : "";
  pop.innerHTML = h`${raw(win)}<div class="xb-row"><button type="button" class="bt" data-f="all">${T("xblank.all")}</button></div>${raw(skip)}
<label>${T("xblank.blank")} <select data-f="blk" aria-label="${T("xblank.blank.aria")}"${raw(blanks.length ? "" : " disabled")}>${raw(opts)}</select></label>
${raw(blanks.length ? "" : h`<p class="xbl-none">${T("xblank.noBlanks")}</p>`)}<div data-f="tab" role="status" aria-busy="true"></div>`;
  place(p);
  pop.querySelector('[data-f="all"]').onclick = () => { extractAll(p); paint(p); };
  pop.querySelector('[data-f="blk"]').onchange = e => { overlay(p, e.target.value === "" ? null : +e.target.value); paint(p); };
  const list = await rows(p, bk);
  if (mine !== tok || p._xblBody !== pop) return;
  const tb = pop.querySelector('[data-f="tab"]'); tb.innerHTML = table(list); tb.removeAttribute("aria-busy"); place(p);
}

/** The pop-up under its button, kept inside the window (the bar is not in the panel: fixed, called again once the table has its width). */
function place(p) {
  const el = p._xblPop; if (!el) return;
  const br = (AZIONI.btn(p, "xblk") || p.el).getBoundingClientRect(), top = Math.round(br.bottom + 4);
  el.style.top = top + "px"; el.style.maxHeight = Math.max(160, innerHeight - top - 12) + "px";
  el.style.left = Math.max(8, Math.min(Math.round(br.left), innerWidth - el.offsetWidth - 8)) + "px";
}

/** Opens or closes the pop-up under the button. @param {any} p @param {HTMLElement} [b] */
function pop(p, b) {
  if (p._xblPop) { close(p); return; }
  const el = document.createElement("div"); el.className = "sp-pop xb-pop xbl-pop"; el.setAttribute("role", "dialog"); el.setAttribute("aria-label", T("xblank.title"));
  const body = document.createElement("div"); body.className = "xbl-body"; el.append(body); p._xblBody = body;
  document.body.appendChild(el); p._xblPop = el; AZIONI.expanded(p, "xblk", true); G.CLOSABLE?.add(el, () => close(p), AZIONI.btn(p, "xblk"));
  place(p); paint(p).then(() => { if (p._xblPop === el && !el.contains(document.activeElement)) el.querySelector('[data-f="all"]')?.focus({ preventScroll: true }); });
}

G.XICBIANCO = { pop, sort, overlay, extractAll };   // overlay and extractAll also serve the target review (target-review.js)
