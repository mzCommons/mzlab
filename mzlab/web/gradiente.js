// @ts-strict
// @ts-noany
// LC gradient (%B) of a file, read-only: from the .dam (the server) or from the file's own method document (method/1); nothing can be typed or imported.
// The model is {source: dam|raw|file, points: [{t, b, flow?, curve?}], run_time?, solvents?}. Classic globals are used as they are (E, J, I18N, EH).
const MODELS = {}, cache = () => FILEMEM.map(MODELS);      // file name -> model | null (what the server answered)
const nameOf = (/** @type {FileAperto} */ f) => f.file.split("#")[0];
/** @param {string} k @param {Bag} [p] */ const T = (k, p) => I18N.t(k, p);


// The pump program of the file's own method document (method/1) as a gradient model, asked after the first chromatogram; null under two %B points.
async function fromMethod(/** @type {FileAperto} */ f) {
  let lc = null;
  await CHROM1.ready;
  try { lc = (((await J("api/metodo?k=" + f.k)) || {}).method || {}).lc; } catch (_) { return null; }
  const pts = ((lc && lc.gradient) || []).filter((/** @type {Bag} */ q) => q.t_min != null && q.B_pct != null).map((/** @type {Bag} */ q) => ({ t: +q.t_min, b: +q.B_pct, ...(q.flow_mL_min != null ? { flow: +q.flow_mL_min } : {}) }));
  return pts.length > 1 ? { source: "file", points: pts, run_time: lc.duration_min != null ? +lc.duration_min : pts[pts.length - 1].t } : null;
}
// The gradient of file f: the .dam first (the server), then the file's own method.
async function get(/** @type {FileAperto} */ f) {
  const n = nameOf(f), kept = cache();
  if (kept.has(n)) return kept.get(n);
  let g = null;
  try { g = (await J("api/gradient?k=" + f.k)).gradient; } catch (_) { /* no gradient */ }
  if (!g) g = await fromMethod(f);
  kept.set(n, g);
  return g;
}
const any = () => [...cache().values()].some(Boolean);
const forget = () => cache().clear();
document.addEventListener("nbreset", () => { forget(); });

