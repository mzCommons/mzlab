// @ts-strict
"use strict";
// «Opzioni di visualizzazione» of the high-resolution world: right click on a chromatogram or a spectrum → a panel of the drawer with the display options of that
// kind of chart, instead of buttons and fields scattered in the bars. EXTENDABLE: another work package adds its options with DISP.register(type, item), one list per
// kind of chart ("spec" for spectra, "chrom" for chromatograms and XIC):
//   { id, label: i18n key (may have a {input}, {select} or {check} slot that receives the control), title?: i18n key,
//     kind: "number" | "select" | "check" | "radio" | "button", min, max, step, opts: p => [[value, text]], get: p => value, set: (p, value) => …, when?: p => bool }
// Unit-resolution spectra reuse the toolbar popover from the context menu. BODY.disp of banco.js calls DISP.panel for the high-resolution drawer.
const DISP = (() => {
  const css0 = document.createElement("style");
  css0.textContent = `.dsp{display:flex;flex-direction:column;gap:8px}.dsp fieldset{border:0;margin:0;padding:0;min-width:0}.dsp fieldset legend{padding:0;margin-bottom:2px}.dsp .rdg{flex-direction:column;align-items:flex-start;gap:2px}.dsp .row{display:flex;flex-wrap:wrap;gap:4px 10px;align-items:center}.dsp label{display:inline-flex;align-items:center;gap:4px;flex-wrap:wrap}.dsp input[type=number]{width:56px;padding:2px 5px}.dsp select{padding:2px 4px;max-width:100%}.dsp button{padding:2px 8px}`;
  document.head.appendChild(css0);
  const t = (k, p) => I18N.t(k, p);
  /** @type {{ spec: any[], chrom: any[] }} */ const items = { spec: [], chrom: [] };
  const register = (type, it) => { const l = items[type] || (items[type] = []), i = l.findIndex(x => x.id === it.id); if (i >= 0) l[i] = it; else l.push(it); };
  const typeOf = p => (!p ? null : p.type === "spec" ? "spec" : p.type === "chrom" || p.type === "xic" ? "chrom" : null);
  const redraw = p => { draw(p); if (typeof uiSave === "function") uiSave(); };
  const clamp = (v, a, b) => Math.max(a, Math.min(b, v));
  // the display options of a graph are one undoable action (commands.js)
  const DISPLAY = ["thr", "nlab", "dec", "nrm", "sticks", "sty", "dots", "mk", "noCont", "rel", "gdelay", "pdaDelay", "pdaAlign", "overlay", "etpk", "lblOn", "lblOff", "lblz", "lblr", "pv", "nz", "ymaxFix", "norm100", "ticbg", "ms2tri"];
  COMMANDS.handler("spec.display", {
    read: p => JSON.stringify(DISPLAY.filter(k => p[k] !== undefined).map(k => [k, p[k]])),
    apply: (p, snap) => { const o = new Map(JSON.parse(snap)); DISPLAY.forEach(k => { if (o.has(k)) p[k] = o.get(k); else delete p[k]; }); if (p.type !== "spec") { ctl(p); shareDelay(p); } p.el?.querySelector(".sp-pop")?.dispatchEvent(new Event("restored")); AZIONI.refresh({ view: p.type, p }); },      // an open box of options shows the old values: it closes
  });

  // ---- spectrum: what the ▾ button of the spectrum and the decimals field of the bar had (the low-resolution popover is in spettro.js)
  register("spec", { id: "dec", label: "spec.par.dec", kind: "select", opts: () => [3, 4, 5].map(n => [n, String(n)]), get: () => Math.round(UIP.hrDec || 4),
    set: (p, v) => { COMMANDS.run("app.settings", COMMANDS.GLOBAL, () => { UIP.hrDec = clamp(+v || 4, 3, 5); }); try { uipSave(); } catch (e) { /* no storage */ } redrawAll(); } });
  register("spec", { id: "thr", label: "spec.par.thr", title: "spec.par.thr.title", kind: "number", min: 0, max: 100, step: 1, get: p => p.thr ?? SPEC_DEF.thr, set: (p, v) => { p.thr = clamp(Math.round(+v || 0), 0, 100); redraw(p); } });
  register("spec", { id: "nlab", label: "spec.par.nlab", title: "spec.par.nlab.title", kind: "number", min: 1, max: 60, step: 1, get: p => p.nlab ?? SPEC_DEF.nlab, set: (p, v) => { p.nlab = clamp(Math.round(+v || 1), 1, 60); redraw(p); } });
  // label fields: charge (clusters of the deconvolution) and resolving power (FWHM of the profile); greyed, with the reason, when the data are not there
  const hrOff = p => (p._a && p._a.hrp ? "" : t("lblf.off.hr"));
  register("spec", { id: "lblz", label: "lblf.z", title: "lblf.z.title", kind: "check", off: hrOff, get: p => !!p.lblz, set: (p, v) => { p.lblz = !!v; redraw(p); } });
  register("spec", { id: "lblr", label: "lblf.r", title: "lblf.r.title", kind: "check", off: p => hrOff(p) || ((p._a && p._a.data || []).some(x => x.d.pmz) ? "" : t("lblf.off.profile")), get: p => !!p.lblr, set: (p, v) => { p.lblr = !!v; redraw(p); } });
  register("spec", { id: "sticks", label: "spec.par.sticks", title: "spec.par.sticks.title", kind: "select", when: p => !!(p._a && p._a.data),
    opts: () => Object.keys(STY_KEYS).map(k => [k, t(STY_KEYS[k])]), get: p => specStyle(p) || "auto", set: (p, v) => { p.sty = v === "auto" ? null : v; p.sticks = false; redraw(p); } });
  register("spec", { id: "dots", label: "disp.dots", title: "disp.dots.title", kind: "check", get: p => !!p.dots, set: (p, v) => { p.dots = !!v; redraw(p); } });
  register("spec", { id: "marker", label: "disp.marker", title: "disp.marker.title", kind: "check", when: p => !!(p._a && p._a.markN != null), get: p => markOn(p), set: (p, v) => { p.mk = v ? Math.max(1, markLvl(p)) : 0; redraw(p); } });
  register("spec", { id: "nocont", label: "disp.noCont", title: "disp.noCont.title", kind: "check", when: p => !!p._a && !!p._a.hrp, get: p => !!p.noCont, set: (p, v) => { p.noCont = !!v; redraw(p); } });
  register("spec", { id: "contlists", label: "ctx.spec.contLists", kind: "button", get: () => null, when: p => !!p._a && !!p._a.hrp && !!window.LISTE && FEATURES.lists, set: p => LISTE.open({ hr: true }) });
  register("spec", { id: "rel", label: "disp.rel", kind: "check", get: p => !!specRel(p), set: (p, v) => { p.rel = !!v; redraw(p); } });
  // what 100 % is: radio choice, greyed out (with the reason) while the axis is in absolute intensity
  register("spec", { id: "nrm", label: "spec.nrm.label", kind: "radio", off: p => (specRel(p) ? "" : t("spec.nrm.why")), opts: () => Object.keys(NRM_KEYS).map(k => [k, t(NRM_KEYS[k])]), get: p => p.nrm || "auto",
    set: (p, v) => { p.nrm = v === "auto" ? null : v; redraw(p); } });
  // ---- chromatogram and XIC
  register("chrom", { id: "norm100", label: "disp.norm100", title: "disp.norm100.title", kind: "check", get: p => !!p.norm100, set: (p, v) => { p.norm100 = !!v; redraw(p); } });
  register("chrom", { id: "etpk", label: "ctx.chrom.etpk", title: "ctx.chrom.etpk.aria", kind: "check", when: p => (!isAnalog(p.kind) || CANALI.isSignal(p)) && !!window.ETPK, get: p => ETPK.on(p, p._a && p._a.sr ? p._a.sr.length : 1), set: (p, v) => { p.etpk = !!v; redraw(p); } });
  // ---- PDA in series before the mass spectrometer: the engine measures the delay, the user can correct it; «Align DAD and mass» only moves the optical traces on the screen
  const pdel = new Map();
  const dfile = p => (typeof shownFor === "function" ? shownFor(p).find(f => f.pda) : null) || null;
  function measured(p) {
    const f = dfile(p); if (!f) return null;
    if (!pdel.has(f.k)) { pdel.set(f.k, null); J(`api/delay?k=${f.k}`).then(j => { pdel.set(f.k, j.delay || false); if (window.BANCO) BANCO.renderInfo(); if (p.el) ctl(p); if (p.pdaAlign) draw(p); }).catch(() => pdel.set(f.k, false)); }
    return pdel.get(f.k) || null;
  }
  const optical = p => p.kind === "pda" || ESP.mrm(p) || p.overlay === "twc" || [p.kind, p.overlay].some(v => isAnalog(v) && shownFor(p).some(f => (analogOf(f, v) || {}).kind === "pda")), pdaHere = p => !!dfile(p) && optical(p);   // the DAD, a UV channel, an MRM panel with a DAD, the TWC on the right axis
  const pdaShift = p => { if (!p.pdaAlign || !optical(p)) return 0; const m = measured(p); return p.pdaDelay != null ? p.pdaDelay : m && m.peaks ? m.delay : 0; }, pdaPending = p => !!p.pdaAlign && p.pdaDelay == null && pdel.get((dfile(p) || {}).k) === null;      // the engine is still measuring the delay
  register("chrom", { id: "pdadelay", label: "disp.pdaDelay", title: "disp.pdaDelay.title", kind: "number", min: -2, max: 2, step: 0.01, when: pdaHere,
    get: p => { const m = measured(p); return p.pdaDelay != null ? p.pdaDelay : m && m.peaks ? m.delay : 0; },
    set: (p, v) => { const n = numIt(v); p.pdaDelay = isFinite(n) ? clamp(n, -2, 2) : null; shareDelay(p); redraw(p); },
    note: p => { const m = measured(p); return m && !m.peaks ? t("disp.pdaDelay.weak", { delay: m.delay.toFixed(2), corr: m.corr.toFixed(2) }) : m ? t("disp.pdaDelay.found", { delay: m.delay.toFixed(2), n: m.peaks, corr: m.corr.toFixed(2) }) : t("disp.pdaDelay.none"); } });
  register("chrom", { id: "pdaalign", label: "disp.pdaAlign", title: "disp.pdaAlign.title", kind: "check", when: pdaHere, get: p => !!p.pdaAlign, set: (p, v) => { p.pdaAlign = !!v; shareDelay(p); redraw(p); } });
  // ---- gradient over the chromatogram: the delay at the column is typed by the student (the program does not estimate the dwell volume)
  register("chrom", { id: "grad", label: "ctx.chrom.grad", title: "ctx.chrom.grad.aria", kind: "check", when: p => window.GRADIENTE && GRADIENTE.have(p), get: p => p.overlay === "grad", set: (p, v) => { p.overlay = v ? "grad" : null; redraw(p); } });
  register("chrom", { id: "gdelay", label: "disp.gdelay", title: "disp.gdelay.title", kind: "number", min: 0, max: 10, step: 0.1, when: p => p.overlay === "grad", get: p => p.gdelay || 0,
    set: (p, v) => { p.gdelay = clamp(Math.round((numIt(v) || 0) * 10) / 10, 0, 10); redraw(p); } });
  // ---- XIC in high resolution: the ion and its interval (the header only says «XIC • m/z value»); the interval is per trace, in ppm or in Da
  const xt = p => (p && p.type === "xic" ? p.traces[Math.min(p._xt || 0, p.traces.length - 1)] : null);
  const xhr = p => !!(window.HR && p && p.type === "xic" && HR.xicFiles(p.tab).some(x => HR.isHr(x, x.lv)));
  const xunit = (p, tr) => (tr.ion ? (tr.wda != null ? "da" : "ppm") : (p._xu || "da"));
  const xrefresh = (p, tr) => {
    const hf = HR.xicFiles(p.tab).find(x => HR.isHr(x, x.lv));
    tr.label = tr.ion && hf ? HR.ionText(tr.mz, hf, tr) : `m/z ${(+tr.mz).toFixed(HR.dec(HR.xicFiles(p.tab), 1))}`;
    ctl(p); redraw(p); if (window.BANCO) BANCO.renderInfo();
  };
  register("chrom", { id: "xmz", label: "disp.xmz", title: "disp.xmz.title", kind: "number", min: 0, step: 0.0001, when: p => xhr(p) && !!xt(p), get: p => (+xt(p).mz).toFixed(HR.dec(HR.xicFiles(p.tab), 1) + 1),
    set: (p, v) => { const tr = xt(p), n = numIt(v); if (!(n > 0)) return; COMMANDS.run("xic.traces", p, () => { tr.mz = rh(n, 5); }); xrefresh(p, tr); } });
  register("chrom", { id: "xunit", label: "disp.xunit", kind: "select", when: p => xhr(p) && !!xt(p), opts: () => [["ppm", "ppm"], ["da", "Da"]], get: p => xunit(p, xt(p)),
    set: (p, v) => {                                          // same interval, written in the other unit
      const tr = xt(p), cur = xunit(p, tr); if (cur === v) return;
      const f = HR.xicFiles(p.tab).find(x => HR.isHr(x, x.lv)), tol = tr.ion ? (tr.ppm ?? HR.prof(f, f.lv).tol) : (tr.w ?? p.tol) / tr.mz * 1e6;
      COMMANDS.run("xic.traces", p, () => { if (tr.ion) { if (v === "da") tr.wda = rh(tr.mz * tol * 1e-6, 5); else { delete tr.wda; tr.ppm = tol; } } else p._xu = v; });
      xrefresh(p, tr); } });
  register("chrom", { id: "xtol", label: "disp.xtol", title: "disp.xtol.title", kind: "number", min: 0, step: 0.1, when: p => xhr(p) && !!xt(p),
    get: p => { const tr = xt(p), u = xunit(p, tr), f = HR.xicFiles(p.tab).find(x => HR.isHr(x, x.lv)); return u === "da" ? +(tr.ion ? tr.wda : (tr.w ?? p.tol)).toFixed(5) : +(tr.ion ? (tr.ppm ?? HR.prof(f, f.lv).tol) : (tr.w ?? p.tol) / tr.mz * 1e6).toFixed(2); },
    set: (p, v) => { const tr = xt(p), n = numIt(v); if (!(n > 0)) return; const u = xunit(p, tr);
      COMMANDS.run("xic.traces", p, () => { if (tr.ion) { if (u === "da") tr.wda = rh(n, 5); else tr.ppm = n; } else tr.w = u === "da" ? rh(n, 5) : rh(tr.mz * n * 1e-6, 5); });
      xrefresh(p, tr); } });

  function control(it, p, k) {
    const v = it.get(p), id = `dsp-${k}`;
    if (it.kind === "number") return `<input id="${id}" data-k="${k}" type="number" min="${it.min}" max="${it.max}" step="${it.step || 1}" value="${EH(v)}">`;
    if (it.kind === "select") return `<select id="${id}" data-k="${k}">${it.opts(p).map(([o, l]) => `<option value="${EH(o)}"${String(o) === String(v) ? " selected" : ""}>${EH(l)}</option>`).join("")}</select>`;
    if (it.kind === "check") return `<input id="${id}" data-k="${k}" type="checkbox"${v && !(it.off && it.off(p)) ? " checked" : ""}${it.off && it.off(p) ? ` disabled aria-describedby="${id}-why"` : ""}>`;
    if (it.kind === "radio") { const off = it.off && it.off(p); return it.opts(p).map(([o, l]) => `<label class="rd"><input type="radio" name="${id}" data-k="${k}" value="${EH(o)}"${String(o) === String(v) ? " checked" : ""}${off ? ` disabled aria-describedby="${id}-why"` : ""}> ${EH(l)}</label>`).join(""); }
    return `<button id="${id}" data-k="${k}" type="button">${t(it.label)}</button>`;
  }
  // the body of the drawer panel for the cell p
  function panel(b, p) {
    const ty = typeOf(p), list = (ty ? items[ty] : []).filter(it => !it.when || it.when(p));
    if (!ty) { b.innerHTML = `<div class="muted">${t("disp.none")}</div>`; return; }
    b.innerHTML = `<div class="dsp"><div class="muted sm">${t("disp.for", { type: t(ty === "spec" ? "disp.type.spec" : "disp.type.chrom") })}</div>
      ${list.map((it, k) => {
        const c = control(it, p, k), title = it.title ? ` title="${EH(t(it.title))}"` : "";
        if (it.kind === "button") return `<div class="row">${c}</div>`;
        const note = it.note ? `<div class="sm muted">${EH(it.note(p))}</div>` : "";
        const why = it.off ? it.off(p) : "";
        if (it.kind === "check") return `<div class="row"><label${title}>${c} ${t(it.label)}</label></div>${why ? `<div class="sm muted" id="dsp-${k}-why">${EH(why)}</div>` : ""}${note}`;
        if (it.kind === "radio") return `<fieldset class="row rdg"${title}><legend>${t(it.label)}</legend>${c}</fieldset>${why ? `<div class="sm muted" id="dsp-${k}-why">${EH(why)}</div>` : ""}`;
        return `<div class="row"><label${title}>${t(it.label, { input: c, select: c })}</label></div>${note}`;
      }).join("")}</div>`;
    b.querySelectorAll("[data-k]").forEach(el => {
      const it = list[+el.dataset.k];
      if (it.kind === "button") el.onclick = () => COMMANDS.run("spec.display", p, () => it.set(p));
      else el.onchange = () => COMMANDS.run("spec.display", p, () => it.set(p, it.kind === "check" ? el.checked : el.value));
    });
  }
  // right click entry / palette command: the panel for the chart p (default: the active cell)
  function open(p) {
    if (p && typeof setActive === "function") setActive(p);
    if (window.BARRA) BARRA.setTab("disp");
    if (window.BANCO) BANCO.renderInfo();
  }
  return { register, panel, open, items, typeOf, pdaShift, pdaPending, pdaHere, pdaDelayValue: p => { const m = measured(p); return p.pdaDelay != null ? p.pdaDelay : m && m.peaks ? m.delay : 0; } };
})();
window.DISP = DISP;

