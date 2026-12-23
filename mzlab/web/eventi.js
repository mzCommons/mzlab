// @ts-strict
// @ts-check
// Mouse and keyboard on the charts, acquisition method, toolbar, formula calculator (tooltips: tooltip.js). Split from explore.js: classic script, loaded after picchi.js.
// every peak of the traces shown, low resolution too (integra-tutti.js, read on first use): the ▾ of the toolbar and the menu of a trace
const intAll = (/** @type {Bag} */ p) => loadScript("m:integra-tutti.js").then(() => /** @type {any} */ (window).INTTUTTI.run(p), () => nearMsg(I18N.t("int.autoOff")));
// the ▾ next to the automatic tool: every peak shown, or the settings (stopPropagation: else the click reaches the document and closes the menu at once)
const intFiles = (/** @type {Bag} */ p) => loadScript("m:integra-tutti.js").then(() => /** @type {any} */ (window).INTTUTTI.runFiles(p), () => nearMsg(I18N.t("int.autoOff")));
const intScope = (/** @type {Bag} */ p, /** @type {"run" | "method"} */ scope) => loadScript("m:integra-tutti.js").then(() => /** @type {any} */ (window).INTTUTTI.run(p, undefined, scope), () => nearMsg(I18N.t("int.autoOff")));
const intMenu = (/** @type {Bag} */ p, /** @type {MouseEvent} */ e) => { e.stopPropagation(); menu(e, [{ label: I18N.t("int.menu.all"), icon: IC_AUTO, fn: () => intAll(p) }, ...(p.sel && p.sel[1] > p.sel[0] ? [{ label: I18N.t("int.menu.sel"), icon: IC_AUTO, fn: () => { const r = [...p.sel]; loadScript("m:integra-tutti.js").then(() => /** @type {any} */ (window).INTTUTTI.run(p, r), () => nearMsg(I18N.t("int.autoOff"))); } }] : []), ...(p.zoom ? [{ label: I18N.t("int.menu.run"), icon: IC_AUTO, fn: () => intScope(p, "run") }] : []), { label: I18N.t("int.menu.method"), icon: IC_AUTO, fn: () => intScope(p, "method") }, ...(ESP.mrm(p) ? [{ label: I18N.t("int.menu.files"), icon: IC_AUTO, fn: () => intFiles(p) }] : []), { label: I18N.t("int.menu.params"), icon: AZIONI_ICONE.svg("sliders"), fn: peakParams }]); };
// ------------------------------------------------------------------ mouse
// a key pressed on a button makes a click without a pointer (detail 0): the menu it opens takes the focus (menu() reads `kbd`)
document.addEventListener("click", e => { if (!e.detail) /** @type {any} */ (e).kbd = true; }, true);
// Tab ends the "focused by a click" mark of every graph (attach below), so a canvas reached with Tab shows its ring; a press anywhere else ends it
// too. Not a blur: focus that goes to another element for a moment and is given back by code (a panel drawn again) is still the focus of the click
document.addEventListener("keydown", e => { if (e.key === "Tab") document.querySelectorAll("canvas[data-ptr]").forEach(c => c.removeAttribute("data-ptr")); }, true);
document.addEventListener("pointerdown", e => { document.querySelectorAll("canvas[data-ptr]").forEach(c => { if (c !== e.target) c.removeAttribute("data-ptr"); }); }, true);
function attach(p) {
  const cv = p.cv;
  let drag = null;
  // pixel -> axis value, always inside the real range of the data (no negative RT, nothing beyond the last scan): selection, zoom, integration, cursor
  const xd = px => { const a = p._a; if (!a) return null; const x = a.x0 + (px - M.l) / (a.W - M.l - M.r) * (a.x1 - a.x0); return a.full ? Math.max(a.full[0], Math.min(a.full[1], x)) : x; };
  const rect = e => { const r = cv.getBoundingClientRect(); return e.clientX - r.left; };
  const recty = e => e.clientY - cv.getBoundingClientRect().top;
  const canYZ = a => a && !a.map && !a.stk && !a.logy && !a.cas && a.yinv;                      // y zoom exists for chromatograms, XIC, MRM and spectra (not stacked / log views)
  const inPlotY = py => py >= M.t && py <= p._a.H - M.b;
  const yAxisZone = (px, py) => canYZ(p._a) && px < M.l && inPlotY(py);               // the numbers at the left of the y axis
  const xAxisZone = (px, py) => p._a && !p._a.map && px >= M.l && px <= p._a.W - M.r && py > p._a.H - M.b;   // the numbers under the x axis
  const tol = () => (document.documentElement.classList.contains("ptr-touch") ? 14 : 6), onCur = px => p.type !== "spec" && p.type !== "map" && p.cur != null && p._a && Math.abs(p._a.X(p.cur) - px) < tol();   // tol: px to grab a line, a fingertip covers more than a mouse pointer
  const edgeOf = (it, e) => {
    let mate = null; for (const o of p.ints) if (o !== it && o.key === it.key) for (const f of ["a", "b"]) if (Math.abs(o[f] - it[e]) < INT_EPS) mate = { it: o, e: f };      // a border shared with the next peak moves both
    return { it, e, mate, snap: intSnap(p) };
  };
  const edgeAt = px => {
    if (!p._a || p.type === "spec" || ESP.mrm(p)) return null; let best = null, bd = tol(); for (const it of p.ints) for (const e of ["a", "b"]) { const d = Math.abs(p._a.X(it[e]) - px); if (d < bd) { bd = d; best = { it, e }; } }
    return best ? edgeOf(best.it, best.e) : null;                             // the nearest border: with a finger's tolerance two close borders both qualify
  };
  const edgeMove = (ed, x) => {                                              // the border stops at the neighbouring peak (touching is fine, overlapping is not)
    const { it, e, mate } = ed, o = e === "a" ? it.b : it.a, v = it[e], oth = p.ints.filter(i => i !== it && (!mate || i !== mate.it) && i.key === it.key);
    const mo = mate ? (mate.e === "a" ? mate.it.b : mate.it.a) : null;     // far border of the peak that shares this one
    let nx;
    if (v >= o) { let u = mo != null ? Math.max(mo, v) : Infinity; oth.forEach(i => { if (iLo(i) >= v - INT_EPS) u = Math.min(u, iLo(i)); }); nx = Math.max(o, Math.min(u, x)); }
    else { let l = mo != null ? Math.min(mo, v) : -Infinity; oth.forEach(i => { if (iHi(i) <= v + INT_EPS) l = Math.max(l, iHi(i)); }); nx = Math.min(o, Math.max(l, x)); }
    it[e] = nx; if (mate) mate.it[mate.e] = nx;
  };
  // the bar handles (scroll.js, finger / pen / keyboard) drag a border through the same code as the mouse: begin, move to x (min), end = one undo step
  p._bar = { begin: (it, e) => { drag = { edge: edgeOf(it, e) }; }, move: x => { if (drag && drag.edge && x != null) { edgeMove(drag.edge, x); draw(p); } }, end: () => p._up(null), xd };
  // the vertical line (or its dot) goes to x: the linked spectrum follows once per frame
  const moveCur = x => {
    const a = p._a; if (!a || x == null) return;
    p.cur = Math.max(a.full[0], Math.min(a.full[1], x)); p.sel = null; draw(p);
    if (!p._lm) { p._lm = true; FRAME.next(() => { p._lm = false; const sn = ms2Chrom(p) ? ms2Near(p, p.cur, 0) : null, dt = scanStep(); if (sn) pushLinked(p, sn.rt - sn.g / 2, sn.rt + sn.g / 2, sn.k, true); else pushLinked(p, p.cur - dt / 2, p.cur + dt / 2, nearestFile(p, p.cur), true); }); }
  };
  // the dot on top of the line: dragged with mouse, finger or pen; the arrows move it one scan (Shift: five)
  if (p.ch) {
    const h = p.ch, at = e => e.clientX - cv.getBoundingClientRect().left;
    h.addEventListener("pointerdown", e => { e.preventDefault(); e.stopPropagation(); try { h.setPointerCapture(e.pointerId); } catch (_) { /* the events still arrive over the dot */ } setActive(p); drag = { cursor: true }; h.classList.add("on"); });
    h.addEventListener("pointermove", e => { if (drag && drag.cursor && h.classList.contains("on")) moveCur(xd(at(e))); });
    const end = e => { if (!h.classList.contains("on")) return; h.classList.remove("on"); if (e.type === "pointerup") moveCur(xd(at(e))); p._up(e); };
    h.addEventListener("pointerup", end); h.addEventListener("pointercancel", end);
    h.addEventListener("keydown", e => {
      const d = e.key === "ArrowLeft" || e.key === "ArrowDown" ? -1 : e.key === "ArrowRight" || e.key === "ArrowUp" ? 1 : 0;
      if (!d || e.ctrlKey || e.metaKey || e.altKey) return;
      e.preventDefault(); e.stopPropagation(); setActive(p); if (p._a && p._a.sr) stepScan(p, d * (e.shiftKey ? 5 : 1));
    });
  }
  cv.onmousemove = e => {
    const a = p._a; if (!a) return; const bb = cv.getBoundingClientRect(), px = e.clientX - bb.left, py = e.clientY - bb.top, x = xd(px);     // one layout read per event
    if (p.type === "spec" && a.markN != null) hoverMark(p, px);
    if (drag && drag.pan) {                                   // Shift + drag: pans the view
      const c = a.map ? ASSE.clip(drag.g, e, px - drag.x0, py - drag.y0) : { dx: px - drag.x0, dy: py - drag.y0, ax: null }; drag.ax = c.ax; if (a.map && window.MAPPA) MAPPA.guide(p, c.ax && { ax: c.ax, x: drag.x0, y: drag.y0 });     // map: Ctrl/⌘ + Shift or X / Y = one direction only (asse.js)
      const pw = a.W - M.l - M.r, span = drag.z[1] - drag.z[0], dx = c.dx / pw * span;
      p.zoom = clampView(drag.z[0] - dx, drag.z[1] - dx, a.full[0], a.full[1]);
      if (a.map && drag.zy) { const sy = drag.zy[1] - drag.zy[0], dy = c.dy / (a.H - M.t - M.b) * sy; p.zoomY = clampView(drag.zy[0] + dy, drag.zy[1] + dy, a.fullY[0], a.fullY[1]); }
      draw(p);
    } else if (drag && drag.cursor) { drag.x = px; moveCur(x); }                // dragging the vertical line: the linked spectrum follows
    else if (drag && (drag.edge || drag.fw)) { if (drag.fw) { if (x != null) FONDOP.put(p, drag.fw.t0 + x - drag.fw.x0); } else edgeMove(drag.edge, x); draw(p); }
    else if (drag && drag.ya) {                               // line along the y axis: only the intensity axis is zoomed
      drag.y = Math.max(M.t, Math.min(a.H - M.b, py)); zl.hidden = false; zl.className = "zl v";
      zl.style.left = cv.offsetLeft + M.l - 20 + "px"; zl.style.width = ""; zl.style.top = cv.offsetTop + Math.min(drag.y, drag.y0) + "px"; zl.style.height = Math.abs(drag.y - drag.y0) + "px";
      zl.dataset.v = `${fmt(a.yinv(Math.max(drag.y, drag.y0)))} – ${fmt(a.yinv(Math.min(drag.y, drag.y0)))}`;
    } else if (drag && drag.xa) {                             // line along the x axis: only the x axis is zoomed
      drag.x = Math.max(M.l, Math.min(a.W - M.r, px)); zl.hidden = false; zl.className = "zl h";
      zl.style.top = cv.offsetTop + a.H - M.b + 6 + "px"; zl.style.height = ""; zl.style.left = cv.offsetLeft + Math.min(drag.x, drag.x0) + "px"; zl.style.width = Math.abs(drag.x - drag.x0) + "px";
      const u = xd(drag.x0), v = xd(drag.x), lo = Math.min(u, v), hi = Math.max(u, v);
      zl.dataset.v = p.type === "spec" ? I18N.t("zoom.mz", { lo: lo.toFixed(mzd(p, p.level)), hi: hi.toFixed(mzd(p, p.level)) }) : I18N.t("zoom.rt", { lo: lo.toFixed(2), hi: hi.toFixed(2) });
    }
    else if (drag) { drag.x = px; drag.y = py; const mapBox = p.type === "map" && !drag.alt; if (p.type === "spec" || mapBox || (p.imode === "zoom" && p.type !== "map")) {      // zoom box (x and y together; on the map Alt + drag is the spectrum of the interval)
      if (mapBox) { const c = ASSE.clip(drag.g || (drag.g = ASSE.gest()), e, px - drag.x0, py - drag.y0); drag.x = drag.x0 + c.dx; drag.y = drag.y0 + c.dy; drag.ax = c.ax; if (window.MAPPA) MAPPA.guide(p, c.ax && { ax: c.ax, x: drag.x0, y: drag.y0 }); }     // one direction: the box stretches over the whole other axis
      const qx = drag.x, qy = drag.y;
      if (Math.abs(qx - drag.x0) > 4 || (mapBox && Math.abs(qy - drag.y0) > 4) || drag.ax) { zr.hidden = false; const yy = drag.ax === "x" || !(canYZ(a) || mapBox) ? [M.t, a.H - M.t - M.b] : [Math.min(qy, drag.y0), Math.abs(qy - drag.y0)], xx = drag.ax === "y" ? [M.l, a.W - M.l - M.r] : [Math.min(qx, drag.x0), Math.abs(qx - drag.x0)]; zr.style.left = cv.offsetLeft + xx[0] + "px"; zr.style.width = xx[1] + "px"; zr.style.top = cv.offsetTop + yy[0] + "px"; zr.style.height = yy[1] + "px"; }
    } else { p.sel = [Math.min(xd(drag.x0), x), Math.max(xd(drag.x0), x)]; draw(p); } }
    else axisHint(yAxisZone(px, py) ? "v" : xAxisZone(px, py) ? "h" : null, e);
    if (!drag) cv.style.cursor = e.shiftKey ? "grab" : yAxisZone(px, py) ? "ns-resize" : xAxisZone(px, py) ? "ew-resize" : edgeAt(px) ? "col-resize" : onCur(px) ? "ew-resize" : p.imode === "zoom" ? "zoom-in" : p.imode === "idel" ? "pointer" : p.imode ? "cell" : "crosshair";
    const lh = !drag && ((window.DDAMARK && DDAMARK.flagAt(p, px, py)) || (a.lbls || []).find(b => px >= b.x && px <= b.x + b.w && py >= b.y && py <= b.y + b.h) || (window.ETPK && ETPK.hit(p, px, py)));
    if (lh) { cv.style.cursor = "pointer"; lb.hidden = false; lb.style.left = cv.offsetLeft + lh.x + "px"; lb.style.top = cv.offsetTop + lh.y + "px"; lb.style.width = lh.w + "px"; lb.style.height = lh.h + "px"; } else lb.hidden = true;
    if (p.rd) p.rd.textContent = p.type === "spec" ? (drag && p.rul && window.SPECLOSS && SPECLOSS.live(p, drag.x0, px)) || "m/z " + x.toFixed(a.hrp ? a.dec : 1) : (a.map ? "RT " : "") + x.toFixed(2) + " min" + (a.map ? (a.pda ? " · λ " + a.mzAt(py).toFixed(1) + " nm" : " · m/z " + a.mzAt(py).toFixed(mzd(a, a.level))) + ASSE.tag(drag) : "");   // pass-over text: it goes away when the mouse leaves (see onmouseleave)
    if (p.type === "spec" && window.PEAKINFO) PEAKINFO.hover(p, px, py, () => !!drag); else showHover(p, px, py);
    if (drag) p.tip.hidden = true; if (p.type === "spec" && window.XICLENS) XICLENS.move(p, px, py, !!drag);
    if (p.type === "map" && window.MAPPA) MAPPA.move(p, px, py, e);
    if (lh && !lh.tip) p.tip.hidden = true;      // the area label has no hover text: it only copies on click
    else if (lh) { p.tip.hidden = false; p.tip.innerHTML = lh.tip; p.vl.hidden = true; const tw = p.tip.offsetWidth; let l = cv.offsetLeft + px + 14; if (l + tw > p.el.clientWidth - 4) l = cv.offsetLeft + px - tw - 14; p.tip.style.left = Math.max(2, l) + "px"; p.tip.style.top = cv.offsetTop + py + 14 + "px"; }
  };
  cv.addEventListener("click", e => {                                     // click on the diamond of a contaminant sign: exclude / include
    const mk = (p._a && p._a.cmarks || []).find(c => Math.abs(rect(e) - c.x) <= 9 && Math.abs(recty(e) - c.y) <= 9);
    if (mk) { e.stopPropagation(); contMenu(p, e, mk); }
  });
  const lb = document.createElement("div"); lb.className = "lbbox"; lb.hidden = true; p.el.appendChild(lb); p.lbBox = lb;   // box around the label under the mouse (p.lbBox: peak-info.js hides it when a click removes the label)
  const zr = document.createElement("div"); zr.className = "zr"; zr.hidden = true; p.el.appendChild(zr);   // area being zoomed (box)
  const zl = document.createElement("div"); zl.className = "zl"; zl.hidden = true; p.el.appendChild(zl);
  // over the numbers of an axis: a faint strip and the cursor say that a drag there zooms only that axis (the program's own label appears after TIP_DELAY)
  let hintT = null;
  const axisHint = (z, e) => {
    if (z === p._hz) return; p._hz = z; clearTimeout(hintT); const q = Q("#qtip"); if (q && q._ax) { q.hidden = true; q._ax = false; }
    const a = p._a; if (!z || !a) { zl.hidden = true; return; }
    zl.hidden = false; zl.className = "zl hint " + z; zl.dataset.v = "";
    if (z === "v") { zl.style.left = cv.offsetLeft + "px"; zl.style.width = M.l - 2 + "px"; zl.style.top = cv.offsetTop + M.t + "px"; zl.style.height = a.H - M.t - M.b + "px"; }
    else { zl.style.top = cv.offsetTop + a.H - M.b + 1 + "px"; zl.style.height = M.b - 2 + "px"; zl.style.left = cv.offsetLeft + M.l + "px"; zl.style.width = a.W - M.l - M.r + "px"; }
    const cx = e.clientX, cy = e.clientY;
    hintT = setTimeout(() => { if (!q) return; q.textContent = I18N.t("axis.zoomHint"); q.hidden = false; q._ax = true; q.style.left = Math.max(6, Math.min(innerWidth - q.offsetWidth - 6, cx + 12)) + "px"; q.style.top = Math.min(innerHeight - q.offsetHeight - 6, cy + 16) + "px"; }, TIP_DELAY);
  };   // line being dragged on an axis (zooms that axis only)
  cv.addEventListener("mousemove", e => pendHint(p, e));
  if (p.type === "spec" && window.PEAKINFO) PEAKINFO.attach(p);
  cv.addEventListener("pointerdown", () => { cv.dataset.ptr = "1"; });                       // a click gives the canvas focus: no ring for as long as the click keeps it (arrow keys and +/- on it must not draw a box); Tab to it later shows the ring
  cv.onmouseleave = e => { if (p.type === "map" && window.MAPPA) MAPPA.leave(p); if (p.type === "spec" && window.XICLENS) XICLENS.leave(p, e); if (p._mk != null) { p._mk = null; drawSoon(p); } axisHint(null, {}); pendHint(p, {}); hideHover(p); lb.hidden = true; if (p.rd) p.rd.textContent = p._msg && p.cur != null ? p._msg : ""; };   // the map clears its chip and dot first, so a throw below cannot leave them on; no leftover "m/z 289.2": only the useful scan message stays while the cursor is there
  cv.onmousedown = e => {
    if (e.button !== 0 || !p._a) return; const bb = cv.getBoundingClientRect(), px = e.clientX - bb.left, py = e.clientY - bb.top, a = p._a;
    if (e.shiftKey) { e.preventDefault(); drag = { pan: true, x0: px, y0: py, g: ASSE.gest(true), z: [a.x0, a.x1], zy: a.map ? [a.y0, a.y1] : null, zo: p.zoom ? [...p.zoom] : null, zyo: p.zoomY ? [...p.zoomY] : null }; return; }
    if (p.type === "map" && window.MAPPA && MAPPA.down(p, e, px, py)) return;          // mappa.js: dragging a marked point
    if (yAxisZone(px, py)) { drag = { ya: true, y0: Math.max(M.t, Math.min(a.H - M.b, py)), y: py }; e.preventDefault(); return; }
    if (xAxisZone(px, py)) { drag = { xa: true, x0: px, x: px }; e.preventDefault(); return; }
    const fw = p.type !== "spec" && p.type !== "map" && FONDOP.gripAt(p, px, py), ed = edgeAt(px); if (fw) e.preventDefault(); drag = fw ? { fw: FONDOP.begin(p, xd(px)) } : ed ? { edge: ed } : onCur(px) && !p.imode ? { cursor: true, x0: px, x: px, y0: py } : { x0: px, x: px, y0: py, y: py, alt: e.altKey };
  };
  p._up = e => {
    if (!drag) return; const d = drag; drag = null; zr.hidden = true; if (d.ax !== undefined && window.MAPPA) MAPPA.guide(p, null);
    if (p.type === "map" && window.MAPPA && MAPPA.touched(p)) { zl.hidden = true; return; }       // mappa.js: the mouse events after a finger gesture
    zl.hidden = true; p._hz = null;
    if (d.pan) {                                                  // the whole drag is ONE zoom step: the view before it is the snapshot
      const fin = [p.zoom, p.zoomY];
      if (JSON.stringify(fin) !== JSON.stringify([d.zo, d.zyo])) { p.zoom = d.zo; p.zoomY = d.zyo; pushZh(p); [p.zoom, p.zoomY] = fin; }
      uiSave(); return;
    }
    if (d.edge) { p._intCur = d.edge.it.id; p._intT = Date.now(); if (intSnap(p) !== d.edge.snap) pushIh(p, d.edge.snap); uiSave(); return; }
    if (d.cursor || d.fw) { const s = p.isel; if (d.x0 != null && Math.abs(d.x - d.x0) <= 4) p.isel = intAt(p, d.x0, d.y0)?.id ?? null; if (p.isel !== s) draw(p); uiSave(); return; }      // the line often stands on an apex: a click there chooses the peak
    const a = p._a;
    if (a && (d.ya || d.xa) && Math.abs((d.ya ? d.y - d.y0 : d.x - d.x0)) > 4) pushZh(p);
    if (d.ya) { if (a && Math.abs(d.y - d.y0) > 4) zoomYTo(p, a.yinv(Math.max(d.y, d.y0)), a.yinv(Math.min(d.y, d.y0))); return; }
    if (d.xa) { if (a && Math.abs(d.x - d.x0) > 4) { const u = xd(d.x0), v = xd(d.x); zoomTo(p, Math.min(u, v), Math.max(u, v)); } return; }
    const x0 = xd(d.x0), x1 = xd(d.x);
    if (!a || x0 == null) return;
    const pk = !p.imode && !p._pickNoise && !p._pickIbk && Math.abs(d.x - d.x0) <= 4 && window.ETPK ? ETPK.hit(p, d.x0, d.y0) : null;       // a click on the label of a peak (or just beside it) means the apex of that peak
    if (p.type === "map" && !d.alt && window.MAPPA && (Math.abs(d.x - d.x0) > 4 || Math.abs(d.y - d.y0) > 4)) { MAPPA.boxZoom(p, d.x0, d.y0, d.x, d.y); return; }   // mappa.js: box = zoom
    if (p.type === "map" && window.MAPPA && MAPPA.click(p, d.x0, d.y0)) return;       // mappa.js: «Segna» adds a point; a click on a point chooses it
    if (p._pickNoise && p.type !== "spec" && p.type !== "map" && Math.abs(d.x - d.x0) > 4) {          // the noise stretch for S/N of an integration
      const armed = p._pickNoise; p._pickNoise = null; const it = (p.ints || []).find(i => i.id === armed.id); if (!it) { draw(p); return; } p.sel = null; pushIh(p, intSnap(p)); const nzz = [Math.min(x0, x1), Math.max(x0, x1)]; INTOPT.sn = true; it.nz = { z: nzz, scope: "file" }; /** @type {any} */ (window).NOISEINFO?.facts.delete(it.id); loadScript("noise-info.js").then(() => { nearMsg(NOISEINFO.line(p, it)); draw(p); }).catch(() => { /* the pick stays; only its description is missing */ }); E.panels.filter(q => q.ints && q.ints.length).forEach(q => draw(q)); uiSave(); /** @type {any} */ (window).MANINT?.sync(); return;
    }
    if (p._pickIbk && p.type !== "spec" && p.type !== "map" && Math.abs(d.x - d.x0) > 4) {            // "Subtract the background of a stretch": the stretch the student just dragged
      p._pickIbk = false; p.sel = null; ibkSet(p, "mean", [Math.min(x0, x1), Math.max(x0, x1)]); ctl(p); return;
    }
    if (!pk && p.type !== "spec" && p.type !== "map" && Math.abs(d.x - d.x0) <= 4 && p.imode !== "auto") {      // a click on a filled peak selects it; elsewhere it deselects
      if (p.imode === "idel") {
        const hit = intAt(p, d.x0, d.y0) || p.ints.find(it => x0 >= iLo(it) && x0 <= iHi(it));
        if (hit) delInts(p, [hit]);
        return;
      }
      const hit = intAt(p, d.x0, d.y0);
      if (hit) { p.isel = hit.id; draw(p); return; }
      if (p.isel != null) { p.isel = null; draw(p); }
    }
    if (p._ampPick && window.AMPLI && p.type !== "spec" && p.type !== "map" && Math.abs(d.x - d.x0) > 4) { p.sel = null; AMPLI.picked(p, Math.min(x0, x1), Math.max(x0, x1)); return; }      // a factor of «Amplify region…» waits: this drag is its stretch, whatever tool is on
    if (p.imode && p.type !== "spec" && p.type !== "map") {          // zoom and integration tools
      if (p.imode === "zoom") {                                        // box: x and y together
        p.sel = null; if (Math.abs(d.x - d.x0) > 4) pushZh(p);
        if (Math.abs(d.x - d.x0) > 4) { if (canYZ(a) && Math.abs(d.y - d.y0) > 4) zoomYTo(p, a.yinv(Math.max(d.y, d.y0)), a.yinv(Math.min(d.y, d.y0)), true); zoomTo(p, Math.min(x0, x1), Math.max(x0, x1)); } else draw(p);
        return;
      }
      if (p.imode === "auto" && Math.abs(d.x - d.x0) <= 4) { if (guardInt(p)) intClick(p, x0, d.y0, !!(e && e.altKey), true); return; }
      if (p.imode === "man" && Math.abs(d.x - d.x0) > 4) { p.sel = null; if (!guardInt(p)) { draw(p); return; } if (p.intf === "all" && p.intfFixed) { ICK("dragOne", p, x0, x1, d.y0); return; } const t = intTargets(p, (x0 + x1) / 2, d.y0); if (t.length) { const go = () => t.forEach(s => addInt(p, s, x0, x1, true, true)); if (HISTORY) HISTORY.group(go); else go(); } else draw(p); return; }
    }
    if (Math.abs(d.x - d.x0) > 4) { if (p.type === "spec" && window.SPECLOSS && SPECLOSS.drag(p, d.x0, d.x)) return;      // ruler on: a drag from one peak to another is a measure (spettro-perdita.js)
      if (p.type === "spec" && p._ampPick && window.AMPLI) AMPLI.picked(p, Math.min(x0, x1), Math.max(x0, x1));      // a factor of «Amplify region…» waits: the drag is its stretch
      else if (p.type === "spec") { pushZh(p); if (Math.abs(d.y - d.y0) > 4) zoomYTo(p, a.yinv(Math.max(d.y, d.y0)), a.yinv(Math.min(d.y, d.y0)), true); p.zoom = [Math.min(x0, x1), Math.max(x0, x1)]; draw(p); }
      else { p.sel = [Math.min(x0, x1), Math.max(x0, x1)]; draw(p); pushLinked(p, p.sel[0], p.sel[1], nearestFile(p, (x0 + x1) / 2), false, { average: true }); }
    } else if (p.type === "spec") { if (p._pre) return void /** @type {any} */ (window).TICPROV.peak(p, d.x0); if (window.DDA && DDA.click(p, d.x0, d.y0)) return; specClick(p, d.x0, d.y0); }
    else if (p.type !== "spec") {
      const tt = p.ms2tri && p._a.tri && d.y0 < M.t + 14 ? p._a.tri.reduce((b, q) => (Math.abs(q.px - d.x0) < 12 && (!b || Math.abs(q.px - d.x0) < Math.abs(b.px - d.x0)) ? q : b), null) : null;
      if (tt) { if (window.DDA && DDA.onTri(p, tt)) return; goMs2(tt); return; }          // a triangle: that MS2 scan (in the DDA trio, or in the MS2 tab)
      const xs = pk ? pk.rt : x0; pickTrace(p, xs, pk ? pk.ay : d.y0); if (p.sel && x0 >= p.sel[0] && x0 <= p.sel[1]) p._dsel = [p.sel, e ? e.timeStamp : performance.now()]; p.sel = null; p.cur = xs; const sn = ms2Chrom(p) && p._a.sr ? ms2Near(p, xs, 0) : null; if (sn) { p.cur = sn.rt; stepMsg(p, I18N.t("ms2.nearestScan", { rt: sn.rt.toFixed(2) }), true, true); } draw(p); const dt = scanStep(); if (sn) pushLinked(p, sn.rt - sn.g / 2, sn.rt + sn.g / 2, sn.k); else if (pk) pushLinked(p, xs - dt / 2, xs + dt / 2, nearestFile(p, xs)); else { const k0 = nearestFile(p, xs); pushLinked(p, xs - dt / 2, xs + dt / 2, k0); nearScan(k0, xs).then(n => { if (!n || p.cur !== xs || p.sel) return; const own = p.kind === "pda" || isAnalog(p.kind); if (!own) { p.cur = n.rt; draw(p); } pushLinked(p, n.rt - NEAR, n.rt + NEAR, k0, false, { ms: own });      /* a detector trace has its own times: the cursor and the UV spectrum stay, only the mass spectrum goes to its nearest scan */ }); }
    }
  };
  addEventListener("mouseup", p._up, { signal: p._ac.signal });
  // Ctrl/Cmd + wheel (or trackpad pinch): zoom around the cursor. The wheel alone keeps scrolling the page.
  cv.addEventListener("wheel", e => {
    if (p.type === "map" && window.MAPPA && p._a && MAPPA.wheel(p, e, rect(e), recty(e))) return;     // mappa.js: the wheel alone zooms the map
    if (!(e.ctrlKey || e.metaKey) && p._a && p.zoom && p.type !== "map" && Math.abs(e.deltaX) > Math.abs(e.deltaY)) {      // trackpad: two fingers sideways pan the zoomed x axis (vertical scroll still moves the page)
      e.preventDefault(); const a = p._a, span = a.x1 - a.x0, dx = e.deltaX / (a.W - M.l - M.r) * span;
      if (!p._wz || Date.now() - p._wz > 600) pushZh(p); p._wz = Date.now();                // a burst of sideways steps is one step
      p.zoom = clampView(a.x0 + dx, a.x1 + dx, a.full[0], a.full[1]); drawSoon(p); return;
    }
    if (!(e.ctrlKey || e.metaKey) || !p._a) return;
    e.preventDefault();
    const a = p._a, f = ASSE.wheelFactor(e), x = xd(rect(e));
    if (!p._wz || Date.now() - p._wz > 600) pushZh(p); p._wz = Date.now();                // a burst of wheel steps is one zoom for the history
    if (rect(e) < M.l && canYZ(a)) { const v = a.yinv(recty(e)); zoomYTo(p, v - (v - a.ymin) * f, v + (a.ymax - v) * f); uiSave(); return; }      // over the y axis: only the vertical scale changes
    if (a.map) { const y = a.mzAt(recty(e)); p.zoomY = clampView(y - (y - a.y0) * f, y + (a.y1 - y) * f, a.fullY[0], a.fullY[1]); return void zoomTo(p, x - (x - a.x0) * f, x + (a.x1 - x) * f); }
    const q = p._ds && p.zoom ? p.zoom : [a.x0, a.x1], t = Math.max(a.full[0], Math.min(a.full[1], q[0] + (rect(e) - M.l) / (a.W - M.l - M.r) * (q[1] - q[0]))); p.zoom = clampView(t - (t - q[0]) * f, t + (q[1] - t) * f, a.full[0], a.full[1]); drawSoon(p);      // the steps of one frame = one drawing (120 traces of 50 000 scans: ~50 ms each); a step whose view is not drawn yet starts from it
  }, { passive: false });
  cv.ondblclick = async e => { if (ASSE.axisReset(p, e, !!canYZ(p._a))) return;      // the numbers of an axis: that axis alone goes back (asse.js)
    const hit = (p._a?.lbls || []).find(b => b.ann && rect(e) >= b.x && rect(e) <= b.x + b.w && recty(e) >= b.y && recty(e) <= b.y + b.h);
    if (p.type === "map") {                                              // zoomed = whole view; whole map = the spectrum at that RT (the double tap does the same: mappa.js)
      if (hit) return void editAnn(p, hit.ann);
      if (window.MAPPA && p._a && p._a.map && Date.now() - (MAPPA.st(p).dtap || 0) < 600) return;      // the double tap has already done it
      if (window.MAPPA) MAPPA.dbl(p, rect(e)); else { pushZh(p); p.zoom = null; p.zoomY = null; p.sel = null; draw(p); uiSave(); }
      return;
    }
    // every other graph, from the registry: annotation = edit it; zoomed = whole view (Esc / undo reverts); not zoomed = the graph's main action
    const x = xd(rect(e)), ds = p._dsel; p._dsel = null;
    if (!p.sel && ds && e.timeStamp - ds[1] < 800 && x >= ds[0][0] && x <= ds[0][1]) { p.sel = ds[0]; draw(p); }      // the first click of the pair cleared the range it was in: the double click is for that range
    await AZIONI.doubleClick({ view: p.type, p, x, k: p.type === "spec" ? 0 : nearestFile(p, x), near: hit && hit.ann, e, dbl: true, a: p._a, m: null, has: false });
  };
  // no dragging needed (WCAG 2.5.7): on the focused chart + and - zoom, [ and ] move the visible range, 0 shows everything
  cv.addEventListener("keydown", e => {
    const a = p._a; if (e.ctrlKey || e.metaKey || e.altKey || !a || !a.full || p.type === "map" || e.target !== cv) return;
    const span = a.x1 - a.x0, c = p.cur != null && p.cur >= a.x0 && p.cur <= a.x1 ? p.cur : (a.x0 + a.x1) / 2;
    const z = e.key === "+" || e.key === "=" ? [c - (c - a.x0) / 2, c + (a.x1 - c) / 2] : e.key === "-" || e.key === "_" ? [a.x0 - span / 2, a.x1 + span / 2]
      : e.key === "[" ? [a.x0 - span / 4, a.x1 - span / 4] : e.key === "]" ? [a.x0 + span / 4, a.x1 + span / 4] : e.key === "0" ? [a.full[0], a.full[1]] : null;
    if (!z) return;
    e.preventDefault(); pushZh(p); p.zoom = clampView(z[0], z[1], a.full[0], a.full[1]); draw(p); uiSave();
  });
  cv.addEventListener("keydown", e => {        // Shift+F10 and the Menu key: the menu of the right click (WCAG 2.1.1); the map has its own (mappa.js)
    if (e.target !== cv || p.type === "map" || !(e.key === "ContextMenu" || e.key === "F10" && e.shiftKey)) return;
    e.preventDefault(); e.stopPropagation(); kbdMenu(p);
  });
  cv.oncontextmenu = e => { if (p.type === "map" && window.MAPPA && MAPPA.ctx(p, e, rect(e), recty(e))) return; if (p.type === "spec" && p._a && measCtx(p, rect(e), recty(e))) { e.preventDefault(); hideHover(p); return; } hideHover(p); const pk = window.ETPK && ETPK.hit(p, rect(e), recty(e)); if (pk) ctxFor(p, e, pk.rt, pk.ax, pk.ay); else ctxFor(p, e, xd(rect(e)), rect(e), recty(e)); };   // map: right click locks (mappa.js)
  if (p.type === "map" && window.MAPPA) MAPPA.init(p);
}
// high resolution only: the scan of the file (survey or product ions) closest in time to x, found by the server; null for any other file (the window around x is used)
async function nearScan(k, x) {
  const f = E.files[k]; if (!f || !window.HR || !HR.isHr(f, f.lv)) return null;
  try { const j = await J(`api/nearest_scan?k=${k}&rt=${x}&level=${f.lv || 1}`); return j && j.rt != null ? j : null; } catch (e) { return null; }
}
const NEAR = 1e-4;                                      // half width (min) of the window around the RT of one exact scan
const scanStep = () => { const f = scanFiles(tabFiles())[0]; return f ? Math.max((f.rt_max - f.rt_min) / Math.max(f.ms1 + f.ms2 - 1, 1), 0.005) : 0.02; };
/** @param {Pannello} p @param {number} x */
function nearestFile(p, x) {
  const a = p._a; if (a && a.map) return a.f.k; if (!a || !a.sr) return scanFiles(shownFor(p))[0]?.k ?? 0;
  const cur = E.files[E.cur], sel = cur && scanFiles([cur]).length && a.sr.find(s => s.k === cur.k);      // the file selected in the side panel wins: overlaid TICs never make the scans (or the spectrum) jump to another file
  if (sel) return sel.k;
  /** @type {{ v: number, k: number } | null} */
  let best = null;
  a.sr.forEach(s => { if (E.files[s.k]?.kind === "mrm") return; const v = (s.ym || s.ys)[nearIdx(s.x, x)]; if (!best || v > best.v) best = { v, k: s.k }; });
  return best ? /** @type {{ k: number }} */ (best).k : (scanFiles(tabFiles())[0]?.k ?? 0);
}
function pushLinked(p, r0, r1, k, keepZoom, o = {}) {
  if (fsPanel()) return;                                      // full screen: the panels underneath stay exactly as they were
  if (!o.step) { p._msg = null; p._sk = null; }              // a click or a drag starts a new walk: the axes of the spectrum are free again
  E.panels.filter(s => s.type === "spec" && s.link === p.id && !(o.ms && s.uv)).forEach(s => {
    const sh = s.uv && window.DISP ? DISP.pdaShift(p) : 0; const mid = s.uv && !o.average ? (r0 + r1) / 2 : null; s._dly = sh; s.r0 = (mid ?? r0) - sh; s.r1 = (mid ?? r1) - sh; if (!(s.kSet && E.files[s.k]?.vis && !E.files[s.k].gone) && (!s.uv || E.files[k]?.pda)) { s.k = k; s.kSet = false; } s.si = o.i ?? null; if (o.dir) s._dir = o.dir;
    s.averageWindow = o.average && !s.uv ? [r0, r1] : undefined;
    if (!keepZoom) s.zoom = null;
    if (!o.step) { s.lock = null; ctl(s); }                  // no rebuilding of the controls while scrolling
    if (o.step) scAhead(s);
    drawSoon(s);
  });
}
/** The UV spectrum module (uv-spettro.js), loaded on first use; also the way in for mzFinder's UV-Vis slot (`openSlot`). */
async function uvMod() {
  if (!window.UVSPEC) window.UVSPEC = await window.sayLoading(import("./uv-spettro.js"));
  return window.UVSPEC;
}
/** A UV spectrum of the DAD under panel `from`. @param {any} from @param {number} k @param {number} r0 @param {number} r1 @param {string} [via] */
async function uvOpen(from, k, r0, r1, via) { return (await uvMod()).open(from, k, r0, r1, via); }
/** The controls of a DAD chromatogram: the XWC split button (xwc.js) instead of "XIC", and the band of the trace in nm. @param {any} p @returns {string} */
function wlCtl(p) {
  const pda = p.kind === "pda";
  if (p._kw !== undefined && p._kw !== p.kind && (pda || p._kw === "pda")) p.mz0 = p.mz1 = p.xw = null;      // m/z and nm ranges differ: a new kind clears them
  p._kw = p.kind;
  if (pda) { p.mz0 ??= p.mz1; p.mz1 ??= p.mz0; }      // a wavelength range has both ends, or none
  if (pda || p._xw) xwc().then(m => m.dress(p));   // the XIC / XWC button reads p (azioni-barra.js)
  AZIONI.refresh({ view: p.type, p });
  return !pda ? "" : `<label class="muted" title="${I18N.t("ctl.wl.title")}"><i>λ</i> ${I18N.t("ctl.range.from")} <input data-o="mz0" class="mzf" inputmode="decimal" autocomplete="off" value="${p.mz0 == null ? "" : fmz(p.mz0)}"> ${I18N.t("ctl.range.to")} <input data-o="mz1" class="mzf" inputmode="decimal" autocomplete="off" value="${p.mz1 == null ? "" : fmz(p.mz1)}"> nm</label>`;
}
const xwc = async () => window.XWC ||= await import("./xwc.js");
/** An XWC (DAD trace at nm0..nm1) under panel `from`; no band: the engine's. @param {any} from @param {number} [nm0] @param {number} [nm1] @param {number} [k] */
async function wlOpen(from, nm0, nm1, k) {
  if (nm0 == null) return (await xwc()).press(from, false);
  if (!window.UVSPEC) window.UVSPEC = await window.sayLoading(import("./uv-spettro.js"));
  return window.UVSPEC.openWl(from, nm0, nm1, k);
}
// A new spectrum from a chromatogram (double click, right click) is the "live" one: it sits right under the chromatogram (the older ones slide down),
// and only it follows clicks, cursor, arrows and selections. The older ones are frozen: they keep their time in the title and stay children of the
// chromatogram (src) so they travel with it. Closing the live one promotes nobody; "Ricollega al cromatogramma" in a spectrum's menu makes it live again.
function stackAfter(p, anchor) {
  if (!p.full || !anchor.full || !p.el || !anchor.el) return;
  const st = stackOrder().filter(q => q !== p); st.splice(st.indexOf(anchor) + 1, 0, p);
  placeRows(st);
  E.panels.sort(LAYOUT.ordine);
}
function freezeSpec(s) {
  if (!s.link) return;
  s.src = s.src || s.link; s.link = null;
  if (/^@(spec|product)/.test(s.title) && s.r0 != null) s.title = s.level > 1 ? ptProduct(s.prec) : PT.spec;   // the time is written once, next to the title (.rtl)
  ctl(s); rtLabel(s);   // the retention time next to the title: freezing redraws nothing (drawSized), so afterDraw would not write it
}
function liveSpec(s, from) {
  E.panels.filter(q => q !== s && q.type === "spec" && q.link === from.id).forEach(freezeSpec);
  s.link = from.id; s.src = from.id; ctl(s);
  if (from.cur != null && (s.uv || s.r0 == null)) { const dt = s.uv ? 0 : scanStep() / 2, sh = s.uv && window.DISP ? DISP.pdaShift(from) : 0; s.r0 = from.cur - dt - sh; s.r1 = from.cur + dt - sh; }
  draw(s); uiSave();
}
COMMANDS.handler("panel.link", { read: p => JSON.stringify([p.link ?? null, p.src ?? null, p.title, p.r0 ?? null, p.r1 ?? null]), apply: (p, snap) => { [p.link, p.src, p.title, p.r0, p.r1] = JSON.parse(snap); p.link = HISTORY.idNow(p.link); p.src = HISTORY.idNow(p.src); ctl(p); rtLabel(p); } });   // freeze/follow from the menu or the bar is one undoable step; the freeze of newSpec belongs to the step that opens the spectrum (openWithUndo)
/** @param {any} s */
const spLinkFreeze = s => COMMANDS.run("panel.link", s, () => freezeSpec(s));
/** @param {any} s @param {any} from */
const spLinkFollow = (s, from) => COMMANDS.run("panel.link", s, () => liveSpec(s, from));
function newSpec(from, r0, r1, k, link = from.id, extra = {}) {
  const state = COMMANDS.handlerOf("panel.link").read;
  const frozen = link ? E.panels.filter(q => q.type === "spec" && q.link === from.id).map(q => { const live = state(q); freezeSpec(q); return { id: q.id, live, still: state(q) }; }) : [];
  // Selected ranges include chromatograms, maps and background-subtracted spectra.
  const averageWindow = r0 < r1 && from.sel?.[0] === r0 && from.sel[1] === r1 ? [r0, r1] : undefined;
  const s = addPanel("spec", { link, src: from.id, k, r0, r1, averageWindow, level: E.files[k]?.lv || 1, prec: from.tab === "ms2" ? from.prec : null, title: from.tab === "ms2" ? ptProduct(from.prec) : PT.spec, ...extra });
  
  // Disable transition temporarily so it doesn't fly from the bottom
  s.el.classList.add("drag");
  s.y = from.y + from.h;
  s.el.style.top = s.y + "px";
  void s.el.offsetHeight; // force reflow
  s.el.classList.remove("drag");
  
  stackAfter(s, from); relayout(); fitHost();
  // Do NOT reveal(s) so the viewport does not shift randomly
  return openWithUndo(s, frozen);
}

