// @ts-strict
// After pannelli.js. Trace width in CSS pixels increases for dense lines and low-DPR screens (except on export).
const TRACE_LW = 1.6, TRACE_LW_DENSE = 1.3, lwk = () => !EXPORTING && (window.devicePixelRatio || 1) < 2 ? 1.25 : 1;
// ---- corrections (fondo.js): the difference with a reference, then ONE background on it; nothing is clipped. Internal blank: a stretch chosen by the student (say 0-2 min)
// gives one level or a line (p.fondo.ib = { mode: "mean" | "median" | "line", a: [t0, t1], b: second stretch of a line }), subtracted from each trace on its own.
const ibkRange = (a, d = 1) => `${+a[0].toFixed(d)}-${+a[1].toFixed(d)} min`;
const ibkRanges = ib => ib.mode === "line" && ib.b ? I18N.t("ibk.and", { a: ibkRange(ib.a), b: ibkRange(ib.b) }) : ibkRange(ib.a);
const fondoText = p => (ibOf(p) ? ibkText(ibOf(p)) : p.fondo && p.fondo.mode === "auto" ? I18N.t("fondo.auto.text", { w: p.fondo.w }) : FONDOPOLY.is(p.fondo) ? FONDOPOLY.text(p.fondo) : ibkText(null));
const corrText = p => { const r = window.SUBREF ? SUBREF.text(p) : "", f = p.fondo && p.fondo.mode !== "none"; return r ? (f ? fondoText(p) + " · " : "") + r : fondoText(p); };
const ibkStat = ib => I18N.t(`ibk.${ib.mode}`);
const ibkText = ib => !ib ? I18N.t("ibk.no") : I18N.t("ibk.yes", { ranges: ibkRanges(ib), stat: ibkStat(ib), clip: "" });
// the mass-defect-filtered chromatogram of one file (`/api/mdf`, search box «mdf 0.90-0.99»): the same {rt, y} as getXic
const getMdf = (/** @type {string | number} */ k, /** @type {number[]} */ md, /** @type {number[]} */ mz, /** @type {number} */ lv) =>
  memo(`d${k}|${md}|${mz}|${lv}`, () => J(`api/mdf?k=${k}&md=${md[0]}-${md[1]}&mz0=${mz[0]}&mz1=${mz[1]}&ms_level=${lv}`).then((/** @type {any} */ j) => ({ rt: j.rt, y: j.y })));
