// @ts-strict
// @ts-check
"use strict";
// Scan-by-scan walk with the arrow keys (chromatogram cursor -> linked spectrum), as smooth as possible:
//  - a cache of single scans (api/spectra, blocks of at most 60) so a step never waits for the server;
//  - frozen intensity axis of the spectrum while walking (lock button), the y axis only grows;
//  - one spectrum redraw per frame (drawSoon), the cursor line is a thin overlay (cursorLine);
//  - held key = about 15 scans/s, Maiusc = 5 scans, Space = play/pause. Classic script, loaded after explore.js.

// ---- cache of single scans: key = file | level | precursor | scan index (position in the chromatogram of the same selection)
// a scan is two JS arrays of 8 bytes a value: besides the 400 scans, the cache holds at most `maxBytes` (the oldest leave first; a refetch costs one request)
const SC = { m: new Map(), n: new Map(), fl: new Map(), max: 400, maxBytes: 96 << 20 };
const scBytes = s => 8 * ((s.mz ? s.mz.length : 0) + (s.y ? s.y.length : 0) + (s.pmz ? s.pmz.length : 0) + (s.py ? s.py.length : 0)) + 200;
// `fresh` = the scans just stored: they are the newest, so they stay (a visible scan is never evicted by the fetch that brought it)
function scTrim(fresh = 1) {
  let b = 0;
  for (const s of SC.m.values()) b += scBytes(s);
  for (const [k, s] of SC.m) { if (SC.m.size <= fresh || (SC.m.size <= SC.max && b <= SC.maxBytes)) break; SC.m.delete(k); b -= scBytes(s); }
}
const SC_AHEAD = 20;
const scBase = (k, lv, pr) => `${FILEMEM.id(E.files[k])}|${lv}|${pr ?? ""}`;
function scGet(k, lv, pr, i) {
  const key = scBase(k, lv, pr) + "|" + i, v = SC.m.get(key);
  if (v) { SC.m.delete(key); SC.m.set(key, v); }                  // the oldest one is the first to leave
  return v;
}
function scFetch(k, lv, pr, i0, i1) {
  if (E.files[k]?._pre) return Promise.resolve();      // no index yet: scData asks the one scan (tic-provvisorio.js)
  const b = scBase(k, lv, pr), n = SC.n.get(b);
  i0 = Math.max(0, Math.floor(i0)); i1 = Math.floor(i1); if (n != null) i1 = Math.min(i1, n - 1);
  while (i0 <= i1 && SC.m.has(b + "|" + i0)) i0++;
  while (i1 >= i0 && SC.m.has(b + "|" + i1)) i1--;
  if (i0 > i1) return Promise.resolve();
  if (i1 - i0 > 59) i1 = i0 + 59;
  const fk = `${b}|${i0}|${i1}`; if (SC.fl.has(fk)) return SC.fl.get(fk);
  // the block holds centroids only: a level with profile scans (all, or some of them: "mixed") comes from its window request
  const f = E.files[k], md = f?.spectrum_mode === "mixed" ? (lv > 1 ? f.mode2 : f.mode1) : f?.spectrum_mode; if (window.HR && md === "profile" && HR.isHr(f, lv)) return Promise.resolve();
  const q = `k=${k}&i0=${i0}&i1=${i1}&level=${lv}&prec=${prSplit(pr)[0]}${FT(prSplit(pr)[1])}` + MERGE();
  // high resolution: a binary block (m/z float64, intensity float32), not a JSON text of 1-3 MB; any other file keeps the JSON of always
  const pm = (window.HR && f && HR.isHr(f, lv) ? scBin(`api/scanbin?${q}`) : J(`api/spectra?${q}`)).then(j => {
    SC.n.set(b, j.n);
    for (const s of j.scans) SC.m.set(b + "|" + s.i, s);
    scTrim(j.scans.length);
  }).finally(() => SC.fl.delete(fk));
  SC.fl.set(fk, pm); return pm;
}
// api/scanbin: 4 bytes = length of the JSON header, the header {n, scans:[{i, sid, rt, mode, n, np, dec, w}]}, then for each scan peaks (m/z, y) and, for profile, the line (pmz, py).
// m/z are float64; y are int32 of the last decimal (w 4: `dec` decimals, `pdec` for the line) or float64 (w 8), the same numbers as api/spectra
async function scBin(url) {
  const r = await fetch(url);
  if (!r.ok) { let m = new Error(I18N.t("err.http", { status: r.status })); try { const j = await r.json(); if (j && j.error) m = I18N.err(j); } catch (e) { /* not JSON */ } throw m; }
  const buf = await r.arrayBuffer(), hl = new DataView(buf).getUint32(0, true), head = JSON.parse(new TextDecoder().decode(new Uint8Array(buf, 4, hl)));
  let off = 4 + hl;
  // slice: an array view needs an aligned offset
  const arr = (T, n) => { const a = Array.from(new T(buf.slice(off, off + n * T.BYTES_PER_ELEMENT))); off += n * T.BYTES_PER_ELEMENT; return a; };
  const ys = (/** @type {any} */ m, /** @type {number} */ n, /** @type {number} */ dec) => m.w === 8 ? arr(Float64Array, n) : arr(Int32Array, n).map((/** @type {number} */ v) => v / 10 ** dec);
  const scans = head.scans.map(m => { const mz = arr(Float64Array, m.n), y = ys(m, m.n, m.dec), o = { i: m.i, sid: m.sid, rt: m.rt, mode: m.mode, mz, y, no: m.no, filter: m.filter, nl: m.nl, tic: m.tic };
    if (m.np) { o.pmz = arr(Float64Array, m.np); o.py = ys(m, m.np, m.pdec); } return o; });
  return { n: head.n, scans };
}
// the spectrum of scan p.si: from the cache, else one block around it in the direction of the walk, else (any problem) the window request of before
async function scData(p, k) {
  let s = scGet(k, p.level, prk(p.prec, p.filt), p.si);
  if (!s) {
    const back = p._dir < 0;
    await scFetch(k, p.level, prk(p.prec, p.filt), p.si - (back ? 40 : 2), p.si + (back ? 2 : 40)).catch(() => {});
    s = scGet(k, p.level, prk(p.prec, p.filt), p.si);
  }
  if (s && s.mz.length && s.rt >= p.r0 - 1e-6 && s.rt <= p.r1 + 1e-6) return { mz: s.mz, y: s.y, mode: s.mode, pmz: s.pmz, py: s.py, scans: 1, sid: s.sid ?? null, i0: s.i, n: SC.n.get(scBase(k, p.level, prk(p.prec, p.filt))) };
  return getSpec(k, p.r0, p.r1, p.level, prk(p.prec, p.filt), null);
}
// keep the next scans in the cache before they are needed (nothing is waited for)
function scAhead(s) {
  if (s.si == null || (s.bg !== "" && s.bg != null)) return;
  const dir = s._dir || 1;
  const pk = prk(s.prec, s.filt);
  if (SC.m.has(scBase(s.k, s.level, pk) + "|" + (s.si + dir * 12))) return;
  (dir > 0 ? scFetch(s.k, s.level, pk, s.si + 1, s.si + 40) : scFetch(s.k, s.level, pk, s.si - 40, s.si - 1)).catch(() => {});
}