// The peak a click on the spectrum means: a click inside the box of a peak label gives exactly that peak; otherwise the peak the mouse box highlights (p._a.snap).
// Hover, right-click menu, ruler and XIC all use it, so the m/z they show is always the same.
function specPick(p, px, py) {
  const a = p._a; if (!a) return null;
  // inside the box of a precursor flag (`ion`): that precursor, wherever the pointer is along x (the hover box names it)
  const fl = (globalThis.DDAMARK && DDAMARK.flagAt(p, px, py)) || (a.lbls || []).find(l => l.ion != null && px >= l.x && px <= l.x + l.w && py >= l.y && py <= l.y + l.h);
  if (fl) return fl.ion;
  const lb = (a.lbls || []).find(l => l.m != null && px >= l.x && px <= l.x + l.w && py >= l.y && py <= l.y + l.h);
  if (lb) return lb.m;
  const s = a.snap && a.snap(px); return s ? s.m : null;
}
// Low resolution: a peak of a Full Scan spectrum that is the precursor of MS2 scans of an open file (the axis is about 0.3 Da above the nominal mass): the product-ion
// spectrum of the scan nearest in time to this spectrum
const ms2OfPeak = (p, m) => p.level === 1 && !(p._a && p._a.hrp) && typeof ms2Exps === "function" ? ms2Exps().find(e => e.prec != null && Math.abs(e.prec - m) <= 0.6) : null;
async function extractMs2(p, e) {
  setTab("ms2");
  await ms2Goto(e.prec);
  const c = ms2PairOf(e.prec); if (!c) return;
  let sp = E.panels.find(q => q.type === "spec" && q.link === c.id && q.el); if (!sp) { sp = newSpec(c, null, null, e.k ?? tabFiles("ms2")[0].k); sp.level = lvN(sp.k); }      // the chromatogram alone (no spectrum yet): the spectrum is created
  const rt = p.r0 != null && p.r1 != null ? (p.r0 + p.r1) / 2 : null; if (rt == null) return;
  const sn = c._a && c._a.sr ? ms2Near(c, rt, 0) : null; if (!sn) return;
  c.cur = sn.rt; Object.assign(sp, { k: sn.k, level: lvN(sn.k), r0: sn.rt - sn.g / 2, r1: sn.rt + sn.g / 2, zoom: null });
  ctl(sp); draw(c); draw(sp); uiSave();
}
// the right-click menu opened from the keyboard: where the letters of the chart act too (chartContext, azioni.js)
function kbdMenu(p) {
  const a = p._a; if (!a || !a.X) return;
  const r = p.cv.getBoundingClientRect(), { x, px, py } = AZIONI.chartContext(p, null);
  hideHover(p); ctxFor(p, { preventDefault() {}, clientX: r.left + px, clientY: r.top + py, kbd: true }, x, px, py);
}
function ctxFor(p, e, x, px, py) {
  if (!p._a) return e.preventDefault();
  if (!window.PANELMENU) { e.preventDefault(); loadScript("panel-menu.js").then(() => ctxFor(p, e, x, px, py)); return; }
  const items = [];
  const inLbl = a => (p._a.lbls || []).some(l => l.ann === a && px >= l.x && px <= l.x + l.w && py >= l.y && py <= l.y + l.h);
  const near = p.anns.find(a => a.x >= p._a.x0 && a.x <= p._a.x1 && (inLbl(a) || Math.abs(p._a.X(a.x) - px) < 14));
  if (p.type === "map") {
    const a = p._a, mz = a.mzAt(py), lab = mz.toFixed(mzd(p)), f = a.f, dt = scanStep();
    items.push({ label: I18N.t("ctx.map.where", { rt: x.toFixed(2), mz: lab, file: f.label }), dim: true }, "-");
    items.push({ label: I18N.t("ctx.map.xic", { mz: lab }), fn: () => openXic(null, { mz, obs: true }) });
    tabPanels().filter(q => q.type === "xic").forEach(q => items.push({ label: I18N.t("ctx.map.addTo", { mz: lab, panel: ptitle(q.title) }), fn: () => openXic(q, { mz, obs: true }) }));
    items.push("-");
    if (p.sel) items.push({ label: I18N.t("ctx.spec.avgSel"), fn: () => newSpec(p, p.sel[0], p.sel[1], f.k) });
    items.push({ label: I18N.t("ctx.spec.atRt"), fn: () => newSpec(p, x - dt / 2, x + dt / 2, f.k) });
  } else if (p.type === "spec" && p.uv) {
    items.push({ label: I18N.t("ctx.uv.where", { nm: Math.round(x) }), dim: true }, "-", ...AZIONI.forContext({ view: "uv", p, x, px, py, e, near }));
  } else if (p.type === "spec") {                              // the actions of the registry actions/1 (spettro.js and the modules that add theirs)
    const a = p._a, m = specPick(p, px, py);                  // the SAME peak that the label and the mouse box show; on empty space the m/z entries are grey
    const has = m != null, lab = has ? m.toFixed(mzd(p, p.level)) : "…";
    p._pm = has ? m : null;
    items.push({ label: has ? `m/z ${lab}` : I18N.t("ctx.spec.noPeak"), dim: true }, "-",
      ...AZIONI.forContext({ view: "spec", p, a, m, has, lab, e, px, py, near, pol: a.data[0].f && a.data[0].f.polarity }));
    if (window.INF) { const im = INF.menuPeak(p, m); if (im.length) items.push("-", ...im); }      // MSn infusion: fragment this ion, back to the precursor, Mean | Sum
  } else {
    const k = nearestFile(p, x);
    items.push({ label: I18N.t("ctx.chrom.where", { rt: x.toFixed(2), file: E.files[k]?.label || "" }), dim: true }, "-",
      ...AZIONI.forContext({ view: p.type, p, x, k, near, px, py, e }));
  }
  menu(e, items);
}

