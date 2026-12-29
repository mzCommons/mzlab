// @ts-strict
// Markers of the DDA trio (dda.js): the row of precursor buttons above the Full Scan, the dots ● (this scan) and ○ (another scan) on its peaks, the isolation band and the precursor line on the MS2, and the
// reason an MS2 panel is empty (averaged Full Scan, no MS2 from this scan, outside the m/z zoom, no MS2 in the file). Loaded on the first drawing
// of a DDA Full Scan (loadScript in DDA.decorate); `I` is the inside of DDA (DDA._in). Nothing here names a compound: an MS2 is shown as acquired.
const MARK = 6, NEAR_SHOWN = 0.5;          // minutes: the ▽ of the second state of the markers button
const THIN = 3;                            // px: an isolation window narrower than this is drawn as one thin guide
const T = (/** @type {string} */ k, /** @type {any} */ o = {}) => I18N.t(k, o);
/** A DIA file (the engine's `acq`): its MS2 are isolation windows fragmented cycle after cycle, not ions picked from the Full Scan. @param {Bag | undefined} f */
export const dia = f => !!(f && Array.isArray(f.acq) && f.acq.includes("DIA"));
/** The MS2 among `js` whose isolation window holds m/z `m`: the narrowest, then the one centred closest, last an all-ion one. @param {Bag} I @param {Bag} D @param {Iterable<number>} js @param {number} m */
function holding(I, D, js, m) {
  let k = -1, kw = Infinity, kc = Infinity;
  for (const j of js) {
    const a = D.lo[j], b = D.hi[j]; if (k < 0 && I.allIons(D, j)) k = j;
    if (a == null || b == null || m < a || m > b) continue;
    const w = b - a, c = Math.abs((a + b) / 2 - m);
    if (w < kw || (w === kw && c < kc)) { k = j; kw = w; kc = c; }
  }
  return k;
}

/** The mark of an MS2 on its peak, centred where `flagAt` measures (MARK/2 above `py`): a filled dot for an MS2 of this scan, a hollow one for another scan, a ring around
 * the one shown or under the pointer (read without colour). @param {CanvasRenderingContext2D} g @param {number} x @param {number} py @param {string} col @param {boolean} fill @param {boolean} ring */
function dot(g, x, py, col, fill, ring) {
  const y = py - MARK / 2;
  g.save(); g.fillStyle = g.strokeStyle = col; g.lineWidth = 1.4; g.beginPath(); g.arc(x, y, fill ? 4 : 3.2, 0, 7); fill ? g.fill() : g.stroke();
  if (ring) { g.lineWidth = 1.5; g.beginPath(); g.arc(x, y, 6.5, 0, 7); g.stroke(); }
  g.restore();
}
/** A flag must not sit over the m/z label of its peak: it goes up above that label (up to four times, while it stays inside the plot), else to the side of it,
 * level with the label. The label boxes are in `p._a.lbls` (picchi.js draws them before the markers). @param {Bag} p @param {number} px @param {number} py @returns {[number, number]} */
function clear(p, px, py) {
  const hit = (/** @type {number} */ x, /** @type {number} */ y) => (p._a.lbls || []).find((/** @type {Bag} */ b) => b.m != null && x - MARK - 3 < b.x + b.w && b.x < x + MARK + 3 && y - MARK - 17 < b.y + b.h && b.y < y);
  let y = py;
  for (let n = 0; n < 4; n++) {
    const l = hit(px, y); if (!l) return [px, y];
    if (l.y - 1 - MARK - 17 < M.t) break;                         // no room above the label
    y = l.y - 1;
  }
  const l = hit(px, py); if (!l) return [px, py];
  const wr = p._a.W - M.r, y2 = l.y + l.h - 1, r = l.x + l.w + MARK + 3, lf = l.x - MARK - 3;
  for (const x of [r, lf]) if (x - MARK - 3 >= M.l && x + MARK + 3 <= wr && !hit(x, y2)) return [x, y2];
  return [px, py];
}
/** The text of a flag: a fixed box at the end of the page, above every panel (never cut by the edge of the one it belongs to), beside the pointer, flipped when the room ends. @param {Bag} p @param {string} html @param {MouseEvent} e */
function tipShow(p, html, e) {
  let t = /** @type {HTMLElement | null} */ (document.getElementById("ddatip"));
  if (!t) {
    t = document.createElement("div"); t.id = "ddatip"; t.className = "tip"; t.setAttribute("role", "tooltip");
    t.style.cssText = "position:fixed;margin:0;z-index:2147483000;pointer-events:none;background:var(--panel);color:var(--ink);border:1px solid var(--line);border-radius:6px;box-shadow:0 3px 10px rgba(40,30,10,.18);padding:4px 8px;font-size:12px;white-space:nowrap;max-width:min(32rem,calc(100vw - 16px));overflow:visible";
    document.body.appendChild(t);
  }
  t.innerHTML = html; t.hidden = false;
  const w = t.offsetWidth, h = t.offsetHeight, vw = document.documentElement.clientWidth, vh = document.documentElement.clientHeight;
  let l = e.clientX + 14, tp = e.clientY + 18;
  if (l + w > vw - 4) l = e.clientX - w - 14;                      // no room on the right: on the left of the pointer
  if (tp + h > vh - 4) tp = e.clientY - h - 14;                    // no room below: above it
  t.style.left = Math.max(4, l) + "px"; t.style.top = Math.max(4, tp) + "px";
  p.tip.hidden = true; p.vl.hidden = true;
}
/** The pointer over a flag of panel `p`: the text goes to a box above every panel, over the one the chart's own hover just set (this listener comes after it). @param {Bag} p */
function wire(p) {
  if (p._ddaTip || !p.cv) return; p._ddaTip = true;
  p.cv.addEventListener("mousemove", (/** @type {MouseEvent} */ e) => {
    const r = p.cv.getBoundingClientRect(), x = e.clientX - r.left, y = e.clientY - r.top;
    if (p._a && p._a.markN != null && markLvl(p) <= 1) hover(p, x, y);
    const l = !e.buttons && flagAt(p, x, y);
    if (l && l.tip) tipShow(p, l.tip, e); else tipHide();
    hot(p, l ? (l.fl != null ? l.fl : l.nb[0]) : null);
  });
  p.cv.addEventListener("mouseleave", () => { tipHide(); hot(p, null); });
}
/** The flag under the pointer: when boxes overlap (two flags in rows, a flag beside the m/z label of the next peak) the one whose triangle is closest wins, a numbered ▼
 * before a ▽ on a tie, so the pointer never lands on the peak or label beside it. @param {Bag} p @param {number} x @param {number} y @returns {Bag | undefined} */