async function diffTrace(p, s, o0) {
  const f = E.files[s.k]; if (!f) return null;
  const o = { ...o0, clip: false };                               // the numbers are never clipped: «negativi a 0» is only a way of drawing
  if (p.type === "xic") {
    const tr = p.traces.find(t => t.id === s.tid) || {};
    if (tr.mdf || tr.lost) return null;      // a mass-defect trace has no single m/z to subtract
    const a = tr.ion && window.HR ? HR.xicArgs(f, tr, p) : [s.mz, tr.w ?? p.tol];
    const j = await memo(`dx${s.k}|${a[0]}|${a[1]}|${f.lv}${SUBREF.qs(o)}`, () => SUBREF.qs(o) ? J(`api/xic?k=${s.k}&mz=${a[0]}&tol=${a[1]}&level=${f.lv}${SUBREF.qs(o)}`) : xicBin(`api/xicbin?k=${s.k}&mz=${a[0]}&tol=${a[1]}&level=${f.lv}`));
    return j.traces[0];
  }
  if (p.type === "chrom") {
    const pda = p.kind === "pda", lv = p.flv ?? f.lv, prec = !pda && f.kind === "ms2" ? p.prec : null;
    return memo(`dc${s.k}|${p.kind}|${lv}|${p.mz0 ?? ""}|${p.mz1 ?? ""}|${prec ?? ""}|${p.filt ?? ""}${SUBREF.qs(o)}`,
      () => J(`api/chrom?k=${s.k}&kind=${p.kind}&level=${lv}` + (p.mz0 != null ? `&mz0=${p.mz0}` : "") + (p.mz1 != null ? `&mz1=${p.mz1}` : "") + (prec ? `&prec=${prec}` : "") + FT(p.filt) + SUBREF.qs(o)));
  }
  const j = await memo(`dm${s.k}${SUBREF.qs(o)}`, () => J(`api/mrm?k=${s.k}${SUBREF.qs(o)}`));
  const t = SIMUI.numbered(j.files[0].transitions).find(q => trKey(q) === s.ion);
  return t && !t.nodiff ? t : null;
}
// The key of a transition: «Q1>Q3» («Q1>Q3 #2» for a second channel of those masses), Q1 alone for a SIM ion; masses as in the ids of api/channels (fmt_g), so a ticked row is the trace drawn
const g6 = v => v == null ? "null" : String(+(/\.\d{4}[02468]50*e/.test((+v).toExponential(20)) ? v * (1 - 1e-12) : +v).toPrecision(6));      // six figures, a tie to the even one
const trKey = (/** @type {{q1?: any, q3?: any, idx?: number, dup?: number}} */ t) => t.q3 == null ? (t.q1 == null ? `i${t.idx}` : String(t.q1)) : `${g6(t.q1)}>${g6(t.q3)}${t.dup ? ` #${t.dup}` : ""}`;
async function corrected(p, all) {
  const so = window.SUBREF && p.type !== "spec" && p.type !== "map" ? SUBREF.eff(p) : null, fo = p.fondo;
  if (!so && (!fo || fo.mode === "none")) return all;
  const out = [], others = so ? all.some(s => s.k !== so.k) : true;
  for (const s of all) {
    if (so && others && s.k === so.k) continue;                                    // the reference itself is the thing being subtracted (alone, it stays on the graph)
    let y = s.y.slice(), x = s.x; const note = []; let cb = false;
    if (so && s.k !== so.k) {
      const d = await diffTrace(p, s, so);
      if (d && d.rt.length) { x = d.rt; y = d.y; note.push(I18N.t(p.bk !== "" && p.bk != null && E.files[+p.bk] ? "corr.note.blank" : "corr.note.sub")); cb = true; }
    }
    if (!out.length && FONDOP.wants(fo)) await FONDOP.auto(fo, x, y); const r = window.QUALITA && QUALITA.fondoOn(fo) ? await QUALITA.fondo(x, y, fo) : null, yraw = y;
    const fit = r && FONDOPOLY.is(fo) && fo.show ? yraw.map((v, i) => v - r.y[i]) : null; if (r) { y = fit ? yraw : r.y; note.push(FONDOPOLY.is(fo) ? FONDOPOLY.note(fo) : I18N.t(fo.mode === "tract" ? "corr.note.ibk" : "corr.note.baseline")); }   // «show fit»: the raw trace stays, the fitted line is drawn over it
    out.push({ ...s, x, y, corr: note.join(" "), ibl: r ? r.ibl : null, bl: r && r.bl || null, yraw: r ? yraw : null, ze: r ? FONDO.zoneEnd(x, fo) : -Infinity, cb, cf: !!r && !fit, fit });
  }
  return out;
}
async function seriesOf(p) { return p._pre ? [].concat(p._pre()) : corrected(p, (await rawSeries(p)).filter(s => !E.files[s.k]?.no_times || s.x[s.x.length - 1] > 0)); }      // _pre: the provisional TIC of a file still being indexed (tic-provvisorio.js); no_times: the scans of a file that states no retention time have a 0 that is only a position, so only its traces with a clock of their own (UV, pressure, MRM) are drawn
// chromatograms from an analog trace of the file: pump pressure ("press"), another device trace ("an:<id>"), an instrument log series ("reg", registro-serie.js)
const isAnalog = k => k === "press" || k === "reg" || (typeof k === "string" && k.startsWith("an:"));
const analogOf = (f, kind) => (f.analog || []).find(a => (kind === "press" ? a.kind === "pressure" : a.id === String(kind).slice(3)));
const shifted = (/** @type {any} */ p, /** @type {number[]} */ x) => { const sh = window.DISP ? DISP.pdaShift(p) : 0; return sh ? Array.from(x, v => v + sh) : x; };   // «Align DAD and mass»: an optical trace is shown later by the delay of the detectors in series
async function analogSeries(p) {
  if (p.kind === "reg") return window.REGISTRO ? REGISTRO.series(p, shownFor(p)) : [];
  const r = await Promise.all(shownFor(p).filter(f => analogOf(f, p.kind)).map(f => {
    const a = analogOf(f, p.kind);
    return memo(`an${f.k}|${a.i}`, () => J(`api/analog?k=${f.k}&i=${a.i}&n=20000`)).then(d => ({ x: a.kind === "pda" ? shifted(p, d.t) : d.t, y: d.y, color: f.color, dash: [], w: fwidth(f), name: f.label, k: f.k, key: `a|${f.k}|${a.i}`, ion: a.id, time: f.time, unit: d.unit }));
  }));
  return r.filter(s => s.x.length);
}
// MS2 transitions (unit resolution), like the MRM ones, grouped by precursor in the menu (pairs beyond the cap are counted there, not dropped silently): listed from the scans; a pair's chromatogram is the fragment window in its precursor's scans
const MS2TR_MAX = 12, ms2trOptions = (/** @type {any} */ p) => [...(p._trs || []).reduce((/** @type {Map<number, any[]>} */ m, /** @type {any} */ t) => m.set(t.q1, [...(m.get(t.q1) || []), t]), new Map())].map(([q1, l]) => `<optgroup label="${EH(I18N.t("ctl.ms2tr.grp", { q1 }))}">${l.map((/** @type {any} */ t) => `<option value="${EH(t.key)}"${SIMUI.ms2Tone(p, t.key, MS2TR_MAX)} ${p.tr === t.key ? "selected" : ""}>${SIMUI.ms2Mark(p, t.key, MS2TR_MAX)} ${EH(I18N.t("ctl.ms2tr.opt", { q1: t.q1, q3: t.q3 }))}</option>`).join("")}</optgroup>`).join("") + (p._trsMore > 0 ? `<option disabled>${EH(I18N.t("ctl.ms2tr.more", { n: p._trsMore }))}</option>` : "");
async function ms2trSeries(p) {
  const mf = shownFor(p).filter(f => f.kind === "ms2" && !(window.HR && HR.isHr(f, f.lv)));
  const data = await Promise.all(mf.map(f => getMs2Tr(f.k, f.lv).then(tr => ({ f, tr }))));
  const seen = new Map();
  data.forEach(({ tr }) => tr.forEach(t => { const key = `${t.q1}>${t.q3}`; if (!seen.has(key)) seen.set(key, { key, q1: t.q1, q3: t.q3, y: 0 }); seen.get(key).y += t.y; }));
  const full = [...seen.values()].sort((a, b) => a.q1 - b.q1 || a.q3 - b.q3), list = full.slice(0, MS2TR_MAX * 4), more = full.length - list.length;
  if (more !== (p._trsMore || 0) || JSON.stringify(list.map(t => t.key)) !== JSON.stringify((p._trs || []).map(t => t.key))) { p._trs = list; p._trsMore = more; ctl(p); }
  if (SIMUI.ms2Look(p, list.map(t => t.key), mf, MS2TR_MAX)) ctl(p); if (!p.tr) return null;      // the line of every transition, computed once here with SIMUI.style; the key of the select reads it
  const sel = p.tr === "__all" ? list.slice(0, MS2TR_MAX) : list.filter(t => t.key === p.tr);
  const out = await Promise.all(mf.flatMap((f, fi) => sel.map(t => getChrom(f.k, "tic", f.lv, t.q3 - 0.5, t.q3 + 0.5, t.q1, p.filt).then(d => (st => ({
    x: d.rt, y: d.y, k: f.k, key: `c|${f.k}|tr|${t.key}`, ion: t.key, tk: t.key, time: f.time, color: st.color,
    dash: st.dash, w: st.w, name: mf.length > 1 ? `${t.key} \u00b7 ${f.label}` : t.key, tid_label: t.key }))(SIMUI.style(f, list.indexOf(t), sel.length === 1 ? 1 : list.length, fi, mf.length))))));
  return out.filter(s => s.x.length);
}
async function rawSeries(p) {
  if (p.type === "chrom" && isAnalog(p.kind)) return analogSeries(p);
  if (p.type === "chrom" && p.ranges && p.ranges.length && window.BANCO) return BANCO.rangeSeries(p);       // stacked graphs of the bench (banco.js)
  if (window.CANALI && CANALI.on(p)) return CANALI.series(p, shownFor(p));        // the channels the student ticked (canali.js)
  if (p.type === "chrom" && (p.tab || E.tab) === "ms2" && !isAnalog(p.kind) && p.kind !== "pda") { const s = await ms2trSeries(p); if (s) return s; }
  if (p.type === "chrom") {
    let fl = shownFor(p);
    if (p.kind !== "pda" && p.prec != null) fl = fl.filter(f => f.kind !== "ms2" || (f.precursors || []).some(v => Math.abs(v - p.prec) < 0.6));   // an MS2 experiment is a precursor: only the files that have it
    if (p.kind === "tic" || p.kind === "bpc") { const TB = (/** @type {any} */ (window).TICBG ||= await import("./tic-fondo-ui.js")); TB.mount(p); if (TB.on(p)) return TB.series(p, fl); }
    const r = p.kind === "pda" && p.mz0 != null ? await (await xwc()).series(p, fl) : await Promise.all(fl.map(f => (p.kind === "bpc" ? getBpcMz : getChrom)(f.k, p.kind, p.flv ?? f.lv, p.mz0, p.mz1, p.kind !== "pda" && f.kind === "ms2" ? p.prec : null, p.filt, p.ptol).then(d => ({ x: d.rt, y: d.y, bpmz: Array.isArray(d.mz) ? d.mz : null, color: p.kind !== "pda" && p.prec != null ? precShade(f, p.prec) : f.color, dash: [], w: fwidth(f), name: f.label, k: f.k, key: `c|${f.k}|${p.kind}`, ion: kindUp(p), time: f.time }))));
    if (p.kind === "pda") r.forEach(s => { s.x = shifted(p, s.x); });
    return r.filter(s => s.x.length);
  }
  const files = shownFor(p);
  if (p.type === "xic") {
    const ts = p.traces.filter(t => !t.lost), out = [], sf = scanFiles(files); SIMUI.xicLook(p, ts, sf);      // the line of every trace and file of the legend, from the same style() call as the drawing
    sf.forEach((f, fi) => ts.forEach((t, ti) => xicMatches(f, t) && out.push((t.mdf ? getMdf(f.k, t.mdf, t.mzr, f.lv) : getXic(f.k, ...(t.ion && window.HR ? HR.xicArgs(f, t, p) : [t.mz, t.w ?? p.tol]), f.lv, window.CANALI ? CANALI.idOf(f, t.channel) : null)).then(d => (st => ({
      x: d.rt, y: d.y, k: f.k, mz: t.mz, tid: t.id, key: `x|${f.k}|${t.mz}`, ion: t.label, tk: "t" + t.id, tf: "f" + f.k, time: f.time,
      color: st.color, dash: st.dash, w: st.w,
      name: ts.length === 1 ? f.label : `${t.label} · ${f.label}`, tid_label: t.label }))(SIMUI.style(f, ti, ts.length, fi, sf.length))))));
    return Promise.all(out);
  }
  // MRM
  const mf = files.filter(f => f.kind === "mrm"), out = [], seen = new Map();
  const data = await Promise.all(mf.map(f => getMrm(f.k).then(tr => ({ f, tr }))));
  data.forEach(({ tr }) => tr.forEach(t => { const key = trKey(t); if (!seen.has(key)) seen.set(key, { key, name: t.name || "" }); }));
  const list = [...seen.values()], sel = mrmSel(p.tr, list.map(l => l.key)); if (p.tr !== p._trAuto) mrmRemember(p.tr, list.map(l => l.key));   // the student's choice outlives the panel
  const idx = new Map(SIMUI.sortIons(list).map((l, i) => [l.key, i])), want = (/** @type {any} */ key) => !sel || (Array.isArray(sel) ? sel.includes(key) : sel === key);
  const nOn = SIMUI.inPlay(list.length, mf.length, list.filter(l => want(l.key)).length), styOf = (/** @type {any} */ f, /** @type {string} */ key, /** @type {number | undefined} */ rank = undefined) => SIMUI.style(f, idx.get(key) ?? 0, nOn, rank, mf.length);   // the place among ALL ions (in the order of the menu): ticking one never recolours another (one ion of many on several samples: inPlay)
  const lookNew = !!mf.length && SIMUI.keep(p, Object.fromEntries(list.map(l => [l.key, SIMUI.lineOf(mf[0], idx.get(l.key) ?? 0, want(l.key) ? nOn : list.length, mf.length)])));   // the lists beside the chart read this: one line per ion, computed here once
  if (JSON.stringify(list) !== JSON.stringify(p._trs) || lookNew) { p._trs = list; ctl(p); }
  const lab = key => SIMUI.label(key);
  data.forEach(({ f, tr }) => tr.forEach(t => {
    const key = trKey(t); if (!want(key)) return;
    // several samples: colour = the sample; one sample: colour = the ion (sim-ui.js style)
    const st = styOf(f, key);
    out.push({ x: t.rt, y: t.y, intensityUnit: t.intensity_unit, k: f.k, key: `m|${f.k}|${t.id}`, ion: key, tk: key, q1: t.q1, q3: t.q3, tname: t.name || "", time: f.time, color: st.color, dash: st.dash, w: st.w,
      name: mf.length > 1 ? `${f.label} · ${lab(key)}` : `${lab(key)} ${t.name || ""}`.trim(), tid_label: `${lab(key)} ${t.name || ""}`.trim() });
  }));
  return out;
}
function axes(g, W, H, x0, x1, ymax, yfmt, o = {}) {
  // Log spans o.lo to ymax. Stacked traces have separate baselines and no shared Y labels.
  const X = v => M.l + (v - x0) / (x1 - x0) * (W - M.l - M.r), ph = H - M.t - M.b, y0 = o.ymin || 0;   // y0 < 0: signals that go below zero (PDA baseline)
  const Y = o.log ? v => H - M.b - (Math.log10(Math.max(v, o.lo)) - Math.log10(o.lo)) / (Math.log10(ymax) - Math.log10(o.lo)) * ph : v => H - M.b - (v - y0) / (ymax - y0) * ph;
  g.clearRect(0, 0, W, H);
  const ticks = o.stack ? [] : o.log ? Array.from({ length: Math.max(0, Math.floor(Math.log10(ymax)) - Math.ceil(Math.log10(o.lo)) + 1) }, (_, i) => Math.pow(10, Math.ceil(Math.log10(o.lo)) + i)) : nice(y0, ymax, Math.max(5, Math.round(ph / (32 * fz())))).filter(t => o.tickMax == null || t <= o.tickMax + 1e-9);   // o.tickMax: no tick above it (the % axis ends at 100, the headroom above is for labels)
  const pitch = ticks.length > 1 ? Y(ticks[0]) - Y(ticks[1]) : 0;
  const stride = pitch > 0 ? Math.ceil(16 * fz() / pitch) : ticks.length;   // Linear steps and log decades both have uniform pixel spacing.
  const zero = Math.max(0, ticks.indexOf(0));
  const yt = stride > 1 ? ticks.filter((_, i) => (i - zero) % stride === 0) : ticks, yf = yfmt === fmt ? tickFmt(yt) : yfmt;   // a tick is written with its own value: a zoom needs more digits
  frame(g, W, H, nice(x0, x1, o.xn || Math.max(8, Math.round((W - M.l - M.r) / (75 * fz())))).map(t => [X(t), t]), yt.map(t => [Y(t), yf(t)]), o.xt, o.yt);
  if (y0 < 0) { g.save(); g.strokeStyle = ecss("--line"); g.beginPath(); g.moveTo(M.l, Math.round(Y(0)) + .5); g.lineTo(W - M.r, Math.round(Y(0)) + .5); g.stroke(); g.restore(); }   // zero line
  return { X, Y, yt };
}
function frame(g, W, H, xt, yt, xtitle, ytitle) {   // Shared axes and titles, no grid.
  const ink = ecss("--muted"); g.save(); g.lineWidth = 1; g.strokeStyle = ink; g.fillStyle = ink; g.font = fpx(12);
  g.beginPath(); g.moveTo(M.l + .5, M.t); g.lineTo(M.l + .5, H - M.b + .5); g.lineTo(W - M.r, H - M.b + .5); g.stroke();
  let needL = 0; for (const [, lab] of yt) needL = Math.max(needL, g.measureText(lab).width);
  g.canvas._needL = Math.ceil(needL + 6 + 4 + 14 * fz());                  // room for the numbers (right aligned at M.l - 6) and the title; the panels of a view take the widest
  g.textAlign = "right"; for (const [y, lab] of yt) { g.beginPath(); g.moveTo(M.l - 4, Math.round(y) + .5); g.lineTo(M.l, Math.round(y) + .5); g.stroke(); g.fillText(lab, M.l - 6, y + 3.5 * fz()); }
  g.textAlign = "center"; let lastR = -1e9; for (const [x, lab] of xt) { if (x < M.l - 1 || x > W - M.r + 1) continue; g.beginPath(); g.moveTo(Math.round(x) + .5, H - M.b); g.lineTo(Math.round(x) + .5, H - M.b + 4); g.stroke(); const hw = g.measureText(lab).width / 2, cx = Math.min(x, W - hw - 1); if (cx - hw < lastR + 4) continue; lastR = cx + hw; g.fillText(lab, cx,   /* a long number at the right end stays inside */ H - M.b + 4 + 11 * fz()); }      // a number that would run into the one before it is left out (its tick stays)
  g.fillStyle = ecss("--ink"); g.font = fpx(12);
  const fnt = t => t === "m/z" ? fpx(12, "italic ") : fpx(12);           // m/z is always in italics
  if (xtitle) { if (window.EGGS) xtitle = EGGS.axis(xtitle, EXPORTING); g.font = fnt(xtitle); g.fillText(xtitle, (M.l + W - M.r) / 2, H - 6 * fz()); }
  if (ytitle) { g.font = fnt(ytitle); const u = / \([^()]*\)$/.exec(ytitle)?.[0] || ""; let s = ytitle, n = ytitle.length - u.length; while (n && g.measureText(s).width > H - 4) s = --n ? ytitle.slice(0, n).trimEnd() + "…" + u : u.trim() || "…"; const half = g.measureText(s).width / 2 + 2; g.translate(1 + 12 * fz(), Math.max(half, Math.min(H - half, (M.t + H - M.b) / 2))); g.rotate(-Math.PI / 2); g.fillText(s, 0, 0); }   // centred on the plot; a short panel shifts it into the canvas, then cuts the words before the unit
  g.restore(); g.font = fpx(12); g.lineWidth = 1;
}
function drawAnn(p, g, a, px, py, W, gap) {   // Place the label beside its point if it cannot fit above.
  if (a.x < p._a.x0 || a.x > p._a.x1) return;                       // the annotated point is outside the zoomed range: neither label nor line (they come back when it is in view)
  g.save(); g.font = fpx(12); const tw = g.measureText(a.text).width, w = tw + 12, h = Math.round(20 * fz());
  let bx = px - w / 2, by = py - gap - h;
  if (by < M.t + 1) { by = Math.max(M.t + 1, Math.min(py - h / 2, p._a.H - M.b - h - 1)); bx = px + 14; if (bx + w > W - M.r) bx = px - 14 - w; }       // no room above: to the side
  bx = Math.max(M.l + 2, Math.min(W - M.r - w - 2, bx)); const y0 = by, hit = () => by < M.t + 1 || by + h > p._a.H - M.b || (p._a.lbls || []).some(o => o.ann && bx < o.x + o.w && o.x < bx + w && by < o.y + o.h && o.y < by + h);
  for (let k = 1; k < 24 && hit(); k++) by = y0 + (k % 2 ? -1 : 1) * Math.ceil(k / 2) * (h + 2); if (hit()) by = y0;       // a note never covers another one: the nearest free row
  const ex = Math.max(bx, Math.min(bx + w, px)), ey = by + h < py ? by + h : (by > py ? by : by + h / 2);                       // where the thin line meets the box
  g.strokeStyle = ecss("--muted"); g.lineWidth = 1; g.beginPath(); g.moveTo(px, py - 4); g.lineTo(ex, ey); g.stroke(); g.setLineDash([]);       // thin, grey, solid, 4 px above the tip: never the colour of the trace (it would look like a taller peak)
  const r = 4; g.beginPath(); g.moveTo(bx + r, by); g.lineTo(bx + w - r, by); g.quadraticCurveTo(bx + w, by, bx + w, by + r); g.lineTo(bx + w, by + h - r); g.quadraticCurveTo(bx + w, by + h, bx + w - r, by + h); g.lineTo(bx + r, by + h); g.quadraticCurveTo(bx, by + h, bx, by + h - r); g.lineTo(bx, by + r); g.quadraticCurveTo(bx, by, bx + r, by); g.closePath();
  g.fillStyle = ecss("--panel"); g.fill(); g.strokeStyle = ecss("--muted"); g.stroke(); g.fillStyle = ecss("--ink"); g.textAlign = "left"; g.fillText(a.text, bx + 6, by + 14);
  g.restore();
  (p._a.lbls = p._a.lbls || []).push({ x: bx, y: by, w, h, ann: a, tip: `<b>${EH(a.text)}</b><div class="sm">${I18N.t("draw.ann.tip")}</div>` });
}
const isLine = q => q.type === "chrom" || q.type === "xic" || q.type === "mrm";   // Linked plots share time and margins, not Y scales.
const linked = p => tabPanels(p.tab).filter(q => isLine(q) && q.tl && q.el && !q._exp);
function unionTime(p, lo, hi) {
  linked(p).forEach(q => { if (q !== p && q._own) { lo = Math.min(lo, q._own[0]); hi = Math.max(hi, q._own[1]); } });
  return [lo, hi];
}
function syncView(p) {
  if (!isLine(p) || !p._a) return;
  p._needL = p.cv._needL || 0; p._needR = p.cv._needR || 0;
  const lines = E.panels.filter(q => isLine(q) && q.el && !q._exp), z = fz();   // margins are one for the page: from the line panels of every tab, or tabs shown together reset them for each other forever
  const L = maxOf(lines.map(q => q._needL || 0), Math.round(66 * z)), R = maxOf(lines.map(q => q._needR || 0), 14);
  const marg = L !== (window.MARG_L || 0) || R !== (window.MARG_R || 0);
  window.MARG_L = L; window.MARG_R = R;
  lines.forEach(q => { if (q === p) return; const st = q.tab === p.tab && q.tl && p.tl && q._u && p._u && (q._u[0] !== p._u[0] || q._u[1] !== p._u[1]); if (marg || st) drawSoon(q); });
  if (marg && (M.l !== L || M.r !== R)) drawSoon(p);                       // this panel was drawn with the old margins
}
const XT_RT = I18N.t("axis.rt"), YT_I = I18N.t("axis.intensity");
const analogTitle = (p, sr) => CANALI.commonUnit(sr) === null ? I18N.t("tdati.col.value") : p.kind === "reg" ? REGISTRO.title(p, sr) : (p.kind === "press" ? I18N.t("axis.pressure") : `${(analogOf(E.files[sr[0].k] || {}, p.kind) || {}).id || p.kind.slice(3)}`) + (CANALI.unit(sr[0]?.unit) ? ` (${CANALI.unit(sr[0].unit)})` : "");
async function draw(p) {
  if (!p.cv.clientWidth || p.cv.clientWidth < 30) { p._sz = ""; return; }   // no size: asked again after the data, a view hidden meanwhile has no real margins to share (syncView)
  if (p.type === "map") {                                          // gestures come faster than frames: at most one map redraw per frame, the last request wins
    const t = performance.now();
    if (p._drawAt != null && t - p._drawAt < 12) { if (!p._drawQ) { p._drawQ = 1; FRAME.next(() => { p._drawQ = 0; draw(p); }); } return; }
    p._drawAt = t;
  }
  p._sz = sizeKey(p); try { const r = p.type === "spec" && p.uv ? await (window.UVSPEC ||= await import("./uv-spettro.js")).draw(p) : p.type === "spec" ? await withWait(p, "spec.loading", drawSpec) : p.type === "map" ? await withWait(p, "map.loading", drawMap) : await drawLines(p); if (r === false || p.cv.clientWidth < 30) { p._sz = ""; return; } afterDraw(p); window.UVSPEC?.follow(p); imageSync(p); syncView(p); if (p.tl) syncT(p); uiSave(); FRAME.fitDrawn(p); } catch (e_) { p._sz = ""; const e = /** @type {Lanciato} */ (e_); if (p.rd) p.rd.textContent = I18N.t("draw.error", { message: I18N.why(e) }); }
}
const MSG = { xic: I18N.t("msg.xic"), chrom: I18N.t("msg.chrom"), mrm: I18N.t("msg.mrm") }, msgOf = (/** @type {Pannello} */ p) => { const v = tabFiles(p.tab || E.tab).filter(f => f.vis); return !v.length ? I18N.t("msg.noFiles") : v.every(f => f.no_times) ? I18N.t("msg.noTimes") : MSG[p.type]; };
const isHid = (p, s) => !!(p.hid && (p.hid[s.key] || (s.mz != null && p.hid["t" + s.mz])));
// the one "Correzione" menu of a chromatogram / XIC / MRM panel: none | a blank file | the background of a stretch (mean) | automatic baseline. One at a time.
function setCorr(p, v) {
  pushFields(p, "history.blank");
  if (p.type === "map") return MAPPA.setCorr(p, v);
  p.bg = v === "" ? (S.ref.on[p.tab || E.tab] ? "x" : "") : v === "tract" ? "w" : +v.slice(1);       // the spectrum has no baseline: none | a file | the average of a stretch of time (its two ends are typed in the header)
  ctl(p); draw(p); uiSave();
}
// chromatogram / XIC / MRM: two independent choices, always applied in the same order (the file first, then the background on the difference)
function setSub(p, v) { pushFields(p, "history.blank"); p.bk = v[0] === "f" ? +v.slice(1) : ""; ctl(p); draw(p); uiSave(); }
// thin grey baseline of a trace (stacked and waterfall views)
function baseLine(g, y, xa, xb) { g.save(); g.strokeStyle = ecss("--line"); g.lineWidth = 1; g.beginPath(); g.moveTo(xa, y); g.lineTo(xb, y); g.stroke(); g.restore(); }
// choosing stacked or waterfall switches the automatic background on, unless the student already picked one
function fondoOnStack(p, mode) { if (mode !== "ovl" && p.fondo && p.fondo.mode === "none") p.fondo = { ...p.fondo, mode: "auto", w: p.fondo.w || 1, ib: null }; }
function setFondo(p, v) {
  const f = p.fondo; p._pickIbk = false;
  if (v === "tract") {
    if (f.ib) { pushFields(p, "history.background"); f.mode = "tract"; }
    else if (p.sel && p.sel[1] > p.sel[0]) { ibkSet(p, "mean", [...p.sel]); p.sel = null; }      // ibkSet records its own step
    else { p._pickIbk = true; info(I18N.t("ibk.pick")); }
  } else if (v === "flat") FONDOP.on(p); else if (FONDOPOLY.has(v)) FONDOPOLY.on(p, v); else { pushFields(p, "history.background"); p.fondo = { ...f, mode: v === "snip" ? "auto" : "none", w: f.w || 1, ib: null }; }
  ctl(p); draw(p); uiSave();
}
const ibOf = p => (p.fondo && p.fondo.mode === "tract" ? p.fondo.ib : null);       // the stretch chosen by the student, if the background is «tratto»
const ibkLevels = l => fmtA(l.lvl) + (l.lvl2 != null ? " " + I18N.t("ibk.andShort") + " " + fmtA(l.lvl2) : "") + " cps";
function ibkChip(p) {
  const slot = p.el && p.el.querySelector(".ibkslot"); if (slot) slot.replaceChildren();
  const fo = p.fondo, ib = ibOf(p), auto = !!fo && fo.mode === "auto"; if (FONDOPOLY.is(fo)) return FONDOPOLY.mount(p, p.corrbar || p.leg); if (!ib && !auto) return; if (typeof BASECHIP === "undefined") { loadScript("baseline-chip.js").then(() => ibkChip(p)); return; }
  const s0 = p._a && p._a.sr && p._a.sr[0], l0 = s0 && s0.ibl, bl = s0 && s0.bl, zd = fo.zd != null ? fo.zd : FONDO.ZD;
  const chip = document.createElement("span"); chip.className = "ibk"; const flat = ib && ib.flat ? FONDOP.chip(p, ib, l0 ? ibkLevels(l0) : "", chip) : null;
  chip.title = I18N.t(ib ? "ibk.chip.title" : "fondo.chip.auto.title");
  const main = flat || (ib ? I18N.t("ibk.chip", { ranges: ibkRanges(ib), levels: l0 ? ibkLevels(l0) : "", stat: ibkStat(ib) }) : bl ? I18N.t("fondo.chip.auto", { min: fmtA(bl.min), max: fmtA(bl.max), tip: EH(I18N.t("fondo.chip.auto.title")) }) : "");
  chip.innerHTML = BASECHIP.chipHtml(p, ib, main, zd);
  const q = o => chip.querySelector(`[data-ib=${o}]`), sv = () => { draw(p); uiSave(); };
  q("clip").onchange = e => { p.clipDraw = e.target.checked; sv(); };
  q("zd").onchange = e => { fo.zd = Math.max(0, numIt(e.target.value) || 0); sv(); };
  q("det").onclick = async () => { const z = s0 && window.QUALITA ? await QUALITA.fondoFront(s0.x, s0.yraw || s0.y) : null; if (z == null) return info(I18N.t("fondo.zone.none")); fo.zd = z; sv(); };
  if (ib) q("spec").onclick = () => ibkSpectra(p);
  q("off").onclick = () => setFondo(p, "");
  const h = p.corrbar || p.leg; h.querySelector(".ibk")?.remove(); h.appendChild(chip); if (flat) FONDOP.wire(p, chip);   // one chip: two draws may wait on the lazy script
  if (ib && !p._exp) ibkLegend(p, ib, l0);
}
// hiding or showing a series from the legend (and the contaminants of a spectrum) is one undoable action (commands.js)
COMMANDS.handler("series.visibility", { read: p => JSON.stringify([p.hid || {}, !!p.showHid]), apply: (p, snap) => { const [h, s] = JSON.parse(snap); p.hid = h; p.showHid = s; } });
// the spectra of this chromatogram: subtract the mean spectrum of the blank stretch (same file), as Analyst/MassLynx do
function ibkSpectra(p) {
  const ib = ibOf(p); if (!ib) return;
  const sp = E.panels.filter(q => q.type === "spec" && (q.link === p.id || q.src === p.id));
  if (!sp.length) return info(I18N.t("ibk.noSpectra"));
  sp.forEach(q => { COMMANDS.run("spec.background", q, () => { q.bg = "w"; q.bw0 = ib.a[0]; q.bw1 = ib.a[1]; q.bw2 = ib.b ? ib.b[0] : null; q.bw3 = ib.b ? ib.b[1] : null; }); ctl(q); draw(q); }); uiSave();
}
function ibkSet(p, mode, a, b) {
  if (!(a && a[1] > a[0])) return info(I18N.t("ibk.badRange"));
  pushFields(p, "history.background"); p.fondo = { mode: "tract", w: p.fondo.w || 1, ib: { mode, a: [a[0], a[1]], b: b ? [b[0], b[1]] : null } };
  p._ibkA = null; draw(p); uiSave();
}
function ibkPick(p, mode, iv) {
  if (mode === "line") { if (!p._ibkA) { p._ibkA = iv; info(I18N.t("ibk.first", { range: ibkRange(iv, 2) })); return; } ibkSet(p, "line", p._ibkA, iv); }
  else ibkSet(p, mode, iv);
}
function ibkMenuItems(p) {
  const it = [], iv = p.sel && p.sel[1] > p.sel[0] ? p.sel : null;
  if (iv && !ibOf(p)) it.push({ label: I18N.t("ibk.menu.sub"), fn: () => { ibkSet(p, "mean", [...iv]); p.sel = null; ctl(p); draw(p); } });
  if (ibOf(p)) it.push(...FONDOP.menu(p), { label: I18N.t("ibk.menu.off"), fn: () => setFondo(p, "") });
  return it;
}
if (typeof AZIONI !== "undefined") AZIONI.register({ id: "chrom.ibk", group: "tools", order: 2, views: ["chrom", "xic", "mrm"],
  rows: c => ibkMenuItems(c.p).map(/** @param {any} i */ i => ({ name: i.label, run: i.fn })) });