// The delay of the detectors belongs to the run, not to a panel: the chromatograms of a view that are linked in time share it, so a UV peak has one time in all of them.
/** @param {Pannello} p @returns {Pannello[]} */
const delayMates = p => (p.tl && !p._exp ? tabPanels(p.tab).filter((/** @type {Pannello} */ q) => q !== p && q.tl && isLine(q) && !q._exp) : []);
/** gives the delay and «Align DAD and mass» of p to the linked panels @param {Pannello} p */
function shareDelay(p) {
  delayMates(p).forEach(q => {
    if (!q.pdaAlign === !p.pdaAlign && (q.pdaDelay ?? null) === (p.pdaDelay ?? null)) return;
    q.pdaAlign = !!p.pdaAlign; q.pdaDelay = p.pdaDelay ?? null;
    if (DISP.pdaHere(q)) { ctl(q); drawSoon(q); }
  });
}
/** a new or newly linked panel takes the ones of the view @param {Pannello} p */
function takeDelay(p) { const q = delayMates(p)[0]; if (q) { p.pdaAlign = !!q.pdaAlign; p.pdaDelay = q.pdaDelay ?? null; } }

/** Use the existing panel controls and return keyboard focus to the spectrum. @param {any} c */
function openUnitSpectrumOptions(c) {
  const p = c.p;
  setActive(p);
  const button = AZIONI.btn(p, "par");
  const popup = AZIONI.run("panel.par", { ...c, b: button?.offsetWidth ? button : p.el.querySelector(".hd") });
  popup?.focusFromMenu();
}