function flagAt(p, x, y) {
  let best, bd = Infinity;
  for (const b of p._a?.lbls || []) {
    if ((b.fl == null && !b.nb) || x < b.x || x > b.x + b.w || y < b.y || y > b.y + b.h) continue;
    const d = Math.hypot(x - (b.tx ?? b.x + b.w / 2), y - ((b.ty ?? b.y + b.h) - MARK / 2)) + (b.fl == null ? 0.5 : 0);
    if (d < bd) { best = b; bd = d; }
  }
  return best;
}
const HOVER_PX = 9, HOVER_GRACE = 250;     // px around a peak that show its triangle; ms the triangle waits after the pointer left its zone (time to reach it)
/** The key of a flag box in `p._mk`: the MS2 index of a ▼, "n" and the first MS2 index of a ▽. @param {Bag} l */
const flagKey = l => l.fl != null ? l.fl : "n" + l.nb[0];
/** The triangle of the peak under the pointer (the switch off, or the ▽ of state 1). The triangle stays while the pointer is on it, or in the strip between it and its
 * peak (a triangle pushed aside by its neighbours is some pixels away from the peak, and the next peak must not take over on the way); it leaves 250 ms after the pointer
 * left that zone, so a path across a gap does not drop it. @param {Bag} p @param {number} px @param {number} py */
function hover(p, px, py) {
  const all = (p._a.lbls || []).filter((/** @type {Bag} */ b) => b.fl != null || b.nb), cur = p._mk != null ? all.find((/** @type {Bag} */ b) => flagKey(b) === p._mk) : null;
  const under = flagAt(p, px, py), pkx = (/** @type {Bag} */ b) => b.peakX ?? b.x + b.w / 2;
  const zone = cur && px >= Math.min(cur.x, pkx(cur) - HOVER_PX) - 3 && px <= Math.max(cur.x + cur.w, pkx(cur) + HOVER_PX) + 3 && py >= cur.y - 3 && py <= cur.y + cur.h + 3;
  let k = null;
  if (under && (under.fl != null || under.nb)) k = flagKey(under);                 // what a click here would open is the triangle shown
  else if (zone) k = p._mk;
  else { let bd = HOVER_PX + 1e-9; for (const b of all) { const d = Math.abs(px - pkx(b)); if (d < bd) { bd = d; k = flagKey(b); } } }
  clearTimeout(p._mkT);
  if (k === null && p._mk != null) { p._mkT = setTimeout(() => { p._mk = null; drawSoon(p); }, HOVER_GRACE); return; }
  if (k !== (p._mk ?? null)) { p._mk = k; drawSoon(p); }
}
/** Hides the text of a flag. */
function tipHide() {
  const t = document.getElementById("ddatip"); if (!t) return;
  t.hidden = true;
}
/** The isolation window of the MS2 shown as a band over the Full Scan. Unresolved (under THIN px wide, as at the full m/z range) it is one thin guide at its centre, not a smear of
 * two dashed lines over the peaks; zoomed in, the true edges come back, each only while it is inside the plot. The precursor line stays where the precursor is, dashed
 * as in the MS2 below: a solid one as tall as the plot looks like the largest peak.
 * @param {Bag} p @param {CanvasRenderingContext2D} g @param {(v: number) => number} X @param {number} W @param {number} lo @param {number} hi @param {number | null} t */