// ---------------------------------------------------------------- actions of the right-click menu of the chromatogram, XIC and MRM (registry actions/1, azioni.js)
// c = { view: p.type, p, x: RT under the pointer, k: nearest file, near: annotation under the pointer, px, py, e }; modules add theirs (visualizza.js, gradiente.js, dda.js, libreria.js, compare…, picchi.js, grafici.js)
(() => {
  const V = ["chrom", "xic", "mrm"], T = I18N.t.bind(I18N);
  /** @param {any} o */
  const reg = o => AZIONI.register({ views: V, ...o });
  // the spectra of a trace: not for the MRM (it has no scans to average); not in the menu: a click or drag, the double click and Enter already do it
  /** @param {any} c */
  const spettri = c => ESP.spettri(c.p);
  reg({ id: "chrom.avgSel", menu: false, group: "extract", visible: spettri, available: /** @param {any} c */ c => !!c.p.sel && c.p.kind !== "pda", name: () => T("ctx.spec.avgSel"), shortcut: { key: "Enter", where: "chart", label: "scorc.spettroSel" }, doubleClickOrder: 1.5, doubleClick: /** @param {any} c */ c => !!c.p.sel && c.p.kind !== "pda" && !!c.p._a && c.x >= c.p.sel[0] && c.x <= c.p.sel[1] && !c.p.el.classList.contains("max"), run: /** @param {any} c */ c => { const [r0, r1] = c.p.sel; newSpec(c.p, r0, r1, nearestFile(c.p, (r0 + r1) / 2)); } });  // inside the dragged range: double click / Enter; `doubleClickOrder` 1.5 < view.resetZoom, so the selection beats the zoom
  reg({ id: "chrom.specAtRt", menu: false, group: "extract", visible: spettri, shortcut: { key: "Enter", where: "chart", label: "scorc.spettro" }, name: () => T("ctx.spec.atRt"),
    doubleClick: /** @param {any} c */ c => !!c.p._a && !!E.files[c.k] && E.files[c.k].kind !== "mrm" && !c.p.el.classList.contains("max"),      // a MRM file has no spectra; full screen: nobody would see the new panel
    run: /** @param {any} c */ async c => {
      const { p, x, k } = c, dt = scanStep(), sn = ESP.di(p) === "ms2" && p.type === "chrom" ? ms2Near(p, x, 0) : null;
      let r0 = x - dt / 2, r1 = x + dt / 2, kk = k, at = x;
      if (sn) { r0 = sn.rt - sn.g / 2; r1 = sn.rt + sn.g / 2; kk = sn.k; at = sn.rt; }
      else { const n = await nearScan(kk, x); if (n) { r0 = n.rt - NEAR; r1 = n.rt + NEAR; at = n.rt; } }
      if (c.dbl) p.sel = null;
      p.cur = at; newSpec(p, r0, r1, kk);          // every new spectrum is LIVE right under the chromatogram; the previous ones freeze
      if (c.dbl) draw(p);
    } });
  // DAD trace: the double click gives the UV spectrum at that time (shifted back by «Allinea DAD e massa»), a selection the mean
  /** @param {any} p */
  const pdaT = p => (window.DISP ? DISP.pdaShift(p) : 0);
  reg({ id: "chrom.uvAtRt", group: "extract", views: ["chrom"], visible: /** @param {any} c */ c => c.p.kind === "pda", name: () => T("ctx.uv.atRt"), doubleClickOrder: 3,
    doubleClick: /** @param {any} c */ c => c.p.kind === "pda" && !!c.p._a && !c.p.el.classList.contains("max"),
    run: /** @param {any} c */ c => { if (c.dbl) { c.p.sel = null; c.p.cur = c.x; draw(c.p); } return uvOpen(c.p, c.k, c.x - pdaT(c.p), c.x - pdaT(c.p), c.dbl ? "dbl" : "menu"); } });
  reg({ id: "chrom.uvAvgSel", group: "extract", views: ["chrom"], visible: /** @param {any} c */ c => c.p.kind === "pda", available: /** @param {any} c */ c => !!c.p.sel, name: () => T("ctx.uv.avgSel"),
    run: /** @param {any} c */ c => uvOpen(c.p, c.k, c.p.sel[0] - pdaT(c.p), c.p.sel[1] - pdaT(c.p)) });
  // UV peak purity (dad-purezza.js, lazy): the integration under the pointer, else the selected one, else the dragged range
  /** @param {any} c @returns {number[] | null} */
  const purRange = c => { const it = (c.p.ints || []).find((/** @type {any} */ i) => c.x >= iLo(i) && c.x <= iHi(i)) || (c.p.ints || []).find((/** @type {any} */ i) => i.id === c.p.isel); return it ? [iLo(it), iHi(it)] : c.p.sel ? [c.p.sel[0], c.p.sel[1]] : null; };
  reg({ id: "chrom.uvPurity", group: "extract", views: ["chrom"], visible: /** @param {any} c */ c => c.p.kind === "pda", available: /** @param {any} c */ c => !!purRange(c), name: () => T("ctx.uv.purity"), tip: () => T("uvpur.menu.tip"),
    run: /** @param {any} c */ c => { const r = purRange(c); if (r) loadScript("m:dad-purezza.js").then(() => /** @type {any} */ (window).DADPUR.open(c.k, r[0] - pdaT(c.p), r[1] - pdaT(c.p), pdaT(c.p))); } });
  reg({ id: "chrom.wl", group: "xic", views: ["chrom"], visible: /** @param {any} c */ c => c.p.kind === "pda", shortcut: { key: "x", where: "chart", label: "scorc.wl" }, name: () => T("ctx.chrom.wl"), run: /** @param {any} c */ c => wlOpen(c.p) });
  reg({ id: "chrom.xic", group: "xic", views: ["chrom"], visible: /** @param {any} c */ c => c.p.kind !== "pda" && !(window.SIMUI && SIMUI.ions(c.p).length), shortcut: { key: "x", where: "chart", label: "scorc.xic" }, name: () => T("ctx.chrom.xic"), run: /** @param {any} c */ c => openXic(null, { after: c.p }) });
  // the one entry of the XIC dialog outside a chart: the hint of the panel bar, key X in the Data view, Search (barra.js); available only with scan data
  reg({ id: "data.xic", group: "xic", views: ["data", "map"], menu: false, shortcut: { key: "x", where: "view", label: "scorc.xic" }, name: () => T("ctx.chrom.xic"), available: () => typeof S !== "undefined" && S.view === "data" && !!S.sess && !!window.hasScanData?.(), run: /** @param {any} c */ c => openXic(c.p && c.p.type === "xic" && E.panels.includes(c.p) ? c.p : null, c.p && E.panels.includes(c.p) && c.p.type !== "xic" ? { after: c.p } : {}) });
  reg({ id: "xic.addIon", group: "xic", views: ["xic"], shortcut: { key: "x", where: "chart", label: "scorc.xic" }, name: () => T("ctx.chrom.addIon"), run: /** @param {any} c */ c => openXic(c.p) });
  reg({ id: "chrom.annotate", group: "tools", order: 9, name: () => T("ctx.annotate.point"),
    run: /** @param {any} c */ async c => { const v = await ask(T("ctx.annotate.prompt", { rt: c.x.toFixed(2) }), ""); if (v) { COMMANDS.run("spec.annotation", c.p, () => c.p.anns.push({ x: c.x, text: v })); draw(c.p); } } });
})();