// ---- frozen intensity axis while walking (the m/z axis is always fixed, see drawSpec). s.lock = {ymax, z (zoom when locked), k (file), fresh}; {pending:true} = to be measured at the next draw
/** @type {(...a: any[]) => void} */
function lockStart() { /* the lock never closes by itself (7 Oct 2026, Federico): only the student closes it, with the lock button */ }
// y = the highest peak of +-20 scans in the visible m/z range (from the cache) x 1.12, and it can only grow (no cut peaks)
function lockSync(p, k, x0a, x1a, ymaxA, inRange, one) {
  const lk = p.lock; if (!lk) return null;
  const zk = p.zoom ? p.zoom.join() : "";
  const nb = (lo, hi) => {
    let m = 0;
    if (one) for (let j = p.si - SC_AHEAD; j <= p.si + SC_AHEAD; j++) { const c = SC.m.get(scBase(k, p.level, prk(p.prec, p.filt)) + "|" + j); if (c) c.y.forEach((v, i) => { if (v > m && c.mz[i] >= lo && c.mz[i] <= hi) m = v; }); }
    return m * 1.12;
  };
  if (lk.ymax == null) { Object.assign(lk, { z: zk, k, pending: false, ymax: Math.max(ymaxA, nb(x0a, x1a)) }); return lk; }
  if (lk.k !== k) { lk.k = k; return lk; }
  // zoom changed by the student: new top for the new m/z range
  if (zk !== lk.z) { Object.assign(lk, { z: zk, ymax: Math.max(ymaxA, nb(x0a, x1a)) }); return lk; }
  if (lk.fresh) { lk.fresh = false; lk.ymax = Math.max(lk.ymax, ymaxA, nb(x0a, x1a)); return lk; }
  const need = inRange(x0a, x1a) * 1.12; if (need > lk.ymax) lk.ymax = need;
  return lk;
}
function toggleLock(p) {
  if (p.lock || p.ymaxFix) COMMANDS.run("spec.display", p, () => { p.lock = null; p.ymaxFix = null; });
  else { const a = p._a; p.zoomY = null; p.lock = a ? { ymax: a.ymax, z: p.zoom ? p.zoom.join() : "", k: a.data[0].f.k, fresh: p.si != null } : { pending: true }; }
  AZIONI.refresh({ view: p.type, p }); draw(p); uiSave();
}