function isoBand(p, g, X, W, lo, hi, t) {
  const ac = css("--accent"), l = M.l, r = W - M.r, x0 = X(lo), x1 = X(hi), a = Math.max(l, x0), b = Math.min(r, x1), top = M.t, bot = p._a.H - M.b;
  if (!(b >= a) || x1 < l || x0 > r) return;
  g.save(); g.strokeStyle = ac; g.fillStyle = ac; g.lineWidth = 1;
  p._a.iso = x1 - x0 < THIN ? "guide" : "band";                // the tests read it
  const own = t != null && X(t) >= l && X(t) <= r;             // the precursor has its own line: unresolved, one line is enough
  if (x1 - x0 < THIN) { if (!own) { const c = (x0 + x1) / 2; g.setLineDash([4, 3]); g.globalAlpha = 0.45; g.beginPath(); g.moveTo(c, top); g.lineTo(c, bot); g.stroke(); } }
  else {
    g.globalAlpha = 0.10; g.fillRect(a, top, b - a, bot - top); g.globalAlpha = 1; g.setLineDash([4, 3]); g.beginPath();
    for (const x of [x0, x1]) if (x >= l && x <= r) { g.moveTo(x, top); g.lineTo(x, bot); }
    g.stroke();
  }
  if (own) { g.globalAlpha = 1; g.setLineDash([2, 3]); g.beginPath(); g.moveTo(X(t), top); g.lineTo(X(t), bot); g.stroke(); }
  g.restore();
}
/** The Full Scan: a flag over every peak that started an MS2 (only when the panel shows ONE scan), the isolation band of the chosen MS2.
 * @param {Bag} I @param {Bag} p @param {CanvasRenderingContext2D} g @param {(v: number) => number} X @param {(v: number) => number} Y @param {number} W @param {Bag} c */