// the profile a .raw keeps beside its centroids (the engine's `profile=1`, profile-view.js): one scan at a time
DISP.register("spec", { id: "pv", label: "spec.pv", title: "spec.pv.title", kind: "select", when: p => !!(p._a && p._a.hrp && p._a.data && p._a.data.some(x => x.d.sid != null)), note: p => (p.pv && p._pvNone ? I18N.t("spec.pv.none") : ""),
  opts: () => [["centroid", I18N.t("spec.pv.centroid")], ["profile", I18N.t("spec.pv.profile")], ["both", I18N.t("spec.pv.both")]], get: p => p.pv || "centroid", set: (p, v) => { p.pv = v === "centroid" ? null : v; p._pvNone = false; draw(p); uiSave(); } });
// the noise and the baseline an FT scan carries (its header, `thermo:noise_function`): two dashed curves over the spectrum
DISP.register("spec", { id: "nz", label: "spec.nz", title: "spec.nz.title", kind: "check", when: p => !!(p._a && p._a.hrp && p._a.data && p._a.data.some(x => x.d.sid != null)),
  note: p => (p.nz && p._nzNone ? I18N.t("spec.nz.none") : ""), get: p => !!p.nz, set: (p, v) => { p.nz = !!v || undefined; p._nzNone = false; draw(p); uiSave(); } });