/** The box where each file has one trace (owner, 28 Dec 2026): the time alone; the names of the files only with more than two files ticked in the list. Several traces of one file (ions, channels) keep their rows. */
const hovTime = (/** @type {Bag} */ p, /** @type {number} */ x, /** @type {Bag[]} */ rows, /** @type {(s: Bag) => string} */ nm) => `<b>${I18N.t("hov.time", { v: x.toFixed(2) })}</b>` + (tabFiles(p.tab || E.tab).filter((/** @type {Bag} */ f) => f.vis).length < 3 ? "" : rows.slice(0, 8).map((r, k) => { const n = nm(r.s); return `<div${k ? "" : ` class="top" data-i="${p._a.sr.indexOf(r.s)}" style="--tc:${EH(r.s.color)}"`}><i style="background:${r.s.color}"></i>${EH(n.length > 30 ? n.slice(0, 29) + "…" : n)}</div>`; }).join("") + (rows.length > 8 ? `<div class="sm">${I18N.t("tip.more", { n: rows.length - 8 })}</div>` : ""));

// ---- cheap redraws
// several requests in a frame = one drawing; while a drawing is still waiting for its data the next one is remembered (one, not a queue) and made when it ends
function drawSoon(p) {
  if (p._ds) return;
  p._ds = FRAME.next(async () => {
    p._ds = 0; if (p._dr) { p._dq = true; return; }
    p._dr = true; try { await draw(p); } finally { p._dr = false; if (p._dq) { p._dq = false; drawSoon(p); } }
  });
}
// one pace for the held arrow and for Space: STEP_MS between scans on a fixed timetable (not "at least that long since the last frame"), a late frame does not make a burst
const STEP_MS = 66;
const paceDue = (o, now) => { if (now - o.t < STEP_MS) return false; o.t = now - o.t > 4 * STEP_MS ? now : o.t + STEP_MS; return true; };
// Where the hover box goes (panel coordinates): above the point, else below it, else beside it; always clear of the point (a finger covers 44 px of it, so it sits higher), inside the panel,
// and never over the x axis, its numbers and its title (the plot area ends where they start). Left of the box = its x, top = its y.
/** @param {any} p @param {number} px @param {number} py @param {number} tw @param {number} th @returns {[number, number]} */
function tipSpot(p, px, py, tw, th) {
  const a = p._a, cv = p.cv, W = p.el.clientWidth, gap = document.documentElement.classList.contains("ptr-touch") ? 44 : 14;
  const x = cv.offsetLeft + px, y = cv.offsetTop + py, top = cv.offsetTop + 2, bot = cv.offsetTop + a.H - M.b - 2;      // bot: the lowest the box may reach
  const mid = Math.max(2, Math.min(W - tw - 2, x - tw / 2));
  if (y - gap - th >= top) return [mid, y - gap - th];
  if (y + gap + th <= bot) return [mid, y + gap];
  const right = x + gap + tw <= W - 4;
  return [Math.max(2, right ? x + gap : x - gap - tw), Math.max(top, Math.min(bot - th, y - th / 2))];
}
// Drive only the other detector's live spectrum. A nearest-MS-scan snap may
// move the shared line again, but cannot bounce between two MS acquisitions.
/** @param {Pannello} from @param {Pannello} to @param {number} rt */
function syncDetectorSpectrum(from, to, rt) {
  if (from._exp || to._exp || !to._a?.sr?.length || from.tab !== E.tab || fsPanel()) return;
  const sp = E.panels.find((/** @type {Pannello} */ s) => s.type === "spec" && s.link === to.id);
  if (!sp || sp.averageWindow || to.sel) return;
  if (!sp.uv && (from.kind !== "pda" && !isAnalog(from.kind) || to.kind === "pda" || isAnalog(to.kind))) return;
  // Use the recipient's trace/file, never the source scan index. pushLinked
  // applies the PDA shift once and drawSoon coalesces repeated cursor moves.
  const k = nearestFile(to, rt);
  pushLinked(to, rt - NEAR, rt + NEAR, k, true, { step: true });
}