export function full(I, p, g, X, Y, W, c) {
  const s2 = I.byId(p.duo), d0 = c.d0, f = c.files[0], D = I.ready(f.k);
  if (!D && f && (f.dda || dia(f))) I.preload(f.k).then(() => { if (I.ready(f.k)) drawSoon(p); });
  wire(p); p._a.flags = []; p._a.ddaWhy = why0(I, p, D, d0, f);
  if (s2 && s2.sid == null && s2.ion == null && !(s2.avg && s2.avg.length) && s2._why !== p._a.ddaWhy) drawSoon(s2);        // the empty MS2 panel says the reason of THIS view
  if (D && D.sid.length && p.r0 != null) {                      // the «N MS²» button: the MS2 of the scan(s) shown, from the engine
    const wk = `${f.k}|${p.r0}|${p.r1}`;
    if (p._dwk !== wk) { p._dwk = wk; p._dw = null; I.win(f.k, p.r0, p.r1).then((/** @type {Bag} */ w) => { if (p._dwk === wk) { p._dw = w; drawSoon(p); } }, () => {}); }
    if (window.DDAELENCO) { window.DDAELENCO.sync(I, p, p._dw, p._a.ddaWhy); window.DDAELENCO.tri(I.byId(p.link)); } else loadScript("m:dda-elenco.js").then(() => drawSoon(p), () => {});
  }
  if (!s2 || !D) return;
  if (dia(f)) { noRow(p); p._a.markN = 0; diaBand(p, g, X, D, s2); return; }          // windows, not ions: no flag claims a peak, the band of the chosen window stays
  if (d0.scans !== 1 || d0.sid == null) { if (p._dw) averaged(I, p, g, X, Y, D, d0, f, s2); return; }
  const kids = D.byParent.get(d0.sid) || [], q2 = HR.prof(E.files[s2.k], 2);
  const ac = css("--accent"), tol = (/** @type {number} */ mz) => I.tolOf(f, mz), here = s2.sid != null ? D.idx.get(s2.sid) : null;
  if (here != null && D.parent[here] === d0.sid && D.lo[here] != null) {          // band of the isolation window of the chosen MS2 when its parent is this scan
    isoBand(p, g, X, W, D.lo[here], D.hi[here], D.tgt[here] ?? D.prec[here]);
  }
  const near = nearby(I, p, D, d0, f, kids);
  autoPick(I, p, s2, d0, kids, near);
  p._a.markN = kids.length + near.size;
  const lvl = markLvl(p), seen = (/** @type {number | string} */ k, /** @type {number} */ need = 1) => lvl >= need || p._mk === k;           // the triangles of the peak under the pointer only, unless the switch is on (▼ from state 1, ▽ from state 2)
  g.save();
  const muted = css("--muted"), rt0 = D.ms1.rt[D.ms1pos.get(d0.sid)];
  // every flag is an ion that was fragmented (isotopes included): none is dropped. Peaks closer than a flag is wide get their flags in rows, the numbered ones keep the
  // lowest row; a hairline joins a raised flag to its peak
  const ROW = MARK + 4, occ = /** @type {{ x: number, y: number }[]} */ ([]);
  const spot = (/** @type {number} */ peakX, /** @type {number} */ y0) => {
    let best = clear(p, peakX, y0);
    for (let r = 0; r < 6; r++) {
      const [x, y] = clear(p, peakX, y0 - r * ROW); if (y < M.t + MARK + 4) break;
      best = [x, y]; if (!occ.some(o => Math.abs(o.x - x) < 2 * MARK + 1 && Math.abs(o.y - y) < ROW)) break;
    }
    occ.push({ x: best[0], y: best[1] }); return best;
  };
  const anchor = (/** @type {number} */ y) => Math.max(M.t + MARK + 10, Math.min(Y(Math.min(y, p._a.ymax)), p._a.H - M.b)) - 4;      // above the peak, at the top edge when the peak is cut
  const stem = (/** @type {number} */ peakX, /** @type {number} */ px, /** @type {number} */ py, /** @type {number} */ y0) => {
    if (y0 - py < ROW / 2) return;
    g.save(); g.strokeStyle = muted; g.lineWidth = 0.8; g.beginPath(); g.moveTo(px, py + 1); g.lineTo(peakX, y0 + 3); g.stroke(); g.restore();
  };
  const own = kids.map((/** @type {number} */ j) => {                       // numbered flags first: they take the lowest row
    const m = D.tgt[j] ?? D.prec[j]; if (m == null || m < p._a.x0 || m > p._a.x1) return null;
    const tm = tol(m); let y0 = 0;
    for (let i = lowerIdx(d0.mz, m - tm * 1.001 - 1e-9); i < d0.mz.length && d0.mz[i] <= m + tm * 1.001 + 1e-9; i++) if (Math.abs(d0.mz[i] - m) <= tm && d0.y[i] > y0) y0 = d0.y[i];      // the peaks inside the tolerance (m/z is ascending), the exact test kept
    const base = anchor(y0); return { px0: X(m), base, at: spot(X(m), base) };
  });
  const win = lvl >= 2 ? NEAR_SHOWN : I.NEAR_MIN;                // state 2 shows only the ▽ of the scans this close in time; the hover still reaches the wider ±NEAR_MIN list
  p._a.nearN = 0;                                                  // the ▽ drawn (the tests read it)
  [...near].sort((u, v) => u[0] - v[0]).forEach(([jj, all]) => {
    const chosen = here != null && all.includes(here);                  // the MS2 shown comes from another scan: its ▽ stays, boxed, whatever the switch
    const idxs = all.filter((/** @type {number} */ i) => i === here || Math.abs(D.rt[i] - rt0) <= win + 1e-9).sort((/** @type {number} */ a, /** @type {number} */ b) => Math.abs(D.rt[a] - rt0) - Math.abs(D.rt[b] - rt0));   // the closest in time first, as a click on the peak
    if (!idxs.length) return;
    const peakX = X(d0.mz[jj]), base = anchor(d0.y[jj]), [px, py] = spot(peakX, base);
    if (chosen || seen("n" + idxs[0], 2)) {
      p._a.nearN++;
      dot(g, px, py, muted, false, chosen || p._mk === "n" + idxs[0]);
      stem(peakX, px, py, base);
    }
    const tip = T("dda.near.line", { n: idxs.length, min: win });
    p._a.lbls.push({ peakX, nb: idxs, ion: D.name[idxs[0]], x: px - 14, y: py - MARK - 18, w: 28, h: MARK + 24, tip, tx: px, ty: py });
  });
  kids.forEach((/** @type {number} */ j, /** @type {number} */ n) => {
    const o = own[n]; if (!o) return;
    const m = D.tgt[j] ?? D.prec[j], { px0, base } = o, [px, py] = o.at;
    const chosen = j === here;
    if (seen(j) || chosen) { dot(g, px, py, ac, true, chosen || p._mk === j); stem(px0, px, py, base); }
    const tip = `<b>${T("dda.kid.title", { i: n + 1, n: kids.length })}</b><span class="sm"> · ${T("dda.kid.prec", { prec: (D.name[j] ?? m).toFixed(q2.dec) })}${D.named && D.prec[j] != null && D.named[j] !== D.prec[j] ? " · " + T("dda.ionOutside", { mz: D.prec[j].toFixed(q2.dec) }) : ""}${D.act[j] ? " · " + D.act[j] : ""}${D.ce[j] != null ? " · " + (D.nce ? "NCE " + I.fmt1(D.ce[j]) : "CE " + I.fmt1(D.ce[j]) + " eV") : ""}</span>`;
    p._a.flags.push({ j, px, py });
    p._a.lbls.push({ peakX: px0, fl: j, ion: D.name[j], x: px - 14, y: py - MARK - 18, w: 28, h: MARK + 24, tip, tx: px, ty: py });
  });
  g.restore();
  riga(I, p, D, s2, kids.map((/** @type {number} */ j) => ({ j, mz: D.name[j] ?? D.tgt[j] })), [...near.values()].map(l => l.reduce((a, b) => (Math.abs(D.rt[b] - rt0) < Math.abs(D.rt[a] - rt0) ? b : a))), rt0, q2.dec, false);
}
/** The button of MS2 `j` is lit while the pointer is on its dot, and the row moves to it. @param {Bag} p @param {number | null} j */
function hot(p, j) {
  const row = p._row; if (!row || row._hot === j) return;
  row._hot = j;
  for (const c of row.querySelectorAll(".chip")) c.classList.toggle("hot", c.dataset.j === String(j));
  reveal(row.querySelector(".run"), j, "smooth");
}
/** Scrolls the row, never the page, until the button of `j` is inside it. @param {HTMLElement} run @param {number | null | undefined} j @param {ScrollBehavior} behavior */
function reveal(run, j, behavior) {
  const c = j == null ? null : /** @type {HTMLElement | null} */ (run.querySelector(`[data-j="${j}"]`)); if (!c) return;
  if (c.offsetLeft < run.scrollLeft + 24 || c.offsetLeft + c.offsetWidth > run.scrollLeft + run.clientWidth - 24) run.scrollTo({ left: c.offsetLeft - (run.clientWidth - c.offsetWidth) / 2, behavior });
}
/** @param {Bag} p */
export function noRow(p) { if (p._row) { p._row.remove(); p._row = null; drawSoon(p); } }
/** The arrows of a row that holds more buttons than it shows. @param {HTMLElement} row */
function ends(row) {
  const run = /** @type {HTMLElement} */ (row.querySelector(".run")), over = run.scrollWidth > run.clientWidth + 1, l = over && run.scrollLeft > 1, r = over && run.scrollLeft < run.scrollWidth - run.clientWidth - 1;
  const [prev, next] = /** @type {NodeListOf<HTMLButtonElement>} */ (row.querySelectorAll(".arr"));
  prev.hidden = next.hidden = !over; prev.disabled = !l; next.disabled = !r;
}
/** The empty row of a Full Scan: the count (opens the list of dda-elenco.js), the scrolling run between two arrows, the ions fragmented in other scans. @param {Bag} p */
function newRow(p) {
  const row = document.createElement("div");
  row.className = "ms2row"; row.setAttribute("role", "toolbar"); row.setAttribute("aria-label", T("dda.row.label"));
  row.innerHTML = h`<button type="button" class="bt tag" title="${T("dda.row.all")}"></button><button type="button" class="bt arr" aria-label="${T("dda.row.prev")}" title="${T("dda.row.prev")}">‹</button><div class="run"></div><button type="button" class="bt arr" aria-label="${T("dda.row.next")}" title="${T("dda.row.next")}">›</button><select class="near"></select>`;
  const run = /** @type {HTMLElement} */ (row.querySelector(".run")), [prev, next] = /** @type {NodeListOf<HTMLButtonElement>} */ (row.querySelectorAll(".arr"));
  prev.onclick = () => run.scrollBy({ left: -run.clientWidth * 0.8, behavior: "smooth" }); next.onclick = () => run.scrollBy({ left: run.clientWidth * 0.8, behavior: "smooth" });
  run.addEventListener("scroll", () => ends(row), { passive: true });
  run.addEventListener("wheel", e => { if (run.scrollWidth <= run.clientWidth || Math.abs(e.deltaY) <= Math.abs(e.deltaX) || (e.deltaY < 0 ? prev.disabled : next.disabled)) return; e.preventDefault(); run.scrollLeft += e.deltaY; }, { passive: false });
  /** @type {HTMLElement} */ (row.querySelector(".tag")).onclick = e => { if (window.DDAELENCO) window.DDAELENCO.open(p, e.currentTarget); };
  /** @type {HTMLElement} */ (p.el.querySelector(".hd")).after(row);
  drawSoon(p);                                              // the plot lost the height of the row
  return (p._row = row);
}
/** One line of buttons over the Full Scan, one for each MS2 started from the scan(s) shown, in m/z order: the m/z is the button. A click opens it, as a click on its dot.
 * @param {Bag} I @param {Bag} p @param {Bag} D @param {Bag} s2 @param {{ j: number, mz: number, has?: number[] }[]} list @param {number[]} near closest scan of each ion fragmented elsewhere
 * @param {number | null} rt0 @param {number} dec @param {boolean} keep an averaged Full Scan stays as it is */