// the actions common to every graph but the map (registry actions/1): zoom reset (first in the menu, grey without a zoom) and the annotations (last, grey away from one);
// the double click takes the first of them that applies (an annotation, then the zoom)
/** @param {any} p @param {any} ann */
async function editAnn(p, ann) {
  const v = await ask(I18N.t("ctx.ann.prompt"), ann.text);
  if (v == null) return;
  COMMANDS.run("spec.annotation", p, () => { if (v === "") p.anns = p.anns.filter(/** @param {any} a */ a => a !== ann); else ann.text = v; });
  draw(p);
}
(() => {
  const V = ["spec", "chrom", "xic", "mrm"], T = I18N.t.bind(I18N);
  /** @param {any} o */
  const reg = o => AZIONI.register({ views: V, ...o });
  reg({ id: "view.resetZoom", group: "reset", scope: "panel", available: /** @param {any} c */ c => !!(c.p.zoom || c.p.zoomY), doubleClick: /** @param {any} c */ c => !!(c.p.zoom || c.p.zoomY), doubleClickOrder: 2,
    name: () => T("ctx.resetZoom"), run: /** @param {any} c */ c => { pushZh(c.p); c.p.zoom = null; c.p.zoomY = null; if (c.dbl) c.p.sel = null; draw(c.p); if (c.dbl) uiSave(); } });
  reg({ id: "ann.edit", group: "ann", order: 1, visible: /** @param {any} c */ c => !!c.near, available: /** @param {any} c */ c => !!c.near, doubleClick: /** @param {any} c */ c => !!c.near, doubleClickOrder: 1,
    name: /** @param {any} c */ c => T("ctx.ann.edit", { text: c.near ? c.near.text : "…" }), run: /** @param {any} c */ c => editAnn(c.p, c.near) });
  reg({ id: "ann.delete", group: "ann", order: 2, visible: /** @param {any} c */ c => !!c.near, available: /** @param {any} c */ c => !!c.near,
    name: /** @param {any} c */ c => T("ctx.ann.delete", { text: c.near ? c.near.text : "…" }), run: /** @param {any} c */ c => { COMMANDS.run("spec.annotation", c.p, () => { c.p.anns = c.p.anns.filter(/** @param {any} a */ a => a !== c.near); }); draw(c.p); } });
})();