// the vertical cursor of a chromatogram: a thin overlay, not part of the canvas, with a dot on top that can be dragged
function cursorLine(p, broadcast = true) {
  const c = p.cl, a = p._a, h = p.ch, ev = /** @type {any} */ (window.event); if (!c) return;
  if (broadcast && p.type === "chrom") { if (window.TICION) TICION.cursor(p); else if (p.cur != null && (ev?.type === "keydown" && !ev.ctrlKey && !ev.metaKey && !ev.altKey || document.documentElement.classList.contains("ptr-touch"))) loadScript("tic-ion.js").then(() => TICION.cursor(p)); }      // the ion under the TIC, with the keys or a finger
  if (window.PBAR) PBAR.read(p, undefined);      // the panel bar shows the value under the cursor line (keyboard arrows included)
  // one cursor for the linked chromatograms
  if (broadcast && p.tl && Number.isFinite(p.cur) && isLine(p)) tabPanels(p.tab).forEach(q => {
    if (q === p || !q.tl || !isLine(q) || q.cur === p.cur) return;
    q.cur = p.cur;
    cursorLine(q, false);
    syncDetectorSpectrum(p, q, p.cur);
  });
  const bar = () => (typeof BARRE === "undefined" ? null : BARRE); if (bar()) bar().sync(p); else if (p.ints.length) loadScript("barre-maniglie.js").then(() => bar() && bar().sync(p));          // loaded when a window exists
  if (p.type === "map" && a && a.cur !== p.cur) drawSoon(p);      // the line of a map is part of its picture
  if (!a || !a.X || p.type === "spec" || p.type === "map" || p.cur == null || p.cur < a.x0 || p.cur > a.x1) { c.hidden = true; if (h) h.hidden = true; return; }
  // on the pixel of the axis tick (frame() rounds it): a fractional left put the line up to a pixel off the tick, worse on a 2x screen
  const l = p.cv.offsetLeft + Math.round(a.X(p.cur)) + "px", y = p.cv.offsetTop + M.t + "px";      // both read before the writes: one layout
  c.hidden = false; c.style.left = l; c.style.top = y; c.style.height = a.H - M.t - M.b + "px";
  // the peak labels sit in front of the line: it is cut where a label box crosses it
  const gaps = (a.lbls || []).filter((/** @type {any} */ l) => l.etpk && l.w && l.x <= a.X(p.cur) && a.X(p.cur) <= l.x + l.w).sort((u, v) => u.y - v.y);
  c.style.maskImage = c.style.webkitMaskImage = gaps.length ? `linear-gradient(to bottom, ${gaps.map((/** @type {any} */ l) => `#000 ${Math.max(0, l.y - M.t)}px, transparent ${Math.max(0, l.y - M.t)}px, transparent ${l.y + l.h - M.t}px, #000 ${l.y + l.h - M.t}px`).join(", ")})` : "";
  if (!h) return;
  h.hidden = !!p._exp || p.imode === "man" || p.imode === "auto" || p.imode === "idel"; h.style.left = c.style.left; h.style.top = y;
  const sp = E.panels.find((/** @type {any} */ s) => s.type === "spec" && s.link === p.id && s.num), t = sp ? I18N.t("cursor.handle.linked", { rt: p.cur.toFixed(2), n: sp.num }) : I18N.t("cursor.handle"); h.setAttribute("aria-label", t); h.title = t;
  if (a.full) { h.setAttribute("aria-valuemin", a.full[0].toFixed(2)); h.setAttribute("aria-valuemax", a.full[1].toFixed(2)); }
  h.setAttribute("aria-valuenow", p.cur.toFixed(2)); h.setAttribute("aria-valuetext", I18N.t("cursor.handle.value", { rt: p.cur.toFixed(2) }) + (window.GRADIENTE && p.overlay ? GRADIENTE.cursorText(p) : ""));
}