function riga(I, p, D, s2, list, near, rt0, dec, keep) {
  const row = p._row || newRow(p), run = /** @type {HTMLElement} */ (row.querySelector(".run")), here = s2.sid != null ? D.idx.get(s2.sid) : null;
  const items = [...list].sort((a, b) => a.mz - b.mz), sel = /** @type {HTMLSelectElement} */ (row.querySelector(".near"));
  const key = `${p.k}|${dec}|${items.map(e => e.j)}|${near}`;
  const open = (/** @type {number} */ j, /** @type {Bag} */ o) => I.selectMs2(I.byId(p.duo), D.sid[j], o).then(() => drawSoon(p));
  if (row._key !== key) {
    row._key = key; row._hot = null; run.textContent = "";
    for (const e of items) {
      const c = document.createElement("button"), mz = e.mz.toFixed(dec);
      c.type = "button"; c.className = "bt chip"; c.dataset.j = String(e.j); c.textContent = mz; c.title = T("dda.row.chip", { mz });
      c.onclick = () => open(e.j, { zoom: false, ...(keep ? { parent: false } : {}) });
      c.onpointerenter = c.onfocus = () => { if (p._mk !== e.j) { p._mk = e.j; drawSoon(p); } };
      c.onpointerleave = c.onblur = () => { if (p._mk === e.j) { p._mk = null; drawSoon(p); } };
      run.append(c);
    }
    /** @type {HTMLElement} */ (row.querySelector(".tag")).textContent = T("dda.win.btn", { n: items.length });
    sel.textContent = ""; sel.hidden = !near.length; sel.setAttribute("aria-label", T("dda.row.nearAria"));
    sel.add(new Option(T("dda.row.near", { n: near.length }), ""));
    for (const j of [...near].sort((a, b) => D.name[a] - D.name[b])) sel.add(new Option(`${D.name[j].toFixed(dec)}  (${(D.rt[j] - /** @type {number} */ (rt0)).toFixed(2)} min)`, String(j)));
    sel.onchange = () => { if (!sel.value) return; const j = +sel.value, s = I.byId(p.duo); s.ion = D.name[j]; s._mixed = null; open(j, { parent: false }); };
    run.scrollLeft = 0; row._here = null;
  }
  let on = null;
  for (const c of /** @type {NodeListOf<HTMLElement>} */ (run.querySelectorAll(".chip"))) {
    const e = /** @type {{ j: number, has?: number[] }} */ (items.find(x => String(x.j) === c.dataset.j)), is = e.j === here || !!(here != null && e.has && e.has.includes(D.sid[here]));
    c.setAttribute("aria-pressed", String(is)); if (is) on = e.j;
  }
  sel.value = here != null && near.includes(here) ? String(here) : "";
  if (row._here !== on) { row._here = on; reveal(run, on, "instant"); }
  ends(row);
}
/** The MS2 panel follows the Full Scan like the other linked panels: when the scan shown changes it opens the MS2 of the first precursor of that scan (flag 1),
 * as long as the user has not picked something else (a flag, an arrow, an average, a followed ion: `s2.auto` is then false). A scan with no MS2 empties
 * an automatic panel, so it says why instead of keeping the MS2 of another scan. Only the scan the file opens on takes, with no MS2 of its own, that of its tallest ion fragmented nearby (the ▽), the nearest in time.
 * @param {Bag} I @param {Bag} p @param {Bag} s2 @param {Bag} d0 @param {number[]} kids @param {Map<number, number[]>} near */