// ------------------------------------------------------------------ acquisition method (read from the mzML)
async function showMethod(sel) {
  const f = E.files[E.cur], held = METODO_M.any();      // the Agilent *.m method folders loaded outside any run (metodo-m.js) show here too
  if (!f) return held ? showHeldMethods("") : info(I18N.t("method.none"));
  // the window opens at once with a placeholder; the contents (several reads of the file) replace it when ready
  const dlg = Q("#bigdlg");
  if (!dlg.open) big(I18N.t("method.dialog.title"), `<div class="muted sm" role="status" data-mfile="loading">${EH(I18N.t("method.loading"))}</div>`);
  let m; try { m = await J("api/method?k=" + f.k); } catch (e_) { const e = /** @type {Lanciato} */ (e_); dlg.close(); return held ? showHeldMethods(I18N.t("method.error", { message: EH(e.message) })) : info(I18N.t("method.error", { message: EH(e.message) })); }
  const row = (a, b) => b == null || b === "" ? "" : `<tr><td class="muted">${EH(a)}</td><td>${EH(String(b))}</td></tr>`;   // values come from the file: always escaped here
  const pol = ["positive", "negative", "mixed", "unknown"].includes(m.polarity) ? I18N.t(`method.pol.${m.polarity}`) : m.polarity;
  const labs = m.lab || [], li = labs.length ? Math.min(Math.max(sel ?? m.lab_pick ?? 0, 0), labs.length - 1) : -1, lab = labs[li];
  const sp = m.scan_params && !m.scan_params.error ? m.scan_params : null;       // high resolution / DDA file: the parameters stored in the scans themselves
  let h = "";
  const sec = (title, body, extra = "") => `<section class="msec"><h4>${title}${extra}</h4>${body}</section>`;

  const N = (/** @type {any} */ v) => METODO_DOC.shown(v);       // every number of this window: two decimals (the rule of crates/mzlab-core/src/methodview.rs)
  const scanLike = m.kind === "full" || m.kind === "ms2";
  const expTbl = `<table>${row(I18N.t("method.row.polarity"), pol)}${scanLike ? row(I18N.t("method.row.massRange"), m.scan_window ? `m/z ${N(m.scan_window[0])}-${N(m.scan_window[1])}` : "") : ""}${row(I18N.t("method.row.duration"), m.rt_max > 0 ? `${N(m.rt_min)}-${N(m.rt_max)} min` : "")}${scanLike ? row(I18N.t("method.row.scans"), m.scans || "") + row(I18N.t("method.row.cycle"), m.cycle_s ? N(m.cycle_s) + " s" : "") : ""}${m.kind === "ms2" ? row(I18N.t("method.row.precursors"), m.precursors.map(N).join(", ")) + row(I18N.t("method.row.ce"), m.ce.length ? m.ce.map(N).join(", ") + " eV" : "") : ""}</table>`;
  const labName = x => x.sample ? I18N.t("method.name", { n: x.sample }) : x.name;       // «Metodo 1»: the .dam holds several methods, one per sample
  const trTbl = (window.SIMUI && SIMUI.methodTable(m.transitions)) ?? (m.transitions.length ? `<table><tr><th>${I18N.t("method.tr.name")}</th><th class="num">Q1 (m/z)</th><th class="num">Q3 (m/z)</th><th class="num">CE (eV)</th><th class="num">Dwell (ms)</th></tr>${m.transitions.map(t => `<tr><td>${EH(t.name || "")}</td><td class="num">${EH(t.q1 == null ? "—" : N(t.q1))}</td><td class="num">${EH(t.q3 == null ? "—" : N(t.q3))}</td><td class="num">${EH(t.ce == null ? "" : N(t.ce))}</td><td class="num">${t.dwell != null ? Math.round(t.dwell * 1000) : ""}</td></tr>`).join("")}</table>` : "");
  h += `<div class="msub"><span class="tag">${kindOf(f)}</span> <b>${EH(f.label)}</b> <span class="muted">· ${EH(m.instrument)} (${EH(m.serial)})</span>${labs.length || sp ? "" : ` <button type="button" class="go" id="m-load">${I18N.t("method.load")}</button>`} <button type="button" id="m-load-m">${I18N.t("method.load.dir")}</button></div><div class="mgrid">`;
  h += sec(I18N.t("method.sec.experiment"), `${expTbl}${trTbl}`);
  if (window.HR && HR.isHr(f, f.lv)) {       // high resolution: what the file says about itself and its instrument (the same body as the Flow Explore «File and instrument» tab)
    const fi = await J(`api/fileinfo?k=${f.k}`).catch(() => null);
    if (fi && !fi.error) { await loadScript("m:banco-file.js"); h += sec(I18N.t("cmd.fil.name"), `<div class="hri-body">${BFIL.fileHtml(fi)}</div>`); }
  }
  if (sp && !lab) {
    const n1 = sp.ms1, n2 = sp.ms2, nf = (v, d = 0) => v == null ? "" : (+v).toFixed(d), join = a => a.join(", ");
    const t1 = `<table>${row(I18N.t("method.row.analyzer"), n1.an)}${row(I18N.t("method.row.massRange"), n1.window ? `m/z ${N(n1.window[0])}-${N(n1.window[1])}` : "")}${row(I18N.t("method.row.resolution"), n1.res ? nf(n1.res) : "")}${row(I18N.t("method.row.inject"), n1.inject != null ? N(n1.inject) + " ms" : "")}${row(I18N.t("method.row.scansN"), nf(n1.n))}</table>`;
    const t2 = n2 ? `<table>${row(I18N.t("method.row.activation"), join(n2.act))}${row(I18N.t(n2.nce ? "method.row.ceNce" : "method.row.ce"), n2.ce.length ? n2.ce.map(N).join(", ") + (n2.nce ? "" : " eV") : "")}${row(I18N.t("method.row.isolation"), n2.iso.length ? "±" + n2.iso.map(N).join(", ") + " m/z" : "")}${row(I18N.t("method.row.analyzer"), n2.an)}${row(I18N.t("method.row.resolution"), n2.res ? nf(n2.res) : "")}${row(I18N.t("method.row.inject"), n2.inject != null ? N(n2.inject) + " ms" : "")}${row("MS2", I18N.t("method.row.ms2n", { n: nf(n2.n), per: n2.per_cycle }))}</table>` : "";
    h += sec(I18N.t("method.sec.scanParams"), `<div class="sm hw"><b>Full Scan (MS1)</b></div>${t1}${n2 ? `<div class="sm hw" style="margin-top:8px"><b>MS2</b></div>${t2}` : ""}`);
  }
  if (lab && lab.check && lab.check.length) {
    const ic = { ok: `<span style="color:var(--ok)">${I18N.t("method.check.ok")}</span>`, diff: `<span style="color:var(--bad)">${I18N.t("method.check.diff")}</span>`, na: `<span class="muted">${I18N.t("method.check.na")}</span>` }, mtx = x => x && x.key ? I18N.t(x.key, x.params) : String(x ?? "");
    const bad = lab.check.filter(r => r.status === "diff").length;
    h += sec(I18N.t("method.check.title"), `<table><tr><th>${I18N.t("method.check.what")}</th><th>${I18N.t("method.check.method")}</th><th>${I18N.t("method.check.file")}</th><th></th></tr>${lab.check.map(r => `<tr><td>${EH(mtx(r.what))}</td><td>${EH(mtx(r.method))}</td><td>${EH(mtx(r.data))}</td><td>${ic[r.status] || ""}</td></tr>`).join("")}</table>
      ${bad ? `<div class="sm" style="margin-top:4px;color:var(--bad)">${I18N.t("method.check.bad", { n: bad, another: labs.length > 1 ? I18N.t("method.check.another") : "" })}</div>` : ""}`);
  }
  if (lab) {
    const pr = a => a.map(s => `<tr><td class="muted">${EH(s.label)}</td><td>${s.id === "ihe" ? I18N.t(s.value ? "method.source.on" : "method.source.off") : s.value + " " + s.unit}</td></tr>`).join("");
    const pick = labs.length > 1 ? `<div class="sm" style="margin:2px 0 6px">${I18N.t("method.source.pick", { select: `<select id="m-sel">${labs.map((x, i) => `<option value="${i}" ${i === li ? "selected" : ""}>${EH(labName(x))}</option>`).join("")}</select>` })}</div>` : `<div class="muted sm" style="margin:2px 0 6px">${I18N.t("method.source.from", { name: EH(labName(lab)) })}</div>`;
    h += sec(I18N.t("method.source.title"), pick + (lab.error ? `<div class="fail">${EH(lab.error_key ? I18N.t(lab.error_key, lab.params) : lab.error)}</div>` : lab.source.length || lab.compound.length ? `<table>${pr(lab.source)}${pr(lab.compound)}</table>` : ""));
  }
  h += "</div>";
  // one fetch of file_method/1 (lazy): the LC program and the diode array come from the .dam when it has a gradient, else from the file's own method; both say where each value comes from
  const fm = await loadScript("m:metodo-file.js").then(async () => { const d = await METODO_FILE.load(f); return METODO_FILE.parts(d, lab && lab.lc ? lab.lc.view : null); }, () => ({ seg: "", lc: "", dad: "" }));
  h += fm.lc + fm.dad;
  if (held) h += await METODO_M.html(await J("api/metodo?k=" + f.k).then(r => (r || {}).method, () => null));       // the run's own method/1: the folders are checked against it
  h += await METODO_DOC.html(f, fm.seg);       // what the file itself says (method/1)
  h = h.replace(/m\/z/g, "<i>m/z</i>");   // m/z is always in italics
  if (!dlg.open) return;                             // closed meanwhile (Esc): the result is dropped
  Q("#bigtt").textContent = I18N.t("method.dialog.title"); Q("#bigbody").innerHTML = h;
  {
    const sl = Q("#m-sel"); if (sl) sl.onchange = () => showMethod(+sl.value);
    const ld = Q("#m-load"); if (ld) ld.onclick = loadMethod;
    METODO_M.bind(showMethod);
    METODO_DOC.bind(f);
  }
}
// only the Agilent *.m method folders (no data file selected, or the method of the file could not be read): `note` is already escaped HTML
async function showHeldMethods(note) {
  const d = Q("#bigdlg"); if (d.open) d.close();
  big(I18N.t("method.dialog.title"), `<div class="msub"><button type="button" id="m-load-m">${I18N.t("method.load.dir")}</button></div>` + (note ? `<div class="sm">${note}</div>` : "") + (await METODO_M.html()).replace(/m\/z/g, "<i>m/z</i>"));
  METODO_M.bind(showMethod);
}
// a method can also be loaded here, without going back to the start screen; the picker takes the formats the program reads (METHOD_FORMATS, shell.js) and a Thermo .meth, which a drop on the page opens as data
function loadMethod() {
  const inp = document.createElement("input"); inp.type = "file";
  inp.accept = [...(typeof METHOD_FORMATS !== "undefined" ? METHOD_FORMATS.map(x => x.ext) : [".dam"]), ".meth"].flatMap(x => [x, x.toUpperCase()]).join(",");
  inp.onchange = async () => {
    const fl = /** @type {FileList} */ (inp.files)[0]; if (!fl) return;
    try {
      const j = await (await fetch("api/upload?as=method&name=" + encodeURIComponent(fl.name), { method: "POST", body: fl })).json();
      if (j.error) throw I18N.err(j);
      if (typeof ST !== "undefined") { ST.methods = j.methods || ST.methods; renderMethods(); }
      await methodWarn(await methodMismatch(fl.name)); showMethod();
    } catch (e_) { const e = /** @type {Lanciato} */ (e_); info(I18N.t("method.error", { message: EH(e.message) })); }
  };
  inp.click();
}
// the method just loaded against the open sample: the engine's check rows (instrument, type, mass range, transitions...) that differ, as the text of a notice (methodWarn shows it); the load is never blocked
async function methodMismatch(/** @type {string} */ name) {
  const f = E.files[E.cur]; if (!f) return null;
  try {
    const m = await J("api/method?k=" + f.k), labs = m.lab || [], lab = labs.findLast((/** @type {any} */ x) => x.name === name) || labs[m.lab_pick ?? 0];       // the method just uploaded, not the one preselected for the file
    const mtx = (/** @type {any} */ x) => x && x.key ? I18N.t(x.key, x.params) : String(x ?? "");
    const diffs = lab && lab.check ? lab.check.filter((/** @type {any} */ r) => r.status === "diff") : [];
    if (!diffs.length) return null;
    const what = [...new Set(diffs.map((/** @type {any} */ r) => mtx(r.what)))].slice(0, 4).join(", ") + (diffs.length > 4 ? "…" : "");
    return { method: lab.name, note: I18N.t("method.load.mismatch", { method: EH(lab.name), file: EH(f.label), what: EH(what) }), typeOnly: diffs.every((/** @type {any} */ r) => r.what && r.what.key === "chk.type") };
  } catch (_) { return null; /* no method answer: the Method window says why */ }
}
Q("#np-method").onclick = () => showMethod();
// the reads of the window start when the pointer or the focus reaches the button: the answers are kept (lr-method.js), the click finds them ready or under way
let methodAhead = "";
Q("#np-method").onpointerenter = Q("#np-method").onfocus = () => {
  const f = E.files[E.cur], key = f ? `${f.k}:${f.label}` : "";
  if (!f || key === methodAhead) return;      // once per item: a pointer that comes back finds the answers kept
  methodAhead = key;
  for (const u of ["api/method?k=", "api/metodo?k=", "api/filemethod?k="]) J(u + f.k).catch(() => { methodAhead = ""; });
};