// Reuse the same display action in both layouts. The marker and contaminant switches stay on the bench.
if (typeof AZIONI !== "undefined") {
  const bench = () => !!window.BANCO && BANCO.on(), T = I18N.t.bind(I18N);
  AZIONI.register({ id: "spec.marker", group: "gen", order: 3, views: ["spec"], menu: false, visible: c => !!c.a?.hrp && bench(), checked: c => markOn(c.p), name: () => T("ctx.spec.marker"), aria: () => T("ctx.spec.marker.aria"),
    run: c => { COMMANDS.run("spec.display", c.p, () => { c.p.mk = markNext(c.p); }); draw(c.p); uiSave(); } });
  AZIONI.register({ id: "spec.noCont", group: "gen", order: 4, views: ["spec"], menu: false, visible: c => !!c.a?.hrp && bench(), checked: c => !!c.p.noCont, name: () => T("ctx.spec.noCont"), aria: () => T("ctx.spec.noCont.aria"),
    run: c => { COMMANDS.run("spec.display", c.p, () => { c.p.noCont = !c.p.noCont; }); draw(c.p); uiSave(); } });
  AZIONI.register({ id: "spec.disp", group: "gen", scope: "panel", order: 5, views: ["spec"], visible: c => bench() || (!c.p?.uv && !!c.p?._a?.data?.length),
    name: () => T("disp.menu"), aria: () => T("disp.menu.aria"), run: c => bench() ? DISP.open(c.p) : openUnitSpectrumOptions(c) });
  AZIONI.register({ id: "chrom.disp", group: "gen", scope: "panel", order: 5, views: ["chrom", "xic"], visible: bench, name: () => T("disp.menu"), run: c => DISP.open(c.p) });
}