function autoPick(I, p, s2, d0, kids, near) {
  // the files of a series often have the same scan numbers: another file in the panel is a new opening
  const file = FILEMEM.id(E.files[p.k]), opening = p._autoOf !== file;
  if (!opening && p._auto === d0.sid) return;
  p._autoOf = file; p._auto = d0.sid;
  const empty = s2.sid == null && !(s2.avg && s2.avg.length);
  if (s2.ion != null || !(empty || s2.auto)) return;
  const D = I.ready(p.k); if (!D) return;
  if (kids.length) { I.selectMs2(s2, D.sid[kids[0]], { parent: false, zoom: false, auto: true }); return; }
  if (opening && near.size) {
    const top = [...near.keys()].reduce((a, b) => (d0.y[b] > d0.y[a] ? b : a)), rt = D.ms1.rt[D.ms1pos.get(d0.sid)];
    const j = /** @type {number[]} */ (near.get(top)).reduce((a, b) => (Math.abs(D.rt[b] - rt) < Math.abs(D.rt[a] - rt) ? b : a));
    I.selectMs2(s2, D.sid[j], { parent: false, zoom: false, auto: true }); return;
  }
  if (s2.auto) { Object.assign(s2, { sid: null, auto: false, title: "MS2", r0: null, r1: null }); ctl(s2); drawSoon(s2); }      // the header too: no ion and no time of the MS2 that went
}
/** The isolation window of the MS2 shown, as a band over the Full Scan of a DIA file (any scan: every cycle has the same windows).
 * @param {Bag} p @param {CanvasRenderingContext2D} g @param {(v: number) => number} X @param {Bag} D @param {Bag} s2 */
function diaBand(p, g, X, D, s2) {
  const j = s2.sid != null ? D.idx.get(s2.sid) : null; if (j == null || D.lo[j] == null || D.hi[j] == null) return;
  const a = Math.max(M.l, X(D.lo[j])), b = Math.min(p._a.W - M.r, X(D.hi[j])); if (!(b > a)) return;
  g.save(); g.globalAlpha = 0.10; g.fillStyle = css("--accent"); g.fillRect(a, M.t, b - a, p._a.H - M.t - M.b); g.restore();
}
/** An averaged Full Scan: a flag over every precursor fragmented from its scans (the groups of /api/dda_window); a click shows the most intense MS2
 * of the precursor and the average stays. @param {Bag} I @param {Bag} p @param {CanvasRenderingContext2D} g @param {(v: number) => number} X
 * @param {(v: number) => number} Y @param {Bag} D @param {Bag} d0 @param {Bag} f @param {Bag} s2 */
function averaged(I, p, g, X, Y, D, d0, f, s2) {
  const gr = p._dw.groups, ac = css("--accent"), all = markOn(p), dec = HR.prof(E.files[s2.k], 2).dec, here = s2.sid != null ? D.idx.get(s2.sid) : null;
  p._a.markN = gr.length;
  g.save();
  gr.forEach((/** @type {Bag} */ q, /** @type {number} */ n) => {
    const m = q.prec; if (m < p._a.x0 || m > p._a.x1) return;
    const best = q.sid[q.pint.reduce((/** @type {number} */ b, /** @type {number | null} */ v, /** @type {number} */ i) => ((v ?? -1) > (q.pint[b] ?? -1) ? i : b), 0)], j = D.idx.get(best);
    if (j == null) return;
    const tm = I.tolOf(f, m); let y0 = 0;
    for (let i = lowerIdx(d0.mz, m - tm); i < d0.mz.length && d0.mz[i] <= m + tm; i++) if (d0.y[i] > y0) y0 = d0.y[i];
    const peakX = X(m), [px, py] = clear(p, peakX, Math.max(M.t + MARK + 10, Math.min(Y(Math.min(y0, p._a.ymax)), p._a.H - M.b)) - 4), chosen = q.sid.some((/** @type {number} */ x) => D.idx.get(x) === here);
    if (all || p._mk === j || chosen) dot(g, px, py, ac, true, chosen || p._mk === j);
    const tip = `<b>${T("dda.grp.title", { i: n + 1, n: gr.length })}</b><span class="sm"> · ${T("dda.grp.line", { prec: m.toFixed(dec), n: q.sid.length })}</span>`;
    p._a.flags.push({ j, px, py });
    p._a.lbls.push({ peakX, fl: j, keep: true, ion: m, x: px - 14, y: py - MARK - 18, w: 28, h: MARK + 24, tip });
  });
  g.restore();
  const best = (/** @type {Bag} */ q) => D.idx.get(q.sid[q.pint.reduce((/** @type {number} */ b, /** @type {number | null} */ v, /** @type {number} */ i) => ((v ?? -1) > (q.pint[b] ?? -1) ? i : b), 0)]);
  riga(I, p, D, s2, gr.map((/** @type {Bag} */ q) => ({ j: best(q), mz: q.prec, has: q.sid })).filter((/** @type {Bag} */ e) => e.j != null), [], null, dec, true);
}
/** Nearby Precursors (Thermo FreeStyle): peaks of this scan fragmented in ANOTHER scan within +-NEAR_MIN min, peak index -> MS2 indices.
 * @param {Bag} I @param {Bag} p @param {Bag} D @param {Bag} d0 @param {Bag} f @param {number[]} kids @returns {Map<number, number[]>} */
