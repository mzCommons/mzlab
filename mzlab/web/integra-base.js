// @ts-nocheck
// Baseline of an integration: `bm` = "edges" (the line between the edges, also a record without `bm`), "zero" (y = 0) or "line" (`bl` = [t0, y0, t1, y1], a level or two points that may
// cut through the peak). The numbers, and the edges line itself, come from the Rust engine (QUALITA.peakArea, mzlab_core::baseline: signed area, the part under the line apart);
// this file only asks, draws (the part under the line hatched) and moves the two points. Classic script, loaded on demand (loadScript) by grafici.js.
const IB_MODE = { zero: 1, line: 2, edges: 3 }, IB_C = new WeakMap();           // the engine's answer per record (never saved: sessions and undo keep only bm/bl)
// the sum of the samples of the window is in the key: a trace that changes under the record (background correction) is measured again
const ibSum = (s, it) => { let t = 0; for (let i = nearIdx(s.x, Math.min(it.a, it.b)) - 1, e = nearIdx(s.x, Math.max(it.a, it.b)) + 1; i <= e; i++) if (i >= 0 && i < s.y.length) t += s.y[i]; return t; };
const ibKey = (s, it) => [s.key, s.x.length, s.y[0], s.y[s.y.length - 1], ibSum(s, it), it.a, it.b, it.bm, (it.bl || []).join(), ibOnBase(s, it) ? it.base.join() : ""].join("|");
// the measure of the record; until the engine answers: the previous one, or nothing (wait), then the panel is drawn again
function ibArea(p, s, it) {
  ibFloor(s, it);
  const k = ibKey(s, it), c = IB_C.get(it);
  if (c && c.k === k) return c.r;
  const r = c ? { ...c.r, wait: true } : { area: NaN, below: NaN, height: 0, rt: (it.a + it.b) / 2, wait: true };
  IB_C.set(it, { k, r });
  const onBase = ibOnBase(s, it);
  if (window.QUALITA) QUALITA.peakArea(s.x, s.y, it.a, it.b, onBase ? 2 : IB_MODE[it.bm || "edges"], onBase || it.bm === "line" ? ibBl(it) : []).then(t => {
    const e = IB_C.get(it); if (!e || e.k !== k) return;
    const v = t ? JSON.parse(t) : null;
    e.r = v ? { area: v.area, below: v.below, height: v.height, rt: v.rt, clamped: v.clamped || 0, line: v.line } : { area: NaN, below: NaN, height: 0, rt: r.rt, clamped: 0 };
    drawSoon(p);                                                   // one drawing per frame: a batch of windows answers hundreds of times
  });
  return r;
}
// the lowest level of a line on the trace (mzlab_core::baseline::floor): 0, or the lowest point of a trace that goes below zero (a UV baseline drifts under its own zero)
const IB_LOW = new WeakMap();
const ibLow = (/** @type {Record<string, any> | undefined} */ s) => { if (!s) return 0; let v = IB_LOW.get(s.y); if (v === undefined) { v = 0; for (const q of s.y) if (q < v) v = q; IB_LOW.set(s.y, v); } return v; };
// the line as mzlab_core::baseline::Baseline::at has it: the straight line through the two points, held at the lowest level of the trace
const ibRaw = (/** @type {number[]} */ b, /** @type {number} */ t) => { const [t0, y0, t1, y1] = b; return t1 === t0 ? y0 : y0 + (y1 - y0) * (t - t0) / (t1 - t0); };
const ibHeld = (/** @type {Record<string, any> | undefined} */ s, /** @type {number[]} */ b, /** @type {number} */ t) => Math.max(ibRaw(b, t), ibLow(s));
// the two points of a line, a manual anchor or a restored session never sit below that level: put back on it (true when one was moved)
const ibFloor = (/** @type {Record<string, any> | undefined} */ s, /** @type {Record<string, any>} */ it) => {
  let moved = false; const z = ibLow(s);
  if (it.bl) for (const k of [1, 3]) if (!(it.bl[k] >= z)) { it.bl[k] = z; moved = true; }
  if (it.my) for (const e of ["a", "b"]) if (e in it.my && !(it.my[e] >= 0)) { it.my[e] = 0; moved = true; }
  return moved;
};
const ibBl = (it) => (it.bm === "line" ? it.bl : it.base);
// a record measured as the line on its `base` (the automatic HR line, still valid after an edge is dragged, held at the floor where it would dip): one with a `base` and no `bm` (an earlier session) or `edges`
const ibOnBase = (s, it) => !it.zero && !!it.base && (!it.bm || it.bm === "edges");
// the line between the edges is the engine's own (`line` of its answer); 0 until it answers
const ibLine = (it, t, s) => { if (it.bm === "line") return ibHeld(s, it.bl, t); if (s && ibOnBase(s, it)) return ibHeld(s, it.base, t); const c = IB_C.get(it); return c && c.r.line ? ibRaw(c.r.line, t) : 0; };
// the engine measures every record but a zero:true one (the manual window, integra-zero.js)
const ibOwn = (s, it) => !it.zero;
// the base of a record with a `base` at t as its anchors and polygon show it (held at the floor where it dips)
const ibEdgeAt = (s, it, t) => ibHeld(s, it.base, t);
// the end means of the line between the edges are the engine's: peak_area mode 3 on one sample (a == b) answers `line` = [t, mean, t, mean]; asked once per sample, and the panels
// are drawn again when it answers. null until then: a handle waits, it never takes a value of its own. Kept by the samples around it, not by the array: a trace with its background
// subtracted is a new array at every draw, and an answer kept with the array would be asked, and drawn, without end
const IB_EM = new Map();
function ibEnd(s, t) {
  const i = nearIdx(s.x, t), k = [s.key, s.x.length, i, s.x[i], ...s.y.slice(Math.max(0, i - 5), i + 6)].join("|");
  if (IB_EM.has(k)) return IB_EM.get(k);
  if (IB_EM.size > 4000) IB_EM.clear();
  IB_EM.set(k, null);
  if (window.QUALITA) QUALITA.peakArea(s.x, s.y, s.x[i], s.x[i], 3, []).then(r => { const v = r ? JSON.parse(r) : null; if (v) { IB_EM.set(k, v.line[1]); (typeof E !== "undefined" && E.panels || []).forEach(q => { if (q._a) drawSoon(q); }); } });
  return null;
}
// the part under the line: diagonal hatching in the colour of the trace (a pattern, not only a colour)
function ibHatch(g, col) {
  const c = document.createElement("canvas"); c.width = c.height = 8; const h = c.getContext("2d");
  h.strokeStyle = col; h.lineWidth = 1.5; h.beginPath(); h.moveTo(0, 8); h.lineTo(8, 0); h.moveTo(-2, 2); h.lineTo(2, -2); h.moveTo(6, 10); h.lineTo(10, 6); h.stroke();
  return g.createPattern(c, "repeat");
}
// the region between the trace and the line: filled above the line, hatched under it; the line dashed, the two points of a custom line as dots
function ibPaint(g, X, Y, U, s, it, chosen) {
  const i0 = nearIdx(s.x, Math.min(it.a, it.b)), i1 = nearIdx(s.x, Math.max(it.a, it.b)); if (i1 <= i0) return;
  const xa = s.x[i0], xb = s.x[i1], L = t => Y(U(s, ibLine(it, t, s))), big = 1e5;
  const region = () => {                                           // the line below goes back through every sample: where it is held it bends there, as the number counts it
    g.beginPath(); g.moveTo(X(xa), Y(U(s, s.ys[i0])));
    for (let j = i0 + 1; j <= i1; j++) g.lineTo(X(s.x[j]), Y(U(s, s.ys[j])));
    for (let j = i1; j >= i0; j--) g.lineTo(X(s.x[j]), L(s.x[j]));
    g.closePath();
  };
  const side = up => { g.beginPath(); g.moveTo(X(xa) - 1, L(xa)); g.lineTo(X(xb) + 1, L(xb)); g.lineTo(X(xb) + 1, up ? -big : big); g.lineTo(X(xa) - 1, up ? -big : big); g.closePath(); g.clip(); };
  g.save(); side(true); region(); g.globalAlpha = chosen ? 0.5 : 0.28; g.fillStyle = s.color; g.fill(); g.restore();
  g.save(); side(false); region(); g.globalAlpha = chosen ? 0.9 : 0.7; g.fillStyle = ibHatch(g, s.color); g.fill(); g.restore();
  if (chosen) { region(); g.strokeStyle = s.color; g.lineWidth = 2.5; g.stroke(); }
  const t0 = it.bm === "line" ? Math.min(xa, it.bl[0], it.bl[2]) : xa, t1 = it.bm === "line" ? Math.max(xb, it.bl[0], it.bl[2]) : xb;
  g.strokeStyle = s.color; g.lineWidth = 1.2; g.beginPath(); g.moveTo(X(t0), L(t0)); for (let j = i0; j <= i1; j++) if (s.x[j] > t0 && s.x[j] < t1) g.lineTo(X(s.x[j]), L(s.x[j])); g.lineTo(X(t1), L(t1)); g.stroke(); g.setLineDash([]);
  if (it.bm === "line" && !it.snap) for (const k of [0, 2]) {          // two anchors (SIM/MRM) are buttons of integra-estremi.js
    g.beginPath(); g.arc(X(it.bl[k]), L(it.bl[k]), 5, 0, 2 * Math.PI); g.fillStyle = ecss("--panel"); g.fill(); g.lineWidth = 2; g.strokeStyle = s.color; g.stroke();
  }
}
// the two points of a custom line as 24 px buttons over the chart: drag with mouse, finger or pen; ← → one sample (Shift five), ↑ ↓ 1 % of the axis (Shift 10 %)
function ibSync(p) {
  const a = p._a, old = p._bp || []; p._bp = [];
  if (a && a.sr) p.ints.forEach(it => { const s = a.sr.find(q => q.key === it.key); if (s) ibFloor(s, it); });
  const list = a && a.sr && !a.cas && a.X && a.yinv && !p._exp ? p.ints.filter(it => it.bm === "line" && it.bl && !it.snap && a.sr.some(q => q.key === it.key)) : [];
  const left = p.cv.offsetLeft, top = p.cv.offsetTop;               // read once, before the writes
  for (const it of list) for (const k of [0, 2]) {
    const s = a.sr.find(q => q.key === it.key), b = old.shift() || ibButton(p);
    b._it = it; b._k = k; b._s = s; b.dataset.k = String(k / 2); p._bp.push(b);
    const px = a.X(it.bl[k]), py = a.Y(a.U(s, it.bl[k + 1])), out = px < M.l - 2 || px > a.W - M.r + 2 || py < M.t - 2 || py > a.H - M.b + 2;
    b.hidden = out; b.style.left = left + px + "px"; b.style.top = top + py + "px";
    const v = I18N.t("int.base.pt", { n: k / 2 + 1, rt: it.bl[k].toFixed(3), y: I18N.sciE(it.bl[k + 1]) });
    b.setAttribute("aria-label", v); b.title = v; b.setAttribute("aria-valuetext", v); b.setAttribute("aria-valuenow", it.bl[k].toFixed(3));
  }
  old.forEach(n => n.remove());
}
function ibButton(p) {
  const n = document.createElement("button"); n.type = "button"; n.className = "ibp"; n.setAttribute("role", "slider"); p.el.appendChild(n);
  const raw = (s, py) => (p._a.yinv(py) - s.off) * s.sc;          // y on the canvas -> counts of the trace (U is linear: s.off + v / s.sc)
  const put = (t, y0) => { const it = n._it, k = n._k, y = Math.max(ibLow(n._s), y0); it.bl[k] = t; it.bl[k + 1] = y; if (it.lvl) it.bl[1] = it.bl[3] = y; draw(p); };
  const at = ev => { const r = p.cv.getBoundingClientRect(); return [xOf(p, ev.clientX - r.left), raw(n._s, ev.clientY - r.top)]; };
  n.addEventListener("pointerdown", ev => { ev.preventDefault(); ev.stopPropagation(); try { n.setPointerCapture(ev.pointerId); } catch (_) { /* events still arrive */ } setActive(p); pushIh(p); n.classList.add("on"); });
  n.addEventListener("pointermove", ev => { if (n.classList.contains("on")) put(...at(ev)); });
  const end = ev => { if (!n.classList.contains("on")) return; n.classList.remove("on"); if (ev.type === "pointerup") put(...at(ev)); uiSave(); };
  n.addEventListener("pointerup", end); n.addEventListener("pointercancel", end);
  n.addEventListener("keydown", ev => {
    const h = ev.key === "ArrowLeft" ? -1 : ev.key === "ArrowRight" ? 1 : 0, v = ev.key === "ArrowDown" ? -1 : ev.key === "ArrowUp" ? 1 : 0;
    if ((!h && !v) || ev.ctrlKey || ev.metaKey || ev.altKey) return;
    ev.preventDefault(); ev.stopPropagation(); setActive(p); pushIh(p);
    const it = n._it, k = n._k, sx = n._s.x, f = ev.shiftKey ? 5 : 1, span = (p._a.ymax - p._a.ymin) * n._s.sc;
    const t = h ? sx[Math.max(0, Math.min(sx.length - 1, nearIdx(sx, it.bl[k]) + h * f))] : it.bl[k];
    put(t, it.bl[k + 1] + v * f * (ev.shiftKey ? 0.02 : 0.01) * span); uiSave();
  });
  return n;
}
// the dialog of one integration (key B or «Baseline…» in the menu): the mode, the two points by number, a level
async function ibOpen(p, it) {
  const s = p._a && p._a.sr && p._a.sr.find(q => q.key === it.key); if (!s) return;
  const bl = it.bl || (it.base ? ibEdgeLine(s, it) : ((await edgesOf(s, it.a, it.b)) || {}).line || ibLineOf(s, it)), m = it.bm || "edges";
  const opt = k => `<label class="ib-opt"><input type="radio" name="ib-m" value="${k}"${m === k ? " checked" : ""}> ${I18N.t("int.base." + k)}</label>`;
  const num = (k, i) => `<label class="pk-row"><span>${I18N.t("int.base." + k)}</span><input data-ib="${i}" value="${+bl[i].toPrecision(6)}" inputmode="decimal"></label>`;
  big(I18N.t("int.base.title"), `<div class="ib-dlg"><div class="muted sm pk-intro">${I18N.t("int.base.intro")}</div>
    <fieldset class="pk-sec"><legend>${I18N.t("int.base.mode")}</legend>${["edges", "zero", "line"].map(opt).join("")}</fieldset>
    <fieldset class="pk-sec pk-rows" id="ib-pts"><legend>${I18N.t("int.base.line")}</legend>${num("t0", 0)}${num("y0", 1)}${num("t1", 2)}${num("y1", 3)}
    <label class="ib-opt"><input type="checkbox" id="ib-lvl"${it.lvl ? " checked" : ""}> ${I18N.t("int.base.level")}</label></fieldset>
    <div id="ib-msg" class="fail sm" role="status" aria-live="polite"></div><div class="pk-act"><button id="ib-ok" type="button" class="go">${I18N.t("int.base.apply")}</button></div></div>`, () => {
    const pts = Q("#ib-pts"), sel = () => Q("#bigbody input[name=ib-m]:checked").value;
    const sync1 = () => { pts.disabled = sel() !== "line"; };
    Q("#bigbody").querySelectorAll("input[name=ib-m]").forEach(r => { r.onchange = sync1; }); sync1();
    Q("#ib-ok").onclick = () => {
      const v = [...Q("#bigbody").querySelectorAll("[data-ib]")].map(i => numIt(i.value)), k = sel(), lvl = Q("#ib-lvl").checked;
      if (k === "line" && !v.every(Number.isFinite)) { Q("#ib-msg").textContent = I18N.t("int.base.bad"); return; }   // in the modal: a toast would sit behind it
      pushIh(p); delete it.zero;
      const z = ibLow(s), low = k === "line" && (v[1] < z || v[3] < z); if (low) { v[1] = Math.max(z, v[1]); v[3] = Math.max(z, v[3]); }
      if (k === "edges") { it.bm = "edges"; delete it.bl; delete it.lvl; }
      else if (k === "zero") { it.bm = "zero"; delete it.bl; delete it.lvl; }
      else { it.bm = "line"; it.bl = lvl ? [v[0], v[1], v[2], v[1]] : v; if (lvl) it.lvl = true; else delete it.lvl; }
      if (it.snap) {                                               // two anchors: the dialog sets their modes (a line: both manual at its two points)
        const q = k === "line" ? "man" : k === "zero" ? "zero" : "curve"; it.snap = { a: q, b: q }; it.st = E.seq++;
        if (q === "man") { const l = it.a <= it.b ? "a" : "b", h = l === "a" ? "b" : "a"; it[l] = it.bl[0]; it[h] = it.bl[2]; it.my = { [l]: it.bl[1], [h]: it.bl[3] }; } else delete it.my;
      }
      Q("#bigdlg").close(); uiSave(); draw(p); if (low) nearMsg(I18N.t("int.base.floor"));
    };
  });
}
{                                                                  // the look of the two point buttons (colours from the CSS variables)
  const st = document.createElement("style");
  st.textContent = ".ibp{position:absolute;z-index:3;width:24px;height:24px;margin:-12px 0 0 -12px;padding:0;border:0;border-radius:50%;background:transparent;touch-action:none;cursor:grab}" +
    ".ibp:focus-visible{outline:2px solid var(--accent);outline-offset:1px}.ibp.on{background:color-mix(in srgb,var(--accent) 25%,transparent)}.ib-opt{display:flex;align-items:center;gap:2px;min-height:24px;margin:.2em 0;width:fit-content}.ib-dlg .pk-sec+.pk-sec{margin-top:8px}#bigdlg:has(.ib-dlg){width:min(38rem,95vw)}.ib-dlg .pk-row input{grid-row:1;width:9ch;min-width:100%}@supports (grid-template-columns:subgrid){.ib-dlg .pk-sec:has(>.pk-row){grid-template-columns:fit-content(18rem) 11ch}}" +
    "@media (forced-colors:active){.ibp:focus-visible{outline-color:Highlight}.ibp.on{background:Highlight}}";
  document.head.appendChild(st);
}
/** Area (counts x s), height, apex RT and `line` = [t0, y0, t1, y1] of a..b against the line between its edges: the engine's `edges_measure`, the bytes of `peak table`; null without the engine. */
async function edgesOf(s, a, b) { const t = window.QUALITA ? await QUALITA.peakArea(s.x, s.y, a, b, 3, []) : null; return t ? JSON.parse(t) : null; }
// [t0, y0, t1, y1] of the line between the edges of a window: the HR record's own line held at the floor, else the engine's end means (0 on a sample it has not answered for yet; the next drawing has them)
function ibEdgeLine(s, it) {
  const i0 = nearIdx(s.x, Math.min(it.a, it.b)), i1 = nearIdx(s.x, Math.max(it.a, it.b)), y = i => (it.base ? ibHeld(s, it.base, s.x[i]) : ibEnd(s, s.x[i]) ?? 0);
  return [s.x[i0], y(i0), s.x[i1], y(i1)];
}
const ibLineOf = (s, it) => { const c = IB_C.get(it); return c && c.r.line && !it.base ? c.r.line : ibEdgeLine(s, it); };
// a file chosen in the bar (‹ ›, the chooser) takes the windows the previous file had on the same trace of a chromatogram or XIC panel: same minutes, measured on
// the new trace, one undoable step, so every file visited is one more row of «Integrations» (`p._carry` = {from, to}, set by activeFile in lista-file.js).
// A trace that already has a window of its own keeps it; a hand-drawn line or an engine base becomes the edges line of the new trace (its counts are not those of the new file).
function ibCarry(p, sr) {
  const c = p._carry; if (!c || !sr.some(q => q.k === c.to)) return false;      // a drawing started before the switch: wait for the one with the new file
  p._carry = null; if (c.from === c.to || ESP.mrm(p)) return false;
  const add = [];
  for (const s of sr.filter(q => q.k === c.to)) {
    const ion = s.ion || s.name;
    if (p.ints.some(i => i.key === s.key)) continue;
    for (const src of p.ints.filter(i => i.k === c.from && !i.org && i.ion === ion)) add.push([s, p._cmp && p._cmp.ref === src ? { ...src, ...p._cmp.prior } : src]);   // an open edit carries its committed window, not the draft
  }
  if (!add.length) return false;
  pushIh(p);
  for (const [s, src] of add) {
    const lo = Math.min(src.a, src.b), hi = Math.max(src.a, src.b), f = E.files[s.k];
    const base = src.zero ? { zero: true } : src.bm === "zero" ? { bm: "zero" } : { bm: "edges" };
    p.ints.push({ id: E.seq++, k: s.k, key: s.key, a: lo, b: hi, name: s.name, ion: src.ion, file: f ? f.label : "", time: f ? f.time : null, panel: p.title, ...base, ...(src.nm ? { nm: src.nm } : {}) });
  }
  return true;
}
const INTBASE = { carry: ibCarry, edgesOf, endAt: ibEnd, edgeLine: ibEdgeLine, line: ibLineOf, own: ibOwn, area: ibArea, paint: ibPaint, sync: ibSync, open: ibOpen, lineAt: ibLine, onBase: ibOnBase, edgeAt: ibEdgeAt };