if (typeof AZIONI !== "undefined") AZIONI.register({ id: "chrom.opacity", scope: "panel", group: "view", views: ["chrom", "xic", "mrm"], iconKey: "opacity",
  visible: c => !!window.PANELMENU?.editOpacity && !!c.p?._a?.sr?.length, name: () => I18N.t("ctx.panel.opacity"), run: c => PANELMENU.editOpacity(c) });
function legend(p, all, note = "") {
  const sw = (c, w = 1) => `<i style="background:${c}${w === 1 ? "" : `;height:${Math.round(3 * w)}px`}"></i>`, off = h => (h ? " off" : "");
  const focusedKey = p.leg.contains(document.activeElement) && document.activeElement instanceof HTMLElement ? document.activeElement.dataset.h : undefined;
  if (p.type === "xic") {
    // one trace: the trace is in the title of the panel and the legend lists only the files; several traces: two levels, the traces in bold, then the files
    const files = scanFiles(shownFor(p)).filter(f => p.traces.some(t => xicMatches(f, t))), one = p.traces.length === 1;
    const trs = one ? "" : `<span class="lvl">` + p.traces.map(t => `<span class="tr${off(p.hid["t" + t.mz])}"><span class="tg" data-h="t${t.mz}" tabindex="0" role="button" data-lk="t${t.id}">${SIMUI.swatch(p, "t" + t.id, !p.hid["t" + t.mz])}</span><b data-t="${t.id}" tabindex="0" role="button" title="${I18N.t("leg.ion.hint")}">${fmtFormula(t.label)}</b> ${t.w == null ? `<span>(${t.mz} ±${p.tol})</span>` : ""}<button data-r="${t.id}" title="${I18N.t("xic.remove.title")}" aria-label="${EH(I18N.t("xic.remove.title") + ": " + t.label)}">&times;</button></span>`).join("") + `</span>`;
    const fl = files.map((f, fi) => one ? `<span class="tg${off(p.hid["x|" + f.k + "|" + p.traces[0].mz])}${files.length > 1 && f.k === E.cur ? " act" : ""}" data-h="x|${f.k}|${p.traces[0].mz}" tabindex="0" role="button" data-lk="f${f.k}">${SIMUI.swatch(p, "f" + f.k, !p.hid["x|" + f.k + "|" + p.traces[0].mz])}${oneFile() ? "" : EH(f.label)}${legPol(f)}</span>`
      : `<span class="tg${off(p.hid["x|" + f.k + "|" + p.traces[0].mz] && p.traces.every(t => p.hid["x|" + f.k + "|" + t.mz]))}" data-hf="${f.k}" tabindex="0" role="button" data-lk="f${f.k}" title="${I18N.t("leg.fileAll.title")}">${SIMUI.swatch(p, "f" + f.k, !p.traces.every(t => p.hid["x|" + f.k + "|" + t.mz]))}${oneFile() ? "" : EH(f.label)}</span>`).join("");
    p.leg.innerHTML = trs + (one ? fl : `<span class="lvl sm">${I18N.t("leg.files")}</span>${fl}`);
    p.leg.querySelectorAll("[data-hf]").forEach(b => b.onclick = () => { const k = b.dataset.hf, on = p.traces.every(t => p.hid["x|" + k + "|" + t.mz]); COMMANDS.run("series.visibility", p, () => p.traces.forEach(t => { if (on) delete p.hid["x|" + k + "|" + t.mz]; else p.hid["x|" + k + "|" + t.mz] = true; })); draw(p); });
  } else p.leg.innerHTML = all.map(s => h`<span class="tg${raw(off(isHid(p, s)))}" data-h="${s.key}">${raw(sw(s.color, s.w))}${oneFile() ? hovName(s, all.length) || s.name : s.name}${raw(legPol(E.files[s.k]))}</span>`).join("");
  if ((p.corrbar || !note) && (p.type === "xic" ? p.traces.length <= 1 && scanFiles(shownFor(p)).length <= 1 : all.length <= 1)) p.leg.innerHTML = "";      // one file / one trace: the name is already in the header and in the mouse box
  if (window.TWCKEY && p.overlay === "twc") p.leg.insertAdjacentHTML("beforeend", TWCKEY.html(p)); SIMUI.wireLit(p, p.leg, "[data-lk]"); if (window.CANALI && CANALI.on(p)) p.leg.insertAdjacentHTML("beforeend", CANALI.legend(p));      // the files that lack a channel ticked in the panel: «—»
  if (p.corrbar) p.corrbar.innerHTML = "";                   // corrections (note, background of a stretch, reference): under the x axis, not over the graph
  if (note) (p.corrbar || p.leg).insertAdjacentHTML("beforeend", `<span class="sm">${EH(note)}</span>`);
  p.leg.querySelectorAll("[data-t]").forEach(b => b.ondblclick = async () => { const t = p.traces.find(x => x.id == b.dataset.t), v = await ask(I18N.t("leg.ion.prompt"), t.label); if (v) { COMMANDS.run("xic.traces", p, () => { t.label = v; }); draw(p); } });
  p.leg.querySelectorAll("[data-r]").forEach(b => b.onclick = () => { COMMANDS.run("xic.traces", p, () => { p.traces = p.traces.filter(x => x.id != b.dataset.r); }); ctl(p); draw(p); });
  p.leg.querySelectorAll("[data-h]").forEach(b => b.onclick = () => { const k = b.dataset.h; COMMANDS.run("series.visibility", p, () => { if (p.hid[k]) delete p.hid[k]; else p.hid[k] = p._a?.sr?.find(s => s.key === k)?.ion || true; }); draw(p); });      // a hidden transition keeps its masses: its number can change (mrm-rebind.js)
  legCollapse(p); if (p.type !== "xic") legTraceKeys(p.leg, focusedKey);
  ibkChip(p);
  if (window.SUBREF) SUBREF.chip(p);
}
// the highest and the lowest value of a trace in view, leaving out the initial zone (solvent front); if nothing else is in view the scale takes it
function traceMax(DC, s, x0, x1) {
  let m = 1e-9, neg = 0;
  for (const za of [s.ze ?? -Infinity, -Infinity]) {
    [m, neg] = DC.extent(s.x, s.ys, Math.max(x0, za), x1, m, neg); if (m > 1e-9 || neg < 0) break;
  }
  for (const t of [x0, x1]) { const v = t >= (s.ze ?? -Infinity) ? DC.crossing(s.x, s.ys, t) : NaN; if (v > m) m = v; if (v < neg) neg = v; }   // the line that enters or leaves the window counts too: a zoom between two scans has no sample
  return { m, neg };
}
// the smoothed and the clipped copies of a trace depend on the data only: a zoom or a pan draws again with the same arrays
const CLIPPED = new WeakMap();
const cachedMap = (cache, a, f) => { let r = cache.get(a); if (!r) { r = f(a); cache.set(a, r); } return r; };
// the zero line (solid, thin; with a background it is the background itself, labelled) and the grey band of the initial zone
function zeroMarks(g, sr, X, Y, W, H, band) {
  const fo = sr.some(s => s.cf), y0 = Math.round(Y(0));
  g.save(); g.strokeStyle = ecss("--muted"); g.lineWidth = 1; g.beginPath(); g.moveTo(M.l, y0 + 0.5); g.lineTo(W - M.r, y0 + 0.5); g.stroke(); g.restore();
  if (fo) { g.save(); g.font = fpx(11); g.textAlign = "right"; g.fillStyle = ecss("--muted"); g.fillText(I18N.t("axis.zero"), W - M.r - 4, y0 - 4); g.restore(); }
  const s0 = band && sr.find(s => s.cf), xb = s0 ? Math.min(X(s0.ze), W - M.r) : 0;
  if (xb > M.l) { g.fillStyle = "rgba(120,120,120,.22)"; g.fillRect(M.l, M.t, xb - M.l, H - M.t - M.b); }
}
// Offer only a plain TIC/BPC. A change of mode cannot redact names already drawn on a stack.
const plainChrom = (/** @type {Pannello} */ p, /** @type {Bag} */ a) => p.type === "chrom" && p.title === PT.chrom && (p.kind === "tic" || p.kind === "bpc") &&
  !p._pre && !p._exp && !p.overlay && !p.ints.length && !p.anns.length && !a.cas && (p.mode === "ovl" ? !a.stk : p.mode === "stk" && a.stk && !p.ranges?.length && a.sr.every((/** @type {Bag} */ s) => s.grp == null)) &&
  a.sr.length >= 1 && a.sr.length <= 8 && !a.sr.some((/** @type {Bag} */ s) => s.tid_label) && !a.lbls?.some((/** @type {Bag} */ l) => !l.etpk || l.ann || !Number.isFinite(l.rt));