function nearby(I, p, D, d0, f, kids) {
  const rt0 = D.ms1.rt[D.ms1pos.get(d0.sid)], flagged = new Set(), near = new Map(), tol = (/** @type {number} */ mz) => I.tolOf(f, mz);
  kids.forEach((/** @type {number} */ j) => { const m = D.tgt[j] ?? D.prec[j]; if (m != null) { const jj = I.nearest(d0.mz, m); if (jj >= 0 && Math.abs(d0.mz[jj] - m) <= tol(m)) flagged.add(jj); } });
  if (rt0 == null) return near;
  const a = lowerIdx(D.rt, rt0 - I.NEAR_MIN), b = lowerIdx(D.rt, rt0 + I.NEAR_MIN + 1e-9);
  for (let i = a; i < b; i++) {
    if (D.parent[i] === d0.sid) continue;
    const m = D.tgt[i] ?? D.prec[i]; if (m == null || m < p._a.x0 || m > p._a.x1) continue;
    const jj = I.nearest(d0.mz, m); if (jj < 0 || Math.abs(d0.mz[jj] - m) > tol(m) || !(d0.y[jj] > 0) || flagged.has(jj)) continue;
    let l = near.get(jj); if (!l) near.set(jj, l = []); l.push(i);
  }
  return near;
}
/** Why the MS2 panel of this Full Scan has nothing to show yet: the text of the empty panel (a pure reading of the data already loaded).
 * @param {Bag} I @param {Bag} p @param {Bag | null} D @param {Bag} d0 @param {Bag} f @returns {string} */
function why0(I, p, D, d0, f) {
  if (!D || !d0) return T("dda.click");
  if (!D.sid.length) return T("dda.why.file");
  if (dia(f)) return T(D.sid.every((/** @type {unknown} */ _, /** @type {number} */ j) => I.allIons(D, j)) ? "dda.dia.all" : "dda.dia.why");
  if (d0.scans !== 1 || d0.sid == null) {                    // an average: how many MS2 started from the Full Scans of its window
    const lo = lowerIdx(D.ms1.rt, p.r0 - 1e-9), hi = lowerIdx(D.ms1.rt, p.r1 + 1e-9); let m = 0;
    for (let i = lo; i < hi; i++) m += (D.byParent.get(D.ms1.sid[i]) || []).length;
    return T(m ? "dda.why.avg" : "dda.why.avg0", { n: d0.scans, m });
  }
  const kids = D.byParent.get(d0.sid) || [];
  if (kids.length) {
    const out = kids.filter((/** @type {number} */ j) => { const m = D.tgt[j] ?? D.prec[j]; return m != null && (m < p._a.x0 || m > p._a.x1); }).length;
    return out === kids.length ? T("dda.why.zoom", { n: out }) : T("dda.click");
  }
  return nearby(I, p, D, d0, f, []).size ? T("dda.why.near") : T("dda.why.none", { min: I.NEAR_MIN });
}
/** The text of an empty MS2 panel: the reason its Full Scan gave at its last drawing. @param {Bag} I @param {Bag} s2 @returns {string} */
export function why(I, s2) {
  const s1 = I.byId(s2.dda), t = (s1 && s1._a && s1._a.ddaWhy) || T("dda.click");
  nav(I, s2); s2._why = t; return t;
}
/** The MS2: a dashed line and a small flag on the peak the instrument chose to fragment (the centre of the isolation window, as the flags of the Full Scan), no text.
 * The «selected ion» of the trailer is the instrument's guess of the monoisotopic peak: it may lie outside the window (the caption then names it, dda.js).
 * @param {Bag} I @param {Bag} p @param {CanvasRenderingContext2D} g @param {(v: number) => number} X @param {(v: number) => number} Y @param {number} W */
export function ms2(I, p, g, X, Y, W) {
  nav(I, p);
  const j = p._scan; if (!j || j.prec == null || p.avg || dia(E.files[p.k])) return;      // a DIA window has no precursor ion: its centre is no peak
  const D = I.ready(p.k), i = D && D.idx.get(p.sid), m = target(D, i, j);
  if (m == null || m < p._a.x0 || m > p._a.x1) return;
  const px = X(m), top = M.t + 6;
  g.save(); g.strokeStyle = g.fillStyle = css("--accent"); g.lineWidth = 1; g.setLineDash([4, 3]); g.beginPath(); g.moveTo(px, p._a.H - M.b); g.lineTo(px, top + MARK); g.stroke(); g.setLineDash([]);
  g.beginPath(); g.moveTo(px - MARK * 0.8, top); g.lineTo(px + MARK * 0.8, top); g.lineTo(px, top + MARK); g.closePath(); g.fill(); g.restore();
}
/** The m/z the instrument isolated for an MS2: the centre of its isolation window, else the selected ion of the scan. @param {Bag | null} D @param {number | null | undefined} i @param {Bag} j */
function target(D, i, j) {
  const t = D && i != null ? D.tgt[i] : null; if (t != null) return t;
  if (j.lo != null && j.hi != null) return (j.lo + j.hi) / 2;
  return (D && i != null ? D.prec[i] : null) ?? j.prec;
}
/** The MS2 of the peak clicked at m/z `m`: one started by the scan shown (the closest precursor), else the closest in time of that ion within
 * ±NEAR_MIN min (`near`), else on an average the most intense of its group (`keep`: the average stays). @param {Bag} I @param {Bag} p @param {number} m
 * @returns {{ j: number, near: boolean, keep: boolean, rt: number } | null} */