// ---- the gradient drawn over a chromatogram: right axis 0-100 %B, ramps, area at 10 %, solid ink line
const PENDING = {};
const filesOf = (/** @type {Bag} */ p) => (typeof shownFor === "function" ? shownFor(p) : []);
const key = (/** @type {GradModel} */ m) => JSON.stringify(m.points);
// the gradients of the files of a panel are fetched once; when one arrives the panels are drawn again
function ensure(/** @type {Bag} */ p) {
  if (onAxis(p)) pressEnsure(p);
  filesOf(p).forEach((/** @type {FileAperto} */ f) => {
    const n = nameOf(f), pending = FILEMEM.map(PENDING); if (f._pre || cache().has(n) || pending.has(n)) return;      // _pre: still read, its method comes with the session
    pending.set(n, true);
    get(f).then(g => { pending.delete(n); if (g && typeof redrawSoon === "function") redrawSoon(); }, () => pending.delete(n));
  });
}
const have = (/** @type {Bag} */ p) => filesOf(p).some((/** @type {FileAperto} */ f) => cache().get(nameOf(f)));
// one curve if the gradients of the shown files are equal, else the one of the current file, with a note
function curve(/** @type {Bag} */ p) {
  const fs = filesOf(p), ms = fs.map((/** @type {FileAperto} */ f) => ({ f, m: cache().get(nameOf(f)) })).filter((/** @type {Bag} */ x) => x.m);
  if (!ms.length) return null;
  const same = ms.every((/** @type {Bag} */ x) => key(x.m) === key(ms[0].m));
  if (same && ms.length === fs.length) return { m: ms[0].m, note: null };
  const cur = ms.find((/** @type {Bag} */ x) => x.f === E.files[E.cur]) || ms[0];
  return { m: cur.m, note: fs.length > 1 ? T("grad.legend.one", { file: cur.f.label }) : null };
}
// {b, flow?, held?} on the straight ramps; before the first point and after the last one the pump holds that %B (held: the value is not in the program)
function at(/** @type {GradModel} */ m, /** @type {number} */ t) {
  const pts = m.points; if (!pts.length) return null;
  const first = pts[0], last = pts[pts.length - 1];
  if (t < first.t) return { b: first.b, ...(first.flow != null ? { flow: first.flow } : {}), held: true };
  if (t > last.t) return { b: last.b, ...(last.flow != null ? { flow: last.flow } : {}), held: true };
  /** @type {{ b: number, flow?: number, held?: boolean } | null} */ let r = null;
  for (let i = 0; i < pts.length - 1; i++) {
    const a = pts[i], b = pts[i + 1]; if (t < a.t || t > b.t) continue;
    const w = b.t === a.t ? 1 : (t - a.t) / (b.t - a.t);
    r = { b: a.b + w * (b.b - a.b) }; if (a.flow != null && b.flow != null) r.flow = a.flow + w * (b.flow - a.flow);
  }
  return r || { b: last.b };
}
// the drawn points: the initial %B from time 0 and the last %B held to the run time (or the axis end, whichever is later)
function full(/** @type {GradModel} */ m, /** @type {number} */ end, start = 0) {
  const pts = m.points.map((/** @type {GradPt} */ q) => ({ t: q.t, b: q.b })); if (!pts.length) return pts;
  if (pts[0].t > start) pts.unshift({ t: start, b: pts[0].b });
  const stop = Math.max(end, m.run_time || 0), last = pts[pts.length - 1];
  if (stop > last.t) pts.push({ t: stop, b: last.b });
  return pts;
}
// 100 %B sits below the top edge, so a plateau at 100 never merges with the frame
const TOPB = 108;
const delayOf = (/** @type {Bag} */ p) => p.gdelay || 0;
function reading(/** @type {Bag} */ p, /** @type {number} */ t) {                                     // the values at time t (programmed and at the column)
  const c = curve(p); if (!c || p.overlay !== "grad") return null;
  const d = delayOf(p), prog = at(c.m, t), col = d ? at(c.m, t - d) : null;
  return prog || col ? { b: prog ? prog.b : null, flow: prog ? prog.flow : null, bcol: col ? col.b : null, held: !!(/** @type {Bag} */ ((d ? col : prog) || {})).held } : null;
}
// the ink colour (black on light, white on dark), always a solid line: colour belongs to files, ions and states (docs/agenti/colori.md)
function colorOf(/** @type {Bag} */ _p) { return css("--ink"); }
// thin and light when it lies over chromatogram traces (a background guide), fuller when the panel shows no trace
const overTraces = (/** @type {Bag} */ a) => !!(a.sr && a.sr.length);
// Right axis box (px from the axis line): 7 px tick + tick labels + gap + the rotated title line + pad. Estimated widths (no canvas), so needR can run before drawing.
const TICK = 7, GAP = 5, PAD = 3, DIGIT = 0.6;
/** @param {string[]} labels @param {number} fontPx @returns {{ r: number, titleX: number }} r = right margin, titleX = title baseline from the axis line */
function rightLayout(labels, fontPx) {
  const tw = labels.reduce((m, s) => Math.max(m, Math.ceil(s.length * DIGIT * fontPx)), 0), left = TICK + tw + GAP;
  return { r: left + Math.ceil(fontPx) + PAD, titleX: left + fontPx * 0.2 };
}
// the rotated title never runs past the axis length: cut with an ellipsis
/** @param {string} s @param {number} maxPx @param {number} fontPx */
function fitTitle(s, maxPx, fontPx) { const n = Math.max(1, Math.floor(maxPx / (DIGIT * fontPx))); return s.length <= n ? s : s.slice(0, Math.max(1, n - 1)) + "\u2026"; }
const gradTicks = ["0", "25", "50", "75", "100"];
function needR(/** @type {Bag} */ p) {
  const z = typeof fz === "function" ? fz() : 1;
  if (p.overlay === "grad" && have(p)) return rightLayout(gradTicks, 12 * z).r;
  if (onAxis(p) && filesOf(p).some((/** @type {FileAperto} */ f) => axisTraces(p, f).length)) { const cs = pressCurves(p); return rightLayout(cs.length ? nice(...pressRange(cs), 5).map(tickText) : ["000"], 12 * z).r; }
  return 0;
}