async function drawLines(p) {
  let ticket = p._chromDraw = {}, all;  // invalidate the previous preview before the first await
  const DC = (/** @type {any} */ (window).DECIMA ||= await import("./decima.js"));       // loaded once; later drawings do not wait for the module system
  for (;;) { all = await seriesOf(p); if (p.kind === "pda") await (window.UVSPEC ||= await import("./uv-spettro.js")).loadUvUnits(all.map(s => s.k)); if (window.ETPK && !p._a) await ETPK.ready(p, all.filter(s => !isHid(p, s))); if (ticket === p._chromDraw) break; ticket = p._chromDraw; }      // drawn again meanwhile (another file, another ion): a late answer never paints the old one. The first drawing of a panel waits a moment for the peak labels (drawn once)
  if (p._a?.chromFigure) p._a.chromFigure = null;  // a superseded request can still reach the canvas
  const { g, W, H } = setup(p.cv), sr = all.filter(s => !isHid(p, s));
  if (!sr.length) {
    g.clearRect(0, 0, W, H); ((/** @type {any} */ (window)).EMPTYHINT ||= await import("./empty-hint.js")).empty(p, g, all.length, msgOf(p), M.l);      // all hidden: a line on the canvas; else a prompt and an arrow to what to choose
    p._a = null; if (all.length) legend(p, all); else { p.leg.innerHTML = ""; if (p.corrbar) p.corrbar.innerHTML = ""; } return;
  }
  /** @type {any} */ (window).EMPTYHINT?.clear(p); let lo = Infinity, hi = -Infinity;
  for (const s of sr) { lo = Math.min(lo, s.x[0]); hi = Math.max(hi, s.x[s.x.length - 1]); }
  p._own = [lo, hi];
  if (p.tl && !p._exp) [lo, hi] = unionTime(p, lo, hi);                    // linked chromatograms of a view share the time range: the union of their own
  p._u = [lo, hi];
  // the automatic range snaps outwards to 0.1 min: a file added or removed with a slightly different last scan must not move the axis or the traces already shown
  const flo = Math.floor(lo * 10 + 1e-6) / 10, fhi = Math.max(flo + 0.1, Math.ceil(hi * 10 - 1e-6) / 10), x0 = p.zoom ? p.zoom[0] : flo, x1 = p.zoom ? p.zoom[1] : fhi;
  const so = window.SUBREF ? SUBREF.eff(p) : null, clipDraw = !!p.clipDraw || !!(so && so.clip), stk = p.mode === "stk" || (!!p.ranges && p.ranges.length > 1), cas = p.mode === "cas" && sr.length > 1 && !p.log; const amp = !!window.AMPLI && !!p.amp && !stk && !cas; if (p.amp && !window.AMPLI) loadScript("m:amplifica.js").then(() => drawSoon(p));      // «Amplify region…» (amplifica.js): not in the stacked and waterfall views, whose rows have fixed heights
  sr.forEach(s => {
    s.ys = p.smooth ? SMOOTHPTS.apply(p, s.y) : s.y;
    if (clipDraw) s.ys = cachedMap(CLIPPED, s.ys, ys => ys.map(v => Math.max(0, v))); s.ym = s.ys; if (amp) s.ys = AMPLI.trace(p, s, s.ys);          // «negativi a 0»: only the drawing; areas, heights and S/N use s.y; ym = as measured (hover), ys = as drawn
    const { m, neg } = traceMax(DC, s, x0, x1);
    s.mx = Math.max(m, -neg * 0.1);                       // a trace that is only below zero keeps some room above the zero line
  });
  const logy = !!p.log && !stk && !cas && p.kind !== "pda", G = maxOf(sr.map(s => s.mx));
  // rows of the stacked view: one per trace, or (stacked graphs of the bench) one per graph with the files overlaid in it
  const rowIx = new Map(); sr.forEach((s, i) => { const g = s.grp != null ? s.grp : "i" + i; if (!rowIx.has(g)) rowIx.set(g, rowIx.size); s.row = rowIx.get(g); });
  const nrow = rowIx.size, rowMax = new Array(nrow).fill(1e-9); sr.forEach(s => { rowMax[s.row] = Math.max(rowMax[s.row], s.mx); });
  // chart units: overlaid = intensity; stacked = row i + fraction of the height (common scale, or each row normalised 0-100 with p.norm100)
  sr.forEach((s, i) => { s.off = stk ? s.row : 0; s.sc = stk ? (p.norm100 ? rowMax[s.row] : G) / 0.92 : p.norm100 && !p.log ? s.mx / 100 : 1; });
  const U = (s, v) => s.off + v / s.sc;
  const yzf = !!p.zoomY && !stk && !logy;                       // y zoom (box, or drag on the numbers at the left of the axis): tall peaks are cut at the top
  const nrm = !stk && !!p.norm100 && !p.log;
  let ymax = stk ? nrow : (nrm ? 100 : G) * (p.ints.length ? 1.2 : window.ETPK && ETPK.on(p, sr.length) ? 1.2 : 1.08) / (1 - (p._legPad || 0));   // room above the peaks for the area labels and the peak labels
  const ymaxAuto = ymax; let ymin = 0;                                          // PDA and baseline-corrected traces can be negative: extend the axis instead of drawing outside it
  if (!stk && !logy) for (const s of sr) ymin = Math.min(ymin, DC.extent(s.x, s.ys, Math.max(x0, s.ze ?? -Infinity), x1, -Infinity, 0)[1] / (s.sc || 1));   // in units of the chart: a trace normalised to 100 % also scales its negative part
  if (ymin < 0) ymin *= 1.08;
  const yfull = [ymin, ymaxAuto];
  if (yzf) { ymin = p.zoomY[0]; ymax = p.zoomY[1]; }
  const lo10 = Math.pow(10, Math.max(0, Math.floor(Math.log10(ymax)) - 4));
  const reading = CANALI.valueLabel(sr), signalTitle = p.kind === "pda" && p.type === "chrom" ? window.UVSPEC.uvAxis(sr.map(s => s.k)) : isAnalog(p.kind) && p.type === "chrom" ? analogTitle(p, sr) : CANALI.yTitleI(sr);
  const yt = nrm ? I18N.t("axis.relative") : stk ? (p.norm100 ? I18N.t("axis.rowsRel") : I18N.t("axis.rows")) : logy ? I18N.t("axis.logSuffix", { base: signalTitle }) : signalTitle;
  // waterfall: the traces are ordered by time (the first one in front), each moved up and a little to the right; the room is taken from the axes
  const pw0 = W - M.l - M.r, ph0 = H - M.t - M.b;
  const cs = cas ? sr.slice().sort((a, b) => ((E.files[a.k] || {}).time ?? 1e9) - ((E.files[b.k] || {}).time ?? 1e9) || a.k - b.k) : null;
  const dxs = cas ? Math.min(16, pw0 * 0.22 / cs.length) : 0, dys = cas ? Math.min(28, ph0 * 0.5 / cs.length) : 0;
  const x1v = cas ? x0 + (x1 - x0) * pw0 / (pw0 - dxs * (cs.length - 1)) : x1;
  if (cas) ymax = ymax * ph0 / (ph0 - dys * (cs.length - 1));
  p.cv._needR = window.GRADIENTE ? GRADIENTE.needR(p) : 0;               // room for the right axis of the gradient: the panels of a view share it (syncView)
  const { X, Y, yt: yticks } = axes(g, W, H, x0, x1v, ymax, fmt, { log: logy, lo: lo10, stack: stk, xt: XT_RT, yt, ymin });
  p._a = { yTitle: yt, x0, x1: x1v, cas, X, Y, W, H, sr, ymax, ymin, yfull, U, stk, logy, nl: rowMax, nrow, full: [flo, fhi], yinv: py => ymin + (H - M.b - py) / ph0 * (ymax - ymin) };
  const frame = p._a, eligible = plainChrom(p, frame), withFondo = sr.some(s => s.cf);
  if ((ymin < 0 || withFondo) && !stk && !logy) zeroMarks(g, sr, X, Y, W, H, withFondo && !p._exp); if (!stk && !cas) FONDOPOLY.drawFit(g, sr, X, Y, U, x0, x1v);
  if (ibOf(p) && !p._exp) {                                    // grey band(s) of the internal blank, always visible
    const ib = ibOf(p), bands = [ib.a].concat(ib.mode === "line" && ib.b ? [ib.b] : []);      // the text of the blank is a chip outside the plot (ibkLegend), never drawn over the trace
    g.fillStyle = "rgba(120,120,120,.22)"; bands.forEach(b => { const xa = Math.max(X(b[0]), M.l), xb = Math.min(X(b[1]), W - M.r); if (xb > xa) g.fillRect(xa, M.t, xb - xa, H - M.t - M.b); }); if (ib.flat) FONDOP.drawGrip(g, ib, X, W);
  }
  if (p.band && !p._exp) { g.save(); g.globalAlpha = .14; g.fillStyle = ecss("--accent"); g.fillRect(X(p.band[0]), M.t, Math.max(2, X(p.band[1]) - X(p.band[0])), H - M.t - M.b); g.restore(); }      // scans averaged by the spectrum under this XIC (xic-spettro.js)
  if (p.sel && !p._exp) { g.save(); g.globalAlpha = .10; g.fillStyle = ecss("--accent"); g.fillRect(X(p.sel[0]), M.t, X(p.sel[1]) - X(p.sel[0]), H - M.t - M.b); g.restore(); }
  if (stk) {
    g.font = fpx(12); g.textAlign = "left";
    const hrw = !!window.BANCO && BANCO.on();
    sr.forEach(s => { if (s.grp != null && sr.find(q => q.row === s.row) !== s) return; const y = Y(s.off); baseLine(g, y, M.l, W - M.r); const lab = s.grp != null && s.rlabel ? s.rlabel : s.name, t = lab.length > 34 ? lab.slice(0, 33) + "…" : lab;
      if (hrw) { const nl = "NL: " + rowMax[s.row].toExponential(2).replace("e+", "E"); g.save(); g.textAlign = "right"; g.lineWidth = 3; g.lineJoin = "round"; g.strokeStyle = ecss("--panel"); g.strokeText(nl, W - M.r - 4, y - 4); g.fillStyle = ecss("--muted"); g.fillText(nl, W - M.r - 4, y - 4); g.restore(); }
      g.lineWidth = 3; g.lineJoin = "round"; g.strokeStyle = ecss("--panel"); g.strokeText(t, M.l + 4, y - 4); g.fillStyle = s.color; g.fillText(t, M.l + 4, y - 4); g.lineWidth = 1; });
  }
  g.save(); g.beginPath(); g.rect(M.l + 1.5, M.t - 1, W - M.l - M.r - 1.5, H - M.t - M.b + 2); g.clip();   // the line (1.8 px wide) must not overdraw the y axis
  const tags = [];
  if (cas) {                                                     // back to front: white under every trace, so the ones behind are covered
    for (let k = cs.length - 1; k >= 0; k--) {
      const s = cs[k], sx = k * dxs, sy = -k * dys, f = E.files[s.k] || {}, z = Y(0) + sy, Xs = (/** @type {number} */ r) => X(r) + sx;
      const { v, thin } = DC.rawLine(s.x, s.ys, x0, x1, Xs, (/** @type {number} */ val) => Y(U(s, val)) + sy);   // the window by binary search; dense: one vertex per pixel column (decima.js)
      if (!v.length) continue;
      const first = v[0], last = v[v.length - 2];
      g.beginPath(); g.moveTo(first, z); for (let i = 0; i < v.length; i += 2) g.lineTo(v[i], v[i + 1]);
      g.lineTo(last, z); g.closePath(); g.fillStyle = EXPORTING ? lightTint(s.color) : ecss("--panel"); g.fill();
      baseLine(g, z, X(x0) + sx, X(x1) + sx);
      g.beginPath(); for (let i = 0; i < v.length; i += 2) if (i) g.lineTo(v[i], v[i + 1]); else g.moveTo(v[0], v[1]);
      g.strokeStyle = s.color; g.lineWidth = (thin || DC.hairline(s.x, x0, x1, Xs) ? TRACE_LW_DENSE : TRACE_LW) * lwk() * (s.w || 1); g.lineJoin = g.lineCap = "round"; g.globalAlpha = (window.PANELMENU?.opacity?.(p, s) ?? 1); g.stroke(); g.globalAlpha = 1;
      tags.push({ s, f, px: first, py: z });
    }
    g.restore(); g.save();                                       // time labels last (nothing draws over them), with a halo from --panel so they read on both themes
    g.font = fpx(12, "bold "); g.textAlign = "left"; g.lineWidth = 3; g.lineJoin = "round";
    for (const t of tags) { const txt = t.f.time != null ? `t = ${t.f.time} min` : t.s.name; g.strokeStyle = ecss("--panel"); g.strokeText(txt, t.px + 4, t.py - 4); g.fillStyle = t.s.color; g.fillText(txt, t.px + 4, t.py - 4); }
    g.font = fpx(12);
  } else for (const s of sr) {
    const V = (/** @type {number} */ val) => Y(U(s, val));
    const { v, thin } = p.smooth ? DC.smoothLine(s.x, s.ys, x0, x1, X, V, 1.5, !logy) : DC.rawLine(s.x, s.ys, x0, x1, X, V);       // smoothed: one vertex per point, or the peak of each column when dense; raw: four vertices per pixel column, or the peak of each column when dense
    const lit = !EXPORTING && p._hl != null && sr.some(q => q.tk === p._hl || q.tf === p._hl), faded = lit && s.tk !== p._hl && s.tf !== p._hl;      // a row of a list under the mouse: the others fade (the line width never changes)
    if (window.SIMUI && !faded) SIMUI.fill(g, p, s, v, V, EXPORTING, lightTint); g.strokeStyle = s.color; g.globalAlpha = (window.PANELMENU?.opacity?.(p, s) ?? 1) * (faded ? 0.18 : 1); g.lineWidth = (thin || DC.hairline(s.x, x0, x1, X) ? TRACE_LW_DENSE : TRACE_LW) * lwk() * (s.w || 1); g.lineJoin = g.lineCap = "round"; g.beginPath();
    const w = DC.clipY(v, M.t - 9, H + 9); for (let k = 0; k < w.length; k += 2) if (k) g.lineTo(w[k], w[k + 1]); else g.moveTo(w[0], w[1]); const dot = w.length > 0 && w.every((c, i) => c === w[i & 1]); if (dot) { g.moveTo(w[0] + 2.5, w[1]); g.arc(w[0], w[1], 2.5, 0, 7); }      // one scan: a ring, a line of one point draws nothing
    if (eligible && !s.cb && !withFondo && !s.fit && !logy && !nrm && !yzf && !ymin && !so && !clipDraw && !amp && !ibOf(p) && !p.sel && !p.band && !faded && !s.dash?.length && !(window.SIMUI && SIMUI.area(p)) && !dot && w.length <= 131072)
      Object.assign(frame, { yticks, figurePaint: { ...M, ink:ecss("--ink").toLowerCase(), size:parseFloat(g.font) } }), (frame.chromLines ||= []).push({ v:w, width:g.lineWidth, color:g.strokeStyle });
    g.stroke(); g.globalAlpha = 1;
  }
  g.restore(); g.setLineDash([]); if (frame.chromLines?.length !== sr.length) frame.chromLines = null; else if (stk) Object.assign(frame, { rowLine: ecss("--line").toLowerCase(), chromRows: sr.map((/** @type {Bag} */ s) => ({ y: Y(s.off), color: s.color })) });      // one ineligible trace declines the whole vector scene
  p._a.tri = [];
  if (p.ms2tri && p.tab === "full") for (const s of sr) {              // MS2 events of the same physical file: a small triangle at the top at every MS2 scan
    const base = (E.files[s.k] || {}).file; if (!base) continue;
    const ev = window.DDA ? DDA.events(p, s.k) : null;                 // DDA file: its MS2 scans (only the followed ion's, if the student follows one)
    const sib = ev ? null : E.files.find(x => x.ms2_events && x.file.split("#")[0] === base.split("#")[0]); if (!ev && !sib) continue;
    g.fillStyle = s.color; let last = -9;
    for (const [rt, prec, sid] of (ev || sib.ms2_events)) {
      if (rt < x0 || rt > x1) continue; const px = X(rt); if (px - last < 3) continue; last = px;
      g.beginPath(); g.moveTo(px - 3, M.t + 1); g.lineTo(px + 3, M.t + 1); g.lineTo(px, M.t + 8); g.closePath(); g.fill();
      p._a.tri.push({ px, rt, prec, k2: ev ? ev.k2 : sib.k, sid });
    }
    if (ev && window.DDA) DDA.dots(p, g, X, Y, sr, x0, x1, U);
  }
  if (yzf) for (const s of sr) {                                  // a small triangle at the top says: this peak goes on above the graph
    /** @type {{ v: number, x: number } | null} */ let seg = null; const tri = x => { g.fillStyle = s.color; g.beginPath(); g.moveTo(X(x) - 4, M.t + 7); g.lineTo(X(x) + 4, M.t + 7); g.lineTo(X(x), M.t); g.closePath(); g.fill(); };
    if (DC.isSorted(s.x)) { const [i0, i1] = DC.windowIdx(s.x, x0, x1); for (const i of DC.runsAbove(s.ys, i0, i1, (/** @type {number} */ v) => U(s, v), ymax)) tri(s.x[i]); continue; }       // through the blocks of decima.js: 120 traces of 50 000 scans
    s.x.forEach((r, i) => { if (r < x0 || r > x1) return; const v = U(s, s.ys[i]); if (v > ymax) { if (!seg || v > seg.v) seg = { v, x: r }; } else if (seg) { tri(/** @type {any} */ (seg).x); seg = null; } }); if (seg) tri(/** @type {any} */ (seg).x);
  }
  // a handle sits on the sample the area ends at; the thin baseline is the one subtracted (integ, picchi.js); «Integrations» follows the transition panels' windows (integrazioni-manuali.js)
  if (typeof INTZERO === "undefined" && p.ints.some(i => i.zero)) await loadScript("integra-zero.js"); if (typeof INTBASE === "undefined" && p.ints.length) await loadScript("integra-base.js"); if (typeof AREALBL === "undefined" && p.ints.length) await loadScript("area-etichette.js"); if (typeof SEGUE === "undefined" && ESP.mrm(p) && p.ints.length) await loadScript("integra-segue.js"); const mi = /** @type {any} */ (window).MANINT; if (mi) mi.sync(); else if (p.ints.length) loadScript("m:integrazioni-manuali.js");
  if (p._carry && typeof INTBASE !== "undefined" && INTBASE.carry(p, sr)) { uiSave(); if (mi) mi.sync(); }      // the windows of the previous file, on the file chosen in the bar
  if (p._a && p._a !== frame) p._a.chromFigure = null;  // a late integration can paint over a newer frame
  const its = cas ? [] : window.SEGUE ? SEGUE.all(p, sr) : p.ints; if (!p._exp && its.some(it => (it.nz && it.nz.z) || noiseZone(p, it))) { if (window.NOISEINFO) NOISEINFO.bands(p, g, its, sr, X, H, W - M.r); else loadScript("noise-info.js").then(() => drawSoon(p)); }       // noise stretches (for S/N)
  for (const it of its) {          // integrations: filled area + draggable bars, or two anchors on SIM/MRM (not in the waterfall view); a SIM/MRM window also follows the sample shown (integra-segue.js)
    const s = sr.find(q => q.key === it.key); if (!s) continue;
    if (it.snap) snapBase(s, it); const own = typeof INTBASE !== "undefined" && INTBASE.own(s, it), r = it.none ? SEGUE.none(it) : own ? INTBASE.area(p, s, it) : INTZERO.area(s, it.a, it.b); Object.assign(it, { area: r.area, height: r.height, rt: r.rt, below: r.below, clamped: own ? r.clamped || 0 : 0, corr: corrText(p) }); const i0 = nearIdx(s.x, Math.min(it.a, it.b)), i1 = nearIdx(s.x, Math.max(it.a, it.b));
    if (it.none) { /* a follower with no points of this sample: only its bars and «A = —» */ } else if (own) INTBASE.paint(g, X, Y, U, s, it, it.id === p.isel && !p._exp); else if (it.zero) INTZERO.draw(g, X, Y, U, s, it, it.id === p.isel && !p._exp);   // manual window (zero:true): the trace between the bars down to zero
    g.strokeStyle = s.color; g.lineWidth = 2.2;
    if (ESP.mrm(p)) { if (it.fol && window.SEGUE) SEGUE.dots(g, X, Y, U, s, it); if (it.splits && window.INTVALLI && !it.fol) INTVALLI.paint(p, g, X, Y, U, s, it); } else for (const e of ["a", "b"]) { const px = X(it.zero ? INTZERO.clamp(s, it[e]) : s.x[nearIdx(s.x, it[e])]); g.beginPath(); g.moveTo(px, M.t + 10); g.lineTo(px, H - M.b); g.stroke(); g.fillStyle = s.color; g.fillRect(px - 4, M.t, 8, 12); }      // SIM/MRM: no bars, the two anchors are buttons (integra-estremi.js); a follower gets two dashed rings
    AREALBL.draw(p, g, X, Y, U, s, it, r, sr);
  } if (typeof AREALBL !== "undefined") AREALBL.flush(p, g);
  // the cursor line is not part of the canvas: it is a thin overlay (cursorLine), so the arrows move it without redrawing the chromatogram (and it never enters a PNG)
  for (const a of p.anns) {
    let top = 0; sr.forEach(s => { const i = nearIdx(s.x, a.x); top = Math.max(top, U(s, s.ys[i])); });
    drawAnn(p, g, a, X(a.x), Math.max(M.t + 1, Math.min(H - M.b, Y(top))), W, 26);
  }
  if (window.GRADIENTE) { GRADIENTE.ensure(p); if (p.overlay) GRADIENTE.draw(p, g, p._a); } if (window.ETPK && !cas) ETPK.draw(p, g, sr, { X, Y, U, x0, x1, W });      if (amp) AMPLI.marks(p, g, X, x0, x1); if (window.RICMARCHE && !cas) RICMARCHE.draw(p, g, sr, { X, x0, x1, H });      // the gradient over the traces (PNG included); then RT + m/z or nm of the main peaks (etichette-picchi.js)
  if (eligible && p._a === frame && plainChrom(p, frame)) frame.chromFigure = () => p._chromDraw === ticket && plainChrom(p, frame) &&
    sr.every((/** @type {Bag} */ t) => { const f = E.files[t.k]; return t.key === `c|${t.k}|${p.kind}` && f && !f.gone && (sr.length > 1 || t.name === f.label); }) && sr.map((/** @type {Bag} */ t) => E.files[t.k]);
  p._a.hov = (px, py) => { const bpm = (/** @type {Bag} */ s, /** @type {number} */ i) => { const m = s.bpmz && s.bpmz[i]; return m > 0 ? I18N.t("hov.bpmz", { v: m.toFixed(4) }) : ""; }, one1 = E.files.filter((/** @type {Bag} */ f) => !f.gone && f.vis).length < 2, x = xOf(p, px), rows = sr.map(s => { const i = sampleAt(s.x, x); return { s, i, v: i < 0 ? null : s.ym[i], raw: s.yraw && i >= 0 ? s.yraw[i] : null }; }).sort((a, b) => (b.v ?? -Infinity) - (a.v ?? -Infinity) || 0), ch = sr.length > 1 ? " · " + sr[0].name.split(" · ").pop() : "", one = !one1 && ch && sr.every(s => s.name.endsWith(ch) && s.name !== ch.slice(3)), nm = s => one ? s.name.slice(0, -ch.length) : hovName(s, sr.length, one1);      // one channel over several samples: named once, in the first line
    return { px, rt: x, bar: { t: x.toFixed(2), v: sr.length === 1 ? reading(rows[0].s, rows[0].v) + (bpm(rows[0].s, rows[0].i) ? " \u00b7 " + bpm(rows[0].s, rows[0].i) : "") : "" }, solo: sr.length === 1 && oneFile() && !p.overlay && rows[0].raw == null, html: new Set(sr.map(s => s.k)).size === sr.length ? hovTime(p, x, rows, nm) + (window.GRADIENTE && p.overlay ? GRADIENTE.hover(p, x, py) : "") : `<b>${I18N.t("hov.time", { v: x.toFixed(2) })}${one ? EH(ch) : ""}</b>` + rows.slice(0, 8).map((r, k) => `<div${k ? "" : ` class="top" data-i="${sr.indexOf(r.s)}" style="--tc:${EH(r.s.color)}"`}><i style="background:${r.s.color}"></i>${EH(nm(r.s).length > 30 ? nm(r.s).slice(0, 29) + "…" : nm(r.s))} <b>${EH(reading(r.s, r.v))}</b>${bpm(r.s, r.i) ? ` <span class="sm">${bpm(r.s, r.i)}</span>` : ""}${r.raw != null ? ` <span class="sm">${I18N.t("tip.raw", { v: EH(reading(r.s, r.raw)) })}</span>` : ""}</div>`).join("") + (window.GRADIENTE && p.overlay ? GRADIENTE.hover(p, x, py) : "") + (rows.length > 8 ? `<div class="sm">${I18N.t("tip.more", { n: rows.length - 8 })}</div>` : "") };
  };
  if (p.kind === "pda" && p.mz0 != null) (/** @type {any} */ (window)).XWC?.refresh(p);
  legend(p, all, (p.type === "chrom" && !isAnalog(p.kind) && p.kind !== "pda" && (p.mz0 != null || p.mz1 != null) ? I18N.t("leg.note.mz", { lo: p.mz0 ?? "min", hi: p.mz1 ?? "max" }) : "") + (p.type === "chrom" && p.kind !== "pda" && p.prec && shown().some(f => f.kind === "ms2") ? I18N.t(shown().some(f => window.TITOLI?.fixedScan(f) === "PREC" && (f.precursors || []).some(v => Math.abs(v - p.prec) < 0.6)) ? "leg.note.prod" : "leg.note.prec", { prec: p.prec }) : "") + fondoCorrNote(all) + (stk ? (p.norm100 ? I18N.t("leg.note.rowNorm") : I18N.t("leg.note.rowScale", { h: fmt(G / 0.92) })) : ""));
}
// ---- mouse over the chart: vertical line + box with the values; the line also shows in the other panels with an RT axis
const oneFile = () => E.files.filter((/** @type {Bag} */ f) => !f.gone).length < 2, xOf = (p, px) => { const a = p._a; return a.x0 + (px - M.l) / (a.W - M.l - M.r) * (a.x1 - a.x0); }, hovName = (/** @type {Bag} */ s, /** @type {number} */ n, /** @type {boolean} */ one1 = oneFile()) => one1 ? s.tid_label ?? (n > 1 ? s.ion : "") : s.name;      // hover box: file name only with 2+ files; else the trace label (the ion if several) or none
function hideHover(p) {
  if (p.tip) { p.tip.hidden = true; p.tip.style.minWidth = ""; p._tw = 0; }  if (p.vl) p.vl.hidden = true; if (window.PEAKINFO) PEAKINFO.stick(p, null); if (window.TICION) TICION.leave(p);
  if (window.PBAR) PBAR.read(p, null);      // the bar goes back to the cursor reading (or empties)
  E.panels.forEach(q => { if (q.vl && q !== p) q.vl.hidden = true; });
}
function showHover(p, px, py) {
  const a = p._a; if (!a || !a.hov || a.cas || px < M.l || px > a.W - M.r || py < M.t || py > a.H - M.b) return hideHover(p);
  const h = a.hov(px, py); if (!h) return hideHover(p); putHover(p, h, px, py); if (p.type === "chrom" && h.rt != null) window.TICION ? TICION.move(p, h.rt, py) : loadScript("tic-ion.js");      // the ion under the TIC
}
function putHover(p, h, px, py) {
  const a = p._a, cv = p.cv, at = (v, l, t, H) => { v.style.left = l + "px"; v.style.top = t + M.t + "px"; v.style.height = H - M.t - M.b + "px"; };
  // every place is read before the first write: a read after a write lays the page out again, once per panel at each pointer move
  const l = cv.offsetLeft, t = cv.offsetTop, oth = h.rt == null ? [] : E.panels.filter(q => q !== p && q.type !== "spec" && q._a && q.vl).map(q => [q, q.cv.offsetLeft, q.cv.offsetTop]);
  if (window.PEAKINFO) PEAKINFO.stick(p, h.stick ? { px: h.px, ...h.stick } : null);
  p.vl.hidden = !!h.novl; at(p.vl, l + h.px, t, a.H);
  for (const [q, ql, qt] of oth) { const b = q._a; if (!(q.vl.hidden = h.rt < b.x0 || h.rt > b.x1)) at(q.vl, ql + b.X(h.rt), qt, b.H); }
  // one file, one trace: the time and the intensity go to the fixed panel bar and the pointer stays free; with several files or traces the box stays (it is there to compare), and the bar still shows the time
  const inBar = !!(h.bar && window.PBAR && PBAR.read(p, h.bar)), quiet = inBar && h.solo;
  p.tip.hidden = quiet; if (!quiet) p.tip.innerHTML = h.html;
  if (p._twW !== a.W) { p._tw = 0; p._twW = a.W; } if (!quiet) p.tip.style.minWidth = (p._tw || 0) + "px";      // width only grows while the pointer moves, so the box does not breathe
  window.GUIDA ? GUIDA.put(h.rt, p) : loadScript("guida.js");      // before the box is measured: both measures share one layout
  if (!quiet) { p._tw = Math.max(p._tw || 0, p.tip.offsetWidth); const [tl, tt] = tipSpot(p, px, py, p.tip.offsetWidth, p.tip.offsetHeight); p.tip.style.left = tl + "px"; p.tip.style.top = tt + "px"; }
}
// ---- zoom: Ctrl/Cmd + wheel (or trackpad pinch) around the cursor; Shift + drag pans
function clampView(z0, z1, f0, f1) {
  let span = z1 - z0; const full = f1 - f0;
  if (span >= full * 0.999) return null;
  span = Math.max(span, full * 0.002);
  if (z0 < f0) { z1 += f0 - z0; z0 = f0; } if (z1 > f1) { z0 -= z1 - f1; z1 = f1; }
  return [Math.max(f0, z0), Math.min(f1, z1)];
}
// y zoom in data units (bottom, top); back to the whole axis (null) when it covers everything. quiet = no redraw (a box zoom redraws once, with the x zoom)
function zoomYTo(p, lo, hi, quiet) {
  const a = p._a, f = a.yfull;
  lo = Math.max(lo, f[0]); hi = Math.min(hi, f[1]);
  p.zoomY = hi - lo < (f[1] - f[0]) * 1e-4 ? p.zoomY : lo <= f[0] + 1e-9 && hi >= f[1] - 1e-9 ? null : [lo, hi];
  if (p.type === "spec") p.lock = null;
  if (!quiet) draw(p);
}
function zoomTo(p, z0, z1) { const [f0, f1] = p._a.full; p.zoom = clampView(z0, z1, f0, f1); draw(p); }
// ---- RT-m/z map (like Xcalibur's "Ion Map" and MZmine's 2D viewer): each pixel is the mean intensity of one ion at one instant
const DIV = [[0, [213, 94, 0]], [0.5, [250, 250, 246]], [1, [0, 114, 178]]];       // Okabe-Ito vermilion #D55E00 <-> white <-> blue #0072B2: readable by colour-blind people
function lut(stops) {
  const out = new Uint8ClampedArray(256 * 4);
  for (let i = 0; i < 256; i++) {
    const t = i / 255; let k = 0; while (k < stops.length - 2 && t > stops[k + 1][0]) k++;
    const [t0, c0] = stops[k], [t1, c1] = stops[k + 1], f = Math.min(1, Math.max(0, (t - t0) / (t1 - t0)));
    for (let c = 0; c < 3; c++) out[i * 4 + c] = c0[c] + (c1[c] - c0[c]) * f; out[i * 4 + 3] = 255;
  }
  /** @type {any} */ (out)._u32 = new Uint32Array(out.buffer); return out;
}
const LUT_DIV = lut(DIV);
// sequential palettes of the map (2D and 3D): viridis (default) and cividis, both readable by colour-blind people
const MAP_PAL = {
  viridis: [[68, 1, 84], [70, 50, 126], [54, 92, 141], [39, 127, 142], [31, 161, 135], [74, 194, 109], [159, 218, 58], [253, 231, 37]],
  cividis: [[0, 32, 76], [31, 55, 108], [70, 77, 110], [105, 100, 112], [139, 125, 119], [177, 153, 117], [217, 184, 100], [254, 232, 56]]
};
const LUTS_SEQ = {};
const lutSeq = name => LUTS_SEQ[name] || (LUTS_SEQ[name] = lut(MAP_PAL[name].map((c, i, a) => [i / (a.length - 1), c])));
const mapPal = () => window.MAPPA && MAPPA.prefs.pal === "cividis" ? "cividis" : "viridis";
const mapBg = p => window.MAPPA ? MAPPA.corrQ(p) : "";                    // the request suffix of the background correction of the panel ("", "&bg=1" or a stretch)
const palCss = (name, diff) => diff ? "linear-gradient(90deg,#D55E00,#fafaf6,#0072B2)" : `linear-gradient(90deg,${MAP_PAL[name].map(c => `rgb(${c})`).join(",")})`;
const mapOf = j => ({ ...j, m: b64F32(j.data, Number.isInteger(j.nrt) && Number.isInteger(j.nmz) ? j.nrt * j.nmz : null) });
const getMap = (k, lv, bg) => memo(`g${k}|${lv}|${bg}`, () => (lv === "pda" ? J(`api/map?k=${k}&kind=pda${bg}`) : MAPPA_PARTI.read(`${k}|${lv}|${bg}`, `api/map?k=${k}&level=${lv}${bg}`, J)).then(mapOf));
// Where another open file has data, for the whole view: the extent only (no map built or sent), or its map when it is already at hand or a DAD one.
const getExtent = (k, lv, bg) => lv === "pda" || CACHE.has(`g${k}|${lv}|${bg}`) ? getMap(k, lv, bg) : memo(`e${k}|${lv}|${bg}`, () => J(`api/map?k=${k}&level=${lv}${bg}&extent=1`));
// Whether a file has a DAD matrix (not a trace alone), probed once and kept in `_pdaMap`; true re-renders the map controls (the PDA choice).
function pdaMapOk(f) {
  if (f._pdaMap === undefined) {
    f._pdaMap = null;
    fetch(`api/map?k=${f.k}&kind=pda`).then(r => r.json()).then(j => !j.error, () => false).then(ok => {
      f._pdaMap = ok;
      for (const q of E.panels) if (q.type === "map") { if (!ok && q.mapKind === "pda" && q.k === f.k) { q.mapKind = null; draw(q); } ctl(q); } if (ok && f.kind === "trace") /** @type {any} */ (window).toolbar();      // its map button is on now
    });
  }
  return f._pdaMap === true;
}
// Optional normalisation before the comparison of two experiments: "max" divides each map by its own most intense point, "tic" by the sum of all its intensities
// (shown in parts per thousand). Without it two files acquired with different methods or injected amounts are subtracted in raw counts.
function mapNorm(m, norm) {
  if (norm !== "max" && norm !== "tic") return m;
  let t = 0; for (let i = 0; i < m.length; i++) t = norm === "max" ? Math.max(t, m[i]) : t + m[i];
  const f = t > 0 ? (norm === "max" ? 1 : 1000) / t : 1, o = new Float32Array(m.length); for (let i = 0; i < m.length; i++) o[i] = m[i] * f; return o;
}
function mapImage(p, A, B, scale, norm = "abs", fix = 0) {
  const dop = window.MAPPA ? MAPPA.diffOpt(!!B) : { show: "all", thr: B ? 0.02 : 0.004, rttol: 0 };     // mappa.js: what the difference shows, noise threshold, tolerance in RT
  const pal = mapPal(), key = `${A.k}|${B ? B.k : ""}|${scale}${scale === "gamma" ? p.gamma || 0.6 : ""}|${norm}|${pal}|${mapBg(p)}|${JSON.stringify(dop)}|${fix}`;
  if (p._img && p._img.key === key && p._img.a === A.m && p._img.b === (B ? B.d || B.m : null)) return p._img;
  const n = A.m.length, v = new Float32Array(n);
  if (B && B.d) v.set(B.d); else { const mA = mapNorm(A.m, norm), mB = B ? mapNorm(B.m, norm) : null; for (let i = 0; i < n; i++) v[i] = mB ? mA[i] - mB[i] : mA[i]; }
  const up = !B && A.kind === "pda", ref = fix > 0 ? fix : MAPREND.ref(v, up), floor = dop.thr;        // `up`: absorbance below zero is the floor of a DAD map, never as bright as a peak; ref = 99.5th percentile (MAPREND.ref), or the common one of the open files with the fixed scale
  const T = x => { if (up && x < 0) return 0; if (B && (dop.show === "up" && x < 0 || dop.show === "down" && x > 0)) return 0; const r = Math.min(1, Math.abs(x) / ref); if (r < floor) return 0; return scale === "lin" ? r : scale === "log" ? Math.log10(1 + 1000 * r) / 3 : scale === "gamma" ? Math.pow(r, p.gamma || 0.6) : Math.sqrt(r); };
  const { nrt, nmz } = A, off = document.createElement("canvas"); off.width = nrt; off.height = nmz;
  const ctx = /** @type {CanvasRenderingContext2D} */ (off.getContext("2d")), im = ctx.createImageData(nrt, nmz), tab = B ? LUT_DIV : lutSeq(pal);
  const tab32 = /** @type {Uint32Array} */ ((/** @type {any} */ (tab))._u32 || ((/** @type {any} */ (tab))._u32 = new Uint32Array(tab.buffer))), buf32 = new Uint32Array(im.data.buffer);
  for (let i = 0; i < nrt; i++) for (let j = 0; j < nmz; j++) {
    const x = v[i * nmz + j], t = T(x), q = B ? Math.round(127.5 + Math.sign(-x) * t * 127.5) : Math.round(t * 255);
    buf32[(nmz - 1 - j) * nrt + i] = tab32[q];
  }
  ctx.putImageData(im, 0, 0);
  return (p._img = { key, off, v, ref, T, a: A.m, b: B ? B.d || B.m : null });
}
// The whole view of the map: the union of the stretches with data (first to last scan with peaks; lowest to highest m/z) of the files shown and of the other open files
// of the tab, so the axes stay put when the file changes, with a small margin, inside the grid. A file without the extent or without data keeps the whole grid.
function mapView(A, B, rt0, rt1, mz0, mz1, others = []) {
  const ex = [A, B, ...others].filter(Boolean).map(q => q.extent).filter(e => e && e.rt && e.mz);
  if (!ex.length) return { rt: [rt0, rt1], mz: [mz0, mz1] };
  const lo = (i, k) => minOf(ex.map(e => e[k][i])), hi = (i, k) => maxOf(ex.map(e => e[k][i]));
  const a = lo(0, "rt"), b = hi(1, "rt"), c = lo(0, "mz"), d = hi(1, "mz"), pr = Math.max((b - a) * 0.01, 1e-3), pm = Math.max((d - c) * 0.01, 0.5);
  return { rt: [Math.max(rt0, a - pr), Math.min(rt1, b + pr)], mz: [Math.max(mz0, c - pm), Math.min(mz1, d + pm)] };
}
// A map or a spectrum that takes more than half a second says so in its panel until it is drawn: the engine may still be indexing, or read a very large index. A newer drawing takes the note over.
async function withWait(p, key, run) {
  let w = /** @type {HTMLElement | null} */ (null); const t = setTimeout(() => { if (p._still) return; p.el.querySelector(".mapwait")?.remove(); w = Object.assign(document.createElement("div"), { className: "mapwait", role: "status", textContent: I18N.t(key) }); w.style.cssText = "position:absolute;left:50%;top:50%;transform:translate(-50%,-50%);z-index:5;padding:6px 14px;border-radius:6px;background:var(--panel);border:1px solid var(--line);color:var(--muted);pointer-events:none"; p.el.appendChild(w); }, 500);
  try { return await run(p); } finally { clearTimeout(t); w?.remove(); if (!p._keep) p._still = false; }
}
async function drawMap(p) {
  if (window.MAPPA) { MAPPA.corrInit(p); MAPPA.corrPick(p); }                // an old panel gets its «Correzione»; a stretch chosen with Alt + drag becomes the background
  const { g, W, H } = setup(p.cv), ticket = p._mapDraw = {};      // the last drawing asked for wins: a slower map of the file shown before never paints over it
  const say = async (/** @type {string} */ t) => { g.clearRect(0, 0, W, H); p.leg.innerHTML = ""; p._a = null; ((/** @type {any} */ (window)).EMPTYHINT ||= await import("./empty-hint.js")).note(p, t); };
  const disableCascade = (/** @type {boolean} */ off) => { const b = /** @type {HTMLButtonElement | null} */ (p.el.querySelector('[data-o="cascade"]')); if (b) b.disabled = off; };
  disableCascade(true);
  const isPda = p.mapKind === "pda" || p.kind === "pda";
  const sf = isPda ? tabFiles(p.tab) : scanFiles(tabFiles(p.tab)); if (!sf.length) return say(I18N.t("map.noScans"));
  let f = E.browse && E.files[E.cur] && E.files[E.cur].kind === p.tab ? E.files[E.cur] : E.files[p.k];
  if (!f || (!isPda && !ESP.scans(f))) f = sf[0]; if (f.no_times && !isPda) return say(I18N.t("msg.noTimes"));
  const lv = isPda ? "pda" : f.lv, se = window.SUBREF ? SUBREF.eff(p) : null;
  let rf = isPda ? (se && se.k !== f.k ? E.files[se.k] : null) : se && ESP.scans(E.files[se.k]) && E.files[se.k].lv === lv && se.k !== f.k ? E.files[se.k] : null;      // the reference: the one of the panel or the one of the session
  let sub = null, subErr = ""; if (isPda) { if (!window.MAPDAD) { window.MAPDAD = await import("./mappa-dad.js"); ctl(p); disableCascade(true); } if (rf) ({ sub, err: subErr, rf } = await window.MAPDAD.sub(p, f, rf)); }      // DAD minus DAD: the engine resamples the reference onto the grid of A (mappa-dad.js)
  p._part = null;
  const A = sub ? { ...sub, k: f.k } : { ...(await (isPda || rf ? getMap(f.k, lv, mapBg(p)) : MAPPA_PARTI.show(p, `${f.k}|${lv}|${mapBg(p)}`, getMap(f.k, lv, mapBg(p)), mapOf))), k: f.k }, B = sub ? { k: rf.k, d: sub.m } : rf ? { ...(await getMap(rf.k, lv, mapBg(p))), k: rf.k } : null, fixed = !(sub || rf) && window.MAPPA && MAPPA.diffOpt(false).fix, others = await Promise.all(sf.filter(q => q.k !== f.k && (isPda || q.lv === lv) && !(rf && q.k === rf.k)).map(q => (fixed ? getMap : getExtent)(q.k, lv, mapBg(p)).catch(() => null)));      // the other files of the tab, same level: their extents fix the whole view (their maps only for the fixed colour scale)
  if (B && !sub && window.MAPPA) B.d = await MAPPA.diffMap(f.k, rf.k, lv, p.norm || "abs"); if (p._mapDraw !== ticket) return false;       // mappa.js: A - B in numpy, with the tolerance in RT
  const fix = fixed && !B ? maxOf([A, ...others].filter(Boolean).map(o => o.m._r?.[p.norm || "abs"] ?? ((o.m._r ||= {})[p.norm || "abs"] = MAPREND.ref(mapNorm(o.m, p.norm || "abs"), isPda)))) : 0;      // fixed colour scale: the top is the same on every file
  const im = mapImage(p, A, B, p.scale, p.norm || "abs", fix);
  const rt0 = A.rt0, rt1 = A.rt1, mzA = A.mz0, mzB = A.mz0 + A.nmz * A.dmz;
  const ext = mapView(A, B, rt0, rt1, mzA, mzB, others);                     // the whole view is where the files have data (no empty bands at the sides)
  const x0 = p.zoom ? p.zoom[0] : ext.rt[0], x1 = p.zoom ? p.zoom[1] : ext.rt[1], y0 = p.zoomY ? p.zoomY[0] : ext.mz[0], y1 = p.zoomY ? p.zoomY[1] : ext.mz[1];
  const pw = W - M.l - M.r, ph = H - M.t - M.b;
  const nTxt = { abs: "", max: I18N.t("map.norm.max"), tic: I18N.t("map.norm.tic") }[p.norm || "abs"], scTxt = p.scale === "gamma" ? I18N.t("map.sc.gamma", { g: p.gamma || 0.6 }) : I18N.t(`map.sc.${p.scale}`);
  /** @type {any} */ (window).EMPTYHINT?.clear(p); g.clearRect(0, 0, W, H); g.imageSmoothingEnabled = !!(window.MAPPA && (p.zoom || p.zoomY) && MAPPA.smooth());      // zoomed in: «Liscia» blends the stretched bins
  if (!(window.MAPPA && MAPPA.zoomImg(p, g, { A, B, im, x0, x1, y0, y1, pw, ph, norm: p.norm || "abs" })))        // mappa.js: the zoomed region on new bins
    g.drawImage(im.off, (x0 - rt0) / (rt1 - rt0) * A.nrt, (mzB - y1) / A.dmz, (x1 - x0) / (rt1 - rt0) * A.nrt, (y1 - y0) / A.dmz, M.l, M.t, pw, ph);
  const X = v => M.l + (v - x0) / (x1 - x0) * pw, Yv = v => H - M.b - (v - y0) / (y1 - y0) * ph;
  frame(g, W, H, nice(x0, x1, 8).map(t => [X(t), t]), nice(y0, y1, 6).map(t => [Yv(t), t]), XT_RT, isPda ? "nm" : "m/z");
  if (p.sel && !p._exp) { g.save(); g.globalAlpha = .16; g.fillStyle = ecss("--accent"); g.fillRect(X(p.sel[0]), M.t, X(p.sel[1]) - X(p.sel[0]), ph); g.restore(); }
  if (p.cur != null && !p._exp) { g.strokeStyle = ecss("--muted"); g.beginPath(); g.moveTo(Math.round(X(p.cur)) + .5, M.t); g.lineTo(Math.round(X(p.cur)) + .5, H - M.b); g.stroke(); g.setLineDash([]); }
  const mzAt = py => y1 - (py - M.t) / ph * (y1 - y0);
  disableCascade(isPda || !!rf);
  p._a = { cur: p.cur, x0, x1, y0, y1, X, Y: Yv, W, H, full: ext.rt, fullY: ext.mz, grid: { rt: [rt0, rt1], mz: [mzA, mzB], v: im.v, nrt: A.nrt, nmz: A.nmz, rt0, rt1, mz0: A.mz0, dmz: A.dmz }, f, mzAt, map: true, pda: isPda, dmz: A.dmz, ref: rf,
    mat: B && !isPda ? null : { v: im.v, nrt: A.nrt, nmz: A.nmz, rt0, rt1, mz0: A.mz0, dmz: A.dmz },          // the matrix of the sight's preview (mappa.js)
    mapv: (rt, mz) => { const i = Math.floor((rt - rt0) / (rt1 - rt0) * A.nrt), j = Math.floor((mz - A.mz0) / A.dmz); return i >= 0 && i < A.nrt && j >= 0 && j < A.nmz ? im.v[i * A.nmz + j] : null; } };
  p._a.hov = (px, py) => {
    const rt = xOf(p, px), mz = mzAt(py), i = Math.min(A.nrt - 1, Math.max(0, Math.floor((rt - rt0) / (rt1 - rt0) * A.nrt))), j = Math.min(A.nmz - 1, Math.max(0, Math.floor((mz - A.mz0) / A.dmz)));
    const c = !isPda && window.MAPPA && MAPPA.cellAt(p, rt, mz) || { v: im.v[i * A.nmz + j], mz0: A.mz0 + j * A.dmz, dmz: A.dmz }, v = c.v, bd = c.dmz >= 0.9 ? 0 : Math.min(5, Math.ceil(-Math.log10(c.dmz)) + 1);      // zoomed in: the cell of the region that is drawn, not the 1 Da one of the whole map
    return { px, rt, html: isPda ? `<b>${I18N.t("hov.rt", { v: rt.toFixed(2) })} · ${I18N.t("hov.nm", { v: mz.toFixed(1) })}</b><div>${I18N.t(B ? "map.hov.diff" : "map.hov.mean")}: <b>${I18N.t("hov.mau", { v: (B && v > 0 ? "+" : "") + fmtA(v) })}</b></div>` : I18N.t("map.hov", { rt: rt.toFixed(2), mz: mz.toFixed(mzd(p)), what: I18N.t(B ? "map.hov.diff" : "map.hov.mean"), v: (B && v > 0 ? "+" : "") + fmtA(v) }) + `<div class="sm">${I18N.t("map.hov.bin", { lo: c.mz0.toFixed(bd), hi: (c.mz0 + c.dmz).toFixed(bd) })}</div>` };
  };
  const L = B ? { a: EH(f.label), b: EH(rf.label) } : null; p.leg.innerHTML = B ? `<span><i class="sq" style="background:#D55E00"></i><b class="dl" title="${EH(I18N.t("map.leg2d.up.tip", L))}">${I18N.t("map.leg2d.up", L)}</b></span><span class="sm">+${fmt(im.ref)}</span><span class="cbar div" style="background:${palCss(mapPal(), true)}"></span><span class="sm">−${fmt(im.ref)}</span><span><b class="dl" title="${EH(I18N.t("map.leg2d.down.tip", L))}">${I18N.t("map.leg2d.down", L)}</b><i class="sq" style="background:#0072B2"></i></span><span class="sm">${I18N.t("map.leg2d.same", { scale: scTxt })}${nTxt}</span>` : `<span><i style="background:${f.color}"></i>${EH(f.label)}</span><span class="sm">0</span><span class="cbar" style="background:${palCss(mapPal(), false)}"></span><span class="sm">${fmt(im.ref)}</span><span class="sm">${I18N.t("map.leg2d.mean", { scale: scTxt })}${nTxt}</span>`;       // the colour bar ends: the 99.5th percentile (above it the colour saturates); difference: +end = more in the sample, 0 = same
  if (p.corrbar) p.corrbar.innerHTML = "";
  if (window.SUBREF && B) SUBREF.chip(p); if (sub || subErr) window.MAPDAD.show(p, sub, subErr, f, rf);       // what the subtraction did, or why it could not be done
  if (window.MAPPA) MAPPA.after(p);
}