// ------------------------------------------------------------------ BioTransformer
function openBT() { window.open("https://biotransformer.ca/new", "_blank", "noopener"); }
window.openBT = openBT;

// ------------------------------------------------------------------ toolbar
Q("#np-chrom").onclick = () => reveal(openWithUndo(addPanel("chrom", { tab: suTab(tabNuovo()) })));
Q("#np-spec").onclick = () => {
  const t = tabNuovo(true), f = scanFiles(tabFiles(t).filter(x => x.vis))[0];
  if (!f) { nearMsg(I18N.t("ctl.selectScans")); return; }
  const panel = openWithUndo(addPanel("spec", { k: f.k, level: f.lv || 1, tab: suTab(t) }));
  setActive(panel); reveal(panel);
};
Q("#np-map").onclick = () => { const f = scanFiles(tabFiles("full").filter(x => x.vis))[0] || scanFiles(tabFiles("full"))[0]; reveal(openWithUndo(addPanel("map", { k: f?.k ?? 0, tab: "full" }))); };
Q("#np-mrm").onclick = () => reveal(openWithUndo(addPanel("mrm", { imode: "man", intf: "all", intfFixed: true })));
const closeAllBtn = Q("#np-closeall");
if (closeAllBtn) closeAllBtn.onclick = closeAllPanels;
let rzRaf = 0; addEventListener("resize", () => { fitWidth(); if (!rzRaf) rzRaf = FRAME.next(() => { rzRaf = 0; tabPanels().forEach(drawSized); }); });
document.addEventListener("tpview", e => { if (/** @type {CustomEvent} */ (e).detail.view === "data") setTimeout(() => { fitWidth(); tabPanels().forEach(drawSized); }, 0); });