// ---- the pump pressure over a chromatogram (same right axis as the gradient, one or the other); in bar, every pressure trace of every file
// (two pumps = two traces: none is dropped). Ink like the gradient for one file, the file colours when several files are shown; traces told apart by line width.
const PRESS = new Map();                                     // "file id|i" -> the answer of api/analog
const pressTraces = (/** @type {FileAperto} */ f) => (f.analog || []).filter((/** @type {Bag} */ a) => a.kind === "pressure");
// the same axis holds any other channel of the file (`p.overlay` = "an:<id>": a temperature, a flow, one more UV channel), in its own unit
const onAxis = (/** @type {Bag} */ p) => p.overlay === "press" || String(p.overlay || "").startsWith("an:");
/** the other channels of the files of a panel, one per name @returns {Bag[]} */
const channels = (/** @type {Bag} */ p) => [...new Map(filesOf(p).flatMap((/** @type {FileAperto} */ f) => (f.analog || []).filter((/** @type {Bag} */ a) => a.kind !== "pressure" && a.id)).map((/** @type {Bag} */ a) => [a.id, a])).values()];
const axisTraces = (/** @type {Bag} */ p, /** @type {FileAperto} */ f) => (p.overlay === "press" ? pressTraces(f) : (f.analog || []).filter((/** @type {Bag} */ a) => a.kind !== "pressure" && "an:" + a.id === p.overlay));
const pressHave = (/** @type {Bag} */ p) => filesOf(p).some((/** @type {FileAperto} */ f) => pressTraces(f).length);
function pressEnsure(/** @type {Bag} */ p) {
  filesOf(p).forEach((/** @type {FileAperto} */ f) => axisTraces(p, f).forEach((/** @type {Bag} */ a) => {
    const k = FILEMEM.id(f) + "|" + a.i; if (PRESS.has(k)) return;
    PRESS.set(k, null);
    J(`api/analog?k=${f.k}&i=${a.i}&n=2000`).then((/** @type {Bag} */ d) => { PRESS.set(k, d); if (typeof redrawSoon === "function") redrawSoon(); }, () => PRESS.delete(k));
  }));
}
/** The unit of the first pressure curve: "bar" when the file declares a pressure unit, otherwise the unit the file gives. */
const pressUnit = (/** @type {Bag[]} */ cs) => CANALI.unit(cs[0] && cs[0].d.unit);
const PRESS_W = [1.6, 2.6, 1, 3.4];   // widths of the pump traces of a file (never dashes)
/** @returns {{ f: FileAperto, d: Bag, n: number, many: boolean }[]} n = index of the trace in its file, many = the file has more than one */
const pressCurves = (/** @type {Bag} */ p) => filesOf(p).flatMap((/** @type {FileAperto} */ f) => {
  const ts = axisTraces(p, f);
  return ts.map((/** @type {Bag} */ a, /** @type {number} */ n) => ({ f, d: PRESS.get(FILEMEM.id(f) + "|" + a.i), n, many: ts.length > 1 }));
}).filter((/** @type {Bag} */ x) => x.d && x.d.t.length);
const pressInk = (/** @type {Bag} */ p, /** @type {FileAperto} */ f) => (filesOf(p).length > 1 ? /** @type {string} */ (f.color) : css("--ink"));
const pressName = (/** @type {{ d: Bag, many: boolean }} */ c) => (c.many && c.d.id ? EH(String(c.d.id)) + " " : "");
/** The interval of the axis: from 0 (or the lowest negative value) to a little over the highest one. @returns {[number, number]} */
const pressRange = (/** @type {Bag[]} */ cs) => { let m = 0, lo = 0; cs.forEach((/** @type {Bag} */ c) => c.d.y.forEach((/** @type {number} */ v) => { if (v > m) m = v; else if (v < lo) lo = v; })); return m > lo ? [lo * 1.08, m * 1.08] : [0, 1]; };
const tickText = (/** @type {number} */ v) => String(+v.toPrecision(6));
const axisTitle = (/** @type {Bag} */ p, /** @type {Bag[]} */ cs) => (p.overlay === "press" ? pressUnit(cs) : CANALI.anName(p.overlay.slice(3)) + (pressUnit(cs) ? ` (${pressUnit(cs)})` : ""));
const valueText = (/** @type {Bag} */ p, /** @type {number} */ v) => (p.overlay === "press" ? v.toFixed(0) : String(+v.toPrecision(4)));
/** a UV channel moves with «Align DAD and mass» */
const lag = (/** @type {Bag} */ p) => (window.DISP ? DISP.pdaShift(p) : 0);
/** height of a value on the right axis of the drawn panel */
const yOf = (/** @type {Bag} */ a, /** @type {Bag[]} */ cs) => { const [lo, hi] = pressRange(cs), ph = a.H - M.t - M.b; return (/** @type {number} */ v) => a.H - M.b - (v - lo) / (hi - lo) * ph; };
function drawPress(/** @type {Bag} */ p, /** @type {CanvasRenderingContext2D} */ g, /** @type {Bag} */ a) {
  const cs = pressCurves(p); if (!cs.length) return;
  const { W, H, X } = a, ph = H - M.t - M.b, ticks = nice(...pressRange(cs), 5), Y = yOf(a, cs), sh = lag(p), z = typeof fz === "function" ? fz() : 1, ink = css("--muted");
  g.save(); g.strokeStyle = ink; g.fillStyle = ink; g.lineWidth = 1; g.font = fpx(12); g.textAlign = "left";
  g.beginPath(); g.moveTo(W - M.r + .5, M.t); g.lineTo(W - M.r + .5, H - M.b); g.stroke();
  for (const v of ticks) { g.beginPath(); g.moveTo(W - M.r, Math.round(Y(v)) + .5); g.lineTo(W - M.r + 4, Math.round(Y(v)) + .5); g.stroke(); g.fillText(tickText(v), W - M.r + 7, Y(v) + 3.5 * z); }
  { const fp = 12 * z, ttl = rightLayout(ticks.map(tickText), fp); g.save(); g.translate(W - M.r + ttl.titleX, (M.t + H - M.b) / 2); g.rotate(Math.PI / 2); g.textAlign = "center"; g.fillText(fitTitle(axisTitle(p, cs), ph, fp), 0, 0); g.restore(); }
  g.beginPath(); g.rect(M.l, M.t, W - M.l - M.r, ph); g.clip(); g.lineJoin = "round";
  cs.forEach(({ f, d, n }) => { g.strokeStyle = pressInk(p, f); g.lineWidth = PRESS_W[n % PRESS_W.length] * (overTraces(a) ? 0.65 : 1); g.globalAlpha = overTraces(a) ? 0.7 : 1; g.beginPath(); d.t.forEach((/** @type {number} */ t, /** @type {number} */ i) => (i ? g.lineTo(X(t + sh), Y(d.y[i])) : g.moveTo(X(t + sh), Y(d.y[i])))); g.stroke(); });
  g.restore();
  a.press = true;
}
function pressAt(/** @type {Bag} */ d, /** @type {number} */ t) { if (!d.t.length || t < d.t[0] || t > d.t[d.t.length - 1]) return null; let lo = 0, hi = d.t.length - 1; while (hi - lo > 1) { const m = (lo + hi) >> 1; d.t[m] <= t ? lo = m : hi = m; } return d.y[Math.abs(d.t[lo] - t) <= Math.abs(d.t[hi] - t) ? lo : hi]; }
function hoverPress(/** @type {Bag} */ p, /** @type {number} */ t, /** @type {number} */ py) {
  const a = p._a, cs = pressCurves(p); if (!a || !cs.length) return "";
  const Y = yOf(a, cs), sh = lag(p);
  return cs.map(c => { const v = pressAt(c.d, t - sh); return v != null && Math.abs(Y(v) - py) <= 8 ? `<div><i style="background:${pressInk(p, c.f)}"></i>${pressName(c)}${T("press.read", { t: t.toFixed(2), p: valueText(p, v), u: pressUnit(cs) })}</div>` : ""; }).join("");
}
function draw(/** @type {Bag} */ p, /** @type {CanvasRenderingContext2D} */ g, /** @type {Bag} */ a) {
  if (onAxis(p)) return drawPress(p, g, a);
  const c = p.overlay === "grad" && curve(p); if (!c) return;
  const { W, H, X, x1 } = a, ph = H - M.t - M.b, Y = (/** @type {number} */ v) => H - M.b - v / TOPB * ph, col = colorOf(p), d = delayOf(p), z = typeof fz === "function" ? fz() : 1;
  g.save();
  g.strokeStyle = col; g.fillStyle = col; g.lineWidth = 1; g.font = fpx(12); g.lineJoin = "round"; g.lineCap = "round";
  // the right axis
  g.beginPath(); g.moveTo(W - M.r + .5, M.t); g.lineTo(W - M.r + .5, H - M.b); g.stroke();
  g.textAlign = "left";
  for (const v of [0, 25, 50, 75, 100]) { g.beginPath(); g.moveTo(W - M.r, Math.round(Y(v)) + .5); g.lineTo(W - M.r + 4, Math.round(Y(v)) + .5); g.stroke(); g.fillText(String(v), W - M.r + 7, Y(v) + 3.5 * z); }
  { const fp = 12 * z, ttl = rightLayout(gradTicks, fp); g.save(); g.translate(W - M.r + ttl.titleX, (M.t + H - M.b) / 2); g.rotate(Math.PI / 2); g.textAlign = "center"; g.fillText(fitTitle("%B", ph, fp), 0, 0); g.restore(); }
  g.beginPath(); g.rect(M.l, M.t, W - M.l - M.r, ph); g.clip();
  const trace = (/** @type {number} */ shift, /** @type {number} */ w, /** @type {boolean} */ area) => {
    const pts = full(c.m, x1 - shift, -shift).map(q => [X(q.t + shift), Y(q.b)]);
    g.beginPath(); pts.forEach((/** @type {number[]} */ [x, y], /** @type {number} */ i) => (i ? g.lineTo(x, y) : g.moveTo(x, y)));
    g.lineWidth = w; g.stroke();
    if (area) { g.lineTo(pts[pts.length - 1][0], Y(0)); g.lineTo(pts[0][0], Y(0)); g.closePath(); g.globalAlpha = 0.1; g.fill(); g.globalAlpha = 1; }
  };
  // solid lines: over traces thin and a little light (a background), alone full; programmed = thinner, at the column = full
  const k = overTraces(a) ? 0.55 : 1; g.globalAlpha = overTraces(a) ? 0.7 : 1;
  if (d) { g.globalAlpha *= 0.75; trace(0, 1 * k, false); g.globalAlpha = overTraces(a) ? 0.7 : 1; trace(d, 2 * k, true); }
  else trace(0, 2 * k, true);
  g.restore();
  if (c.note) { g.save(); g.font = fpx(11); g.fillStyle = css("--muted"); g.textAlign = "right"; g.fillText(c.note, W - M.r - 6, M.t + 14 * z); g.restore(); }
  a.grad = true;
}
// the box that follows the mouse near the curve (8 px)
function hover(/** @type {Bag} */ p, /** @type {number} */ t, /** @type {number} */ py) {
  if (onAxis(p)) return hoverPress(p, t, py);
  const r = /** @type {any} */ (reading(p, t)); if (!r) return "";
  const vals = [r.b, r.bcol].filter(v => v != null);
  // always in the chromatogram box (not only near the curve); "held" where the value is outside the program
  return `<div><i style="background:${colorOf(p)}"></i>${T("grad.read", { b: vals.length === 2 ? `${r.b.toFixed(1)} / ${r.bcol.toFixed(1)}` : vals[0].toFixed(1) })}${r.flow != null ? " · " + r.flow.toFixed(2) + " mL/min" : ""}${r.held ? ` <span class="sm" title="${EH(T("grad.held.tip"))}">${T("grad.held")}</span>` : ""}</div>`;
}
const cursorText = (/** @type {Bag} */ p) => { if (onAxis(p)) { const c = pressCurves(p)[0], v = c && p.cur != null ? pressAt(c.d, p.cur - lag(p)) : null; return v != null ? " · " + T("press.read.cursor", { p: valueText(p, v), u: pressUnit([c]) }) : ""; } const r = p.cur != null ? reading(p, p.cur) : null; return r ? " · " + T("grad.read.cursor", { b: /** @type {number} */ (r.bcol != null ? r.bcol : r.b).toFixed(1) }) : ""; };