export function peak(I, p, m) {
  const f = E.files[p.k], D = f && I.ready(f.k), d0 = p._a && p._a.data && p._a.data[0] && p._a.data[0].d; if (!D || !d0) return null;
  const t = I.tolOf(f, m), off = (/** @type {number} */ j) => { const q = D.tgt[j] ?? D.prec[j]; return q == null ? Infinity : Math.abs(q - m); };
  if (dia(f)) return diaPeak(I, p, D, d0, m);
  if (d0.scans !== 1 || d0.sid == null) {
    const q = p._dw && p._dw.groups.find((/** @type {Bag} */ g) => Math.abs(g.prec - m) <= t); if (!q) return null;
    const best = q.sid[q.pint.reduce((/** @type {number} */ b, /** @type {number | null} */ v, /** @type {number} */ i) => ((v ?? -1) > (q.pint[b] ?? -1) ? i : b), 0)], j = D.idx.get(best);
    return j == null ? null : { j, near: false, keep: true, rt: D.rt[j] };
  }
  const rt0 = D.ms1.rt[D.ms1pos.get(d0.sid)];
  let k = -1; for (const j of D.byParent.get(d0.sid) || []) if (off(j) <= t && (k < 0 || off(j) < off(k))) k = j;
  if (k >= 0) return { j: k, near: false, keep: false, rt: rt0 };
  if (rt0 == null) return null;
  for (let i = lowerIdx(D.rt, rt0 - I.NEAR_MIN); i < D.rt.length && D.rt[i] <= rt0 + I.NEAR_MIN; i++) if (off(i) <= t && (k < 0 || Math.abs(D.rt[i] - rt0) < Math.abs(D.rt[k] - rt0))) k = i;
  return k < 0 ? null : { j: k, near: true, keep: false, rt: rt0 };
}
/** The DIA window holding m/z `m`: of the scan shown, or on an average the window of the scans averaged, its most intense MS2 (the average stays).
 * @param {Bag} I @param {Bag} p @param {Bag} D @param {Bag} d0 @param {number} m @returns {{ j: number, near: boolean, keep: boolean, rt: number } | null} */
function diaPeak(I, p, D, d0, m) {
  if (d0.scans !== 1 || d0.sid == null) {
    const q = p._dw && p._dw.groups.find((/** @type {Bag} */ g) => holding(I, D, g.sid.map((/** @type {number} */ s) => D.idx.get(s)).filter((/** @type {number | undefined} */ j) => j != null), m) >= 0); if (!q) return allAveraged(I, p, D, m);
    const best = q.sid[q.pint.reduce((/** @type {number} */ b, /** @type {number | null} */ v, /** @type {number} */ i) => ((v ?? -1) > (q.pint[b] ?? -1) ? i : b), 0)], j = D.idx.get(best);
    return j == null ? null : { j, near: false, keep: true, rt: D.rt[j] };
  }
  const k = holding(I, D, D.byParent.get(d0.sid) || [], m);
  return k < 0 ? null : { j: k, near: false, keep: false, rt: D.ms1.rt[D.ms1pos.get(d0.sid)] };
}
/** The all-ion MS2 closest to the middle of an averaged Full Scan (the engine groups the MS2 by precursor, and these have none). @param {Bag} I @param {Bag} p @param {Bag} D @param {number} m
 * @returns {{ j: number, near: boolean, keep: boolean, rt: number } | null} */
function allAveraged(I, p, D, m) {
  const mid = (p.r0 + p.r1) / 2; let k = -1;
  for (let i = 0; i < D.ms1.rt.length; i++) {
    if (D.ms1.rt[i] < p.r0 - 1e-9 || D.ms1.rt[i] > p.r1 + 1e-9) continue;
    const j = holding(I, D, D.byParent.get(D.ms1.sid[i]) || [], m);
    if (j >= 0 && (k < 0 || Math.abs(D.rt[j] - mid) < Math.abs(D.rt[k] - mid))) k = j;
  }
  return k < 0 ? null : { j: k, near: false, keep: true, rt: D.rt[k] };
}
/** ‹ i/N › in the header of the MS2 panel (dda-naviga.js, loaded on the first MS2 drawn). @param {Bag} I @param {Bag} p */
function nav(I, p) {
  if (window.DDANAV) window.DDANAV.sync(I, p); else if (p.sid != null) loadScript("m:dda-naviga.js").then(() => drawSoon(p), () => {});
}
window.DDAMARK = { full, ms2, why, peak, dia, tipShow, tipHide, flagAt, hover };