// ---- keys: ← → one scan (Maiusc: five), held = ~15 scans/s, Space = play/pause, Esc = stop, ? = list of the shortcuts
const KEY = { dir: 0, n: 1, t0: 0, t: 0, raf: 0, p: null };
/** @type {any} */ const PLAY = { p: null, dir: 1, sel: null, t: 0, raf: 0 };
// the chromatogram that walks: the active one, or the one a linked spectrum follows (after zooming in the spectrum the arrows still walk)
const walkTarget = (play) => {
  const fp = fsPanel();
  let ap = fp || E.active;                                          // full screen: only that panel can walk
  if (!fp && ap && ap.type === "spec" && ap.link != null) {
    const s = ap; ap = E.panels.find(q => q.id === s.link) || s;
    if (ap !== s && ap.cur == null && !ap.sel && s.r0 != null) ap.cur = (s.r0 + s.r1) / 2;      // the spectrum of the opening or of a reload has a scan, its chromatogram no cursor yet: the walk starts there
  }
  return ap && E.panels.includes(ap) && ap._a && ap._a.sr && (ap.cur != null || (play && ap.sel)) ? ap : null;
};
function playStop() { FRAME.cancel(PLAY.raf); PLAY.raf = 0; PLAY.p = null; }
function playStart(p) {
  const sel = p.sel && p.sel[1] > p.sel[0] ? [p.sel[0], p.sel[1]] : null;
  if (sel && (p.cur == null || p.cur < sel[0] || p.cur > sel[1])) p.cur = sel[0];
  PLAY.p = p; PLAY.dir = 1; PLAY.sel = sel; PLAY.t = 0;     // t = 0: the first step is due at once
  const tick = now => {
    PLAY.raf = 0; const q = PLAY.p; if (!q || S.view !== "data" || !E.panels.includes(q)) return playStop();
    if (paceDue(PLAY, now)) {                                        // ~15 scans per second, like the held arrow
      const sl = PLAY.sel;
      if (sl) { if (PLAY.dir > 0 && q.cur >= sl[1] - 1e-9) PLAY.dir = -1; else if (PLAY.dir < 0 && q.cur <= sl[0] + 1e-9) PLAY.dir = 1; }
      if (!stepScan(q, PLAY.dir, { keepSel: !!sl })) { if (sl) PLAY.dir = -PLAY.dir; else return playStop(); }
    }
    PLAY.raf = FRAME.next(tick);
  };
  PLAY.raf = FRAME.next(tick);
}
function keyLoop() {
  if (KEY.raf) return;
  const tick = now => {
    KEY.raf = 0; if (!KEY.dir || !KEY.p) return;
    if (now - KEY.t0 >= 350 && paceDue(KEY, now)) { if (!stepScan(KEY.p, KEY.dir * KEY.n)) { KEY.dir = 0; return; } }
    KEY.raf = FRAME.next(tick);
  };
  KEY.raf = FRAME.next(tick);
}
// Space on a focused button would also click it on release
document.addEventListener("keyup", e => { if (e.key === " " && PLAY.space) { PLAY.space = false; e.preventDefault(); } });
ESC.registra({ id: "riproduzione", prio: 40, aperto: () => S.view === "data" && (!!PLAY.p || !!KEY.dir), chiudi: () => { playStop(); KEY.dir = 0; } });
const typingNow = () => /INPUT|SELECT|TEXTAREA/.test(document.activeElement?.tagName || "") || !!Q("dialog[open]");
// Space on a button or link outside the panels and the panel bar (a tab's list, a row) activates it; the panel bar always selects a panel, so play must not take the key
const ownKey = (/** @type {EventTarget | null} */ t) => { const el = /** @type {Element | null} */ (t); return !!el?.closest?.("button, a[href], [role=button], summary") && !el.closest("#dpanels, #pbar"); };
document.addEventListener("keydown", e => {
  if (S.view !== "data") return;
  if (!E.files.length || typingNow() || e.ctrlKey || e.metaKey || e.altKey) return;
  // the arrows on a divider between side-by-side panels resize them
  if (/** @type {Element} */ (e.target).closest?.(".arrange-sep")) return;
  // the two toolbars walk their buttons with the arrows; a key already used by its control is not a scan step
  if (e.key !== " " && (e.defaultPrevented || /** @type {Element} */ (e.target).closest?.("#stbar, #pbar"))) return;
  // a table box that scrolls sideways (.qq-scroll, focusable) keeps the arrows: they scroll it
  if (/** @type {Element} */ (e.target).closest?.(".qq-scroll")) return;
  if (e.key === " ") {
    if (ownKey(e.target)) return;
    const ap = walkTarget(true); if (!ap) return;
    e.preventDefault(); PLAY.space = true; if (e.repeat) return;
    if (PLAY.p) playStop(); else playStart(ap);
    return;
  }
  const dir = e.key === "ArrowRight" ? 1 : e.key === "ArrowLeft" ? -1 : 0; if (!dir) return;
  // the MS2 spectrum of a DDA trio is active: arrows = the next / previous MS2
  if (window.DDA && DDA.key(e, dir)) return;
  e.preventDefault();
  // active panel with a cursor: arrows = previous/next scan; otherwise arrows change file
  const ap = walkTarget(false), on = fsPanel() || E.active, sp = on?.type === "spec" ? on : on && !ap ? E.panels.find(q => q.type === "spec" && q.link === on.id) : null;
  if (sp && sp.dda == null && E.files[sp.k]?.no_times) { loadScript("m:banco-scans.js").then(() => /** @type {any} */ (window).BENCH_SCANS.step(sp, dir * (e.shiftKey ? 5 : 1))); return; }
  if (!ap) { if (!fsPanel()) goFile(dir); return; }
  // the automatic repeat of the system is ignored: the loop below paces a held key
  if (e.repeat) return;
  playStop();
  KEY.dir = dir; KEY.n = e.shiftKey ? 5 : 1; KEY.p = ap; KEY.t0 = KEY.t = performance.now();
  if (stepScan(ap, dir * KEY.n)) keyLoop(); else KEY.dir = 0;
});
document.addEventListener("keyup", e => {
  if ((e.key === "ArrowRight" && KEY.dir > 0) || (e.key === "ArrowLeft" && KEY.dir < 0)) KEY.dir = 0;
  // a focused button must not be "clicked" by the Space that started the play
  if (e.key === " " && !ownKey(e.target) && walkTarget(true) && S.view === "data" && !typingNow()) e.preventDefault();
});
addEventListener("blur", () => { KEY.dir = 0; });
document.addEventListener("pointerdown", () => playStop(), true);      // a click or a touch stops the play