// the overlays of the chromatogram menu (registry actions/1): the pressure trace and the gradient over the graph;
// a chart whose files have none keeps the entry, grey with the reason (NEEDS gradHere / pressHere: the test is this panel's, done here)
if (typeof AZIONI !== "undefined") {
  /** @param {string} id @param {string} name @param {string} aria @param {(c: any) => boolean} have @param {(c: any) => boolean} kind */
  const over = (id, name, aria, have, kind) => AZIONI.register({ id: "chrom." + id, group: "view", scope: "panel", views: ["chrom", "xic", "mrm"], visible: kind, needs: (/** @type {Bag} */ c) => (have(c) ? "" : id + "Here"),
    checked: (/** @type {Bag} */ c) => c.p.overlay === id,
    name: () => T(name), aria: () => T(aria), run: (/** @type {Bag} */ c) => { COMMANDS.run("spec.display", c.p, () => { c.p.overlay = c.p.overlay === id ? null : id; }); drawSoon(c.p); uiSave(); } });
  over("press", "ctx.chrom.press", "ctx.chrom.press.aria", c => pressHave(c.p), c => !isAnalog(c.p.kind));
  over("grad", "ctx.chrom.grad", "ctx.chrom.grad.aria", c => have(c.p), () => true);
  // any other channel, one row each: only where the files have some
  AZIONI.register({ id: "chrom.channel", group: "view", scope: "panel", views: ["chrom", "xic", "mrm"], iconKey: "gauge", visible: (/** @type {Bag} */ c) => !isAnalog(c.p.kind) && channels(c.p).length > 0, name: () => T("ctx.chrom.channel"),
    submenu: (/** @type {Bag} */ c) => channels(c.p).map(a => { const v = "an:" + a.id, name = CANALI.anName(a.id) + (a.unit ? ` (${a.unit})` : ""); return { name, aria: name, check: c.p.overlay === v,
      run: () => { COMMANDS.run("spec.display", c.p, () => { c.p.overlay = c.p.overlay === v ? null : v; }); ctl(c.p); drawSoon(c.p); uiSave(); } }; }) });
}
window.GRADIENTE = { pressHave, get, any, forget, ensure, have, curve, at, full, reading, draw, hover, needR, rightLayout, fitTitle, cursorText, colorOf };