// ------------------------------------------------------------------ formula -> m/z calculator (like «mass from formula» of Xcalibur)
// the calculator is a drop-down under its button (no dark backdrop): the graphs stay visible and usable; it closes with the button, Esc or the ×
const calcBox = Q("#calcdlg");
Object.defineProperty(calcBox, "open", {
  get: () => {
    if (window.BARRA && BARRA.isDataView() && calcBox.classList.contains("sb-docked")) return BARRA.isOpen("calc");
    return !calcBox.hidden;
  }
});
calcBox.close = () => {
  // the drop-down shown on the loading screen is not docked: the side panel has nothing to close
  if (window.BARRA && BARRA.isDataView() && calcBox.classList.contains("sb-docked")) return BARRA.close(true);
  const had = calcBox.contains(document.activeElement), b = Q("#np-calc2");   // a hidden field cannot keep the focus: back to the button that opens the calculator
  calcBox.hidden = true;
  if (had && b && b.offsetParent) b.focus();
};
function calcPlace() {
  const r = Q("#np-calc2").getBoundingClientRect(), w = Math.min(560, innerWidth - 16);
  calcBox.style.top = Math.round(r.bottom + 6) + "px"; calcBox.style.left = Math.max(8, Math.min(innerWidth - w - 8, r.left)) + "px";
}
// outside the Dati view the calculator is a drop-down under its toolbar button (in the Dati view it is the "Calcolatrice" panel of the drawer)
window.calcToggleFloat = () => {
  if (window.BARRA && BARRA.isDataView()) { BARRA.setTab("calc"); return; }           // where the side panel exists the calculator is part of its Adducts & losses page
  // before the Dati view is shown the dialog can still sit docked in the (invisible) side panel: take it out first, or the toggle would only "close" it
  if (calcBox.classList.contains("sb-docked") || calcBox.parentElement !== document.body) { document.body.appendChild(calcBox); calcBox.classList.remove("sb-docked"); calcBox.hidden = true; }
  if (!calcBox.hidden) return calcBox.close();
  calcBox.hidden = false; window.CLOSABLE?.add(calcBox, () => calcBox.close(), Q("#np-calc2"));
  calcPlace();
  Q("#calcin").focus();
  calcRun();
};
Q("#calcx").onclick = () => calcBox.close();
addEventListener("resize", () => { if (!calcBox.hidden && !calcBox.classList.contains("sb-docked")) calcPlace(); });
// two-step actions (second peak of a measure, second stretch of the internal blank): a label at the cursor says what the next click does and that Esc cancels
function pendHint(p, e) {
  const q = Q("#qtip"); if (!q) return; const k = pendKey(p);
  if (!k) { if (q._pd === p) { q.hidden = true; q._pd = null; } return; }
  q._pd = p; q.textContent = I18N.t(k); q.hidden = false;
  q.style.left = Math.max(6, Math.min(innerWidth - q.offsetWidth - 6, e.clientX + 12)) + "px"; q.style.top = Math.min(innerHeight - q.offsetHeight - 6, e.clientY + 16) + "px";
}
// the next click of a two-step action on this panel, as the i18n key of the cursor label (null: nothing pending)
function pendKey(p) {
  if (p.type === "spec" && p.meas && p.meas.ref != null) return "pend.peak";
  if (p.type === "spec" && window.XICBTN && XICBTN.pending(p)) return "xicbtn.pend";
  if (p._ibkA) return "pend.span";
  return null;
}
// Esc takes back the pending first step, then clears the measure (one press, one thing: azioni-esc.js)
ESC.registra({
  id: "misura", prio: 30,
  aperto: () => E.panels.some(q => pendKey(q)) || measAperta(E.active),
  chiudi: () => {
    const p = E.panels.find(q => pendKey(q)); if (!p) return measClear(E.active);
    const passo = () => {
      if (p._ibkA) p._ibkA = null; else { if (p.meas.list.length) p.meas.ref = null; else p.meas = null; }
      const q = Q("#qtip"); if (q && q._pd) { q.hidden = true; q._pd = null; }
      draw(p); uiSave();
      if (measAperta(E.active)) measClear(E.active);                          // the ruler goes away with the same press
    };
    if (p.type === "spec") COMMANDS.run("spec.ruler", p, passo); else passo();   // one press = one undo step
  },
});
document.addEventListener("keydown", e => {
  if (e.key !== "Escape") return;
  if (window.BARRA && BARRA.isDataView()) {
    const i = Q("#calcin");
    if (document.activeElement === i && i.value) {
      i.value = ""; CALC.fresh = false; calcRun();
    }
    return;                                                  // the drawer itself closes with Esc (barra.js)
  }
  if (calcBox.hidden) return;
  const i = Q("#calcin"); if (i.value) { i.value = ""; CALC.fresh = false; calcRun(); } else calcBox.close();      // Esc: first clear the field, then close
});
const CALC = { ans: 0, tape: /** @type {{ e: any, r: any }[]} */ ([]), fresh: false, expr: true };       // fresh: the field holds a result; a digit typed now starts a new calculation; expr: the last reading of the field was a calculation (or nothing yet)
// the field holds a CALCULATION (digits and + - x / ( )) -> big result, keypad and tape; or a chemical FORMULA -> table of the adducts
function calcTape() {
  const tp = Q("#calctape"); tp.hidden = !CALC.tape.length || !Q("#calcpad") || Q("#calcpad").hidden;
  tp.innerHTML = CALC.tape.map((r, i) => `<div data-i="${i}" title="${I18N.t("calc.tape.title")}">${EH(r.e)} = <b>${EH(r.r)}</b></div>`).join("");
  tp.querySelectorAll("div").forEach(d => d.onclick = () => { const r = CALC.tape[+d.dataset.i]; Q("#calcin").value = r.r; CALC.ans = parseFloat(r.r); CALC.fresh = true; calcRun(); Q("#calcin").focus(); });
}
async function calcEquals() {
  const t = Q("#calcin").value.trim(), r = await CALCQUI.read(t, CALC.ans);
  if (r.kind !== "num" || Q("#calcin").value.trim() !== t) return;                      // not a calculation, or typed on meanwhile
  const f = calcFmt(r.v); CALC.tape.unshift({ e: calcPretty(t.replace(/ans/gi, "Ans")), r: f }); CALC.tape.length = Math.min(CALC.tape.length, 10);
  CALC.ans = r.v; Q("#calcin").value = f; CALC.fresh = true; calcTape(); calcRun();      // the tape shows the new line at once; the rest waits for the reader
}
function calcKey(k) {
  const i = Q("#calcin");
  if (k === "=") return calcEquals();
  if (CALC.fresh && /[0-9(,.]/.test(k)) i.value = "";
  CALC.fresh = false;
  i.value = k === "C" ? "" : k === "\u2190" ? i.value.slice(0, -1) : i.value + k;
  i.focus(); calcRun();
}
Q("#calcpad").querySelectorAll("button").forEach(b => { b.onmousedown = ev => ev.preventDefault(); b.onclick = () => calcKey(b.dataset.k); });      // the field keeps the focus
Q("#calcin").onkeydown = ev => {
  if ((ev.key === "Enter" && CALC.expr) || ev.key === "=") { ev.preventDefault(); calcEquals(); return; }          // "=" typed is the = key of the keypad
  if (CALC.fresh && /^[0-9(,.]$/.test(ev.key)) ev.target.value = "";
  if ((ev.key || "").length === 1 || ev.key === "Backspace") CALC.fresh = false;
};
// the groups under the floating calculator («what can this number be?», calc-qui*.js) follow the field; docked in the Adducts & losses page the field is the page's,
// and «Cerca» only picks the tab: a difference goes to the Neutral losses, a formula to the Adducts
async function calcRun() {
  const t = Q("#calcin").value.trim(), sum = Q("#calcsum"), res = Q("#calcres"), pad = Q("#calcpad"), nlBtn = Q("#calc-nl");
  const r = await CALCQUI.read(t, CALC.ans);                                       // the one reader says whether the field holds a calculation or a formula
  if (Q("#calcin").value.trim() !== t) return;                                     // typed on meanwhile: the newer run draws
  const ex = r.kind !== "formula", docked = calcBox.classList.contains("sb-docked");
  CALC.expr = ex; pad.hidden = !ex; res.hidden = !ex;                    // the result well stays (empty) while the field is empty or only unfinished
  if (nlBtn) nlBtn.hidden = true; calcTape();
  if (CALCQUI.calc) CALCQUI.later(CALCQUI.calc);
  if (CALCQUI.refreshPage) CALCQUI.refreshPage();
  if (!t) { sum.innerHTML = ""; res.textContent = ""; return; }
  if (!ex) {
    if (docked && nlBtn) calcSearch(nlBtn, t, "adducts");
    return;
  }
  const num = r.kind === "num";
  res.textContent = num ? calcFmt(r.v) : "";
  // a difference picks Neutral losses, also after «=» when the field holds the result of the last line of the tape
  const diff = (/** @type {string} */ e) => /[0-9.,)]\s*[-−–]/.test(e);
  const isDiff = diff(t) || (CALC.fresh && CALC.tape.length > 0 && CALC.tape[0].r === t && diff(CALC.tape[0].e));
  if (nlBtn && num && Math.abs(r.v) > 0.0001) calcSearch(nlBtn, calcFmt(Math.abs(r.v)), isDiff ? "losses" : null);
  sum.innerHTML = r.err ? EH(r.err) : "";
}
/** The «Cerca» button of the calculator for value `v`, toward the tab `sub` of the Adducts & losses page (null: the tab shown). */
function calcSearch(/** @type {HTMLElement} */ b, /** @type {string} */ v, /** @type {string | null} */ sub) {
  b.hidden = false;
  b.title = I18N.t("calc.toLosses", { v });
  b.onclick = () => {
    if (window.BARRA && BARRA.isDataView()) { CALCQUI.search(null, sub); return; }
    calcBox.close();
    CALCQUI.search(v, sub || "losses");
  };
}
Q("#calcin").oninput = calcRun;

// the notes of a graph (spectrum, chromatogram, XIC, MRM) are one undoable action (commands.js)
COMMANDS.handler("spec.annotation", { read: p => JSON.stringify(p.anns || []), apply: (p, snap) => { p.anns = JSON.parse(snap); } });
