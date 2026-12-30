// @ts-strict
"use strict";
// Panel tool buttons as registry actions (barra, scope "panel"): ONE renderer AZIONI.bar, state by AZIONI.refresh.
// The shared bar (pbar.js) holds the tool buttons; the header keeps panel options, expand and close (group `e`). A button's state comes from the panel `p`, never from the DOM.
(() => {
  const T = (/** @type {string} */ k) => I18N.t(k), LENS = ["chrom", "xic", "mrm"], ALL = [...LENS, "spec", "map"], MS = (/** @type {Ctx} */ c) => ms2Chrom(c.p);
  /** map zoom and gestures (drawn only by the shared bar) @param {string} id */
  const nav = id => ({ bonly: 1, run: (/** @type {Ctx} */ c) => MAPPA.runCmd(id, MAPPA.ad2(c.p, null)) });
  const navIc = (/** @type {string} */ id) => () => MAPPA.SV(MAPPA.ICO[/** @type {any} */ (AZIONI.get(id)).ic]);
  const ic = (/** @type {string} */ w, /** @type {string} */ d) => `<svg viewBox="0 0 16 16" width="14" height="14" fill="none" stroke="currentColor" stroke-width="${w}" aria-hidden="true" focusable="false">${d}</svg>`;
  const IC_LENS = ic("1.5", '<circle cx="8" cy="8" r="4.5"/><path d="M8 1v4M8 11v4M1 8h4M11 8h4"/>'), IC_FULLRUN = ic("1.5", '<path d="M1.5 12.5h13"/><path d="M2.5 11c1.5 0 2-1.5 3-5s2-3.5 3 1 2 4 5 4" stroke-linecap="round"/>'), IC_TAB = ic("1.4", '<rect x="1.5" y="2.5" width="13" height="11" rx="1.2"/><path d="M1.5 6h13M1.5 9.7h13M6 6v7.5"/>');
  const IC_IMS = ic("1.5", '<path d="M2 1.5v12.5h12.5"/><path d="M5 11.5l1.5-1.5M8 9l1.5-1.5M11 6.5l1.5-1.5M5 7.5l1-1M8.5 4.5l1-1" stroke-linecap="round"/>');
  const IC_IMG = ic("1.5", '<rect x="1.5" y="1.5" width="13" height="13" rx="1.2"/><path d="M4 7h3V4h5v5h-2v3H7v-2H4z" fill="currentColor" stroke="none"/>');
  const IC_BLANK = ic("1.5", '<path d="M1.5 13c2-8 4-8 6 0s4 .5 7 0" stroke-linecap="round"/><path d="M1.5 13h13" stroke-dasharray="2 2"/>');
  const IC_PAR = ic("1.5", '<path d="M2.5 5h11M2.5 11h11" stroke-linecap="round"/><path d="M6 3v4M10 9v4" stroke-linecap="round"/>');   // sliders: the settings of the spectrum
  // markers button, one icon per state, drawn like the markers: filled ▼ = this scan, open ▽ = a nearby scan; off = the open ▽ alone
  const IC_MK = [ic("1.5", '<path d="M2 13.5h12M8 13.5V7"/><path d="M5.2 2.2h5.6L8 6z" stroke-linejoin="round"/>'), ic("1.5", '<path d="M2 13.5h12M8 13.5V7"/><path d="M5.2 2.2h5.6L8 6z" fill="currentColor"/>'),
    ic("1.5", '<path d="M2 13.5h12M5 13.5V8M11.5 13.5V9"/><path d="M2.8 2.5h4.4L5 6.2z" fill="currentColor"/><path d="M9.3 3.5h4.4l-2.2 3.7z" stroke-linejoin="round"/>')];
  const shift = (/** @type {Ctx} */ c) => !!(c.e && c.e.shiftKey), uv = (/** @type {Ctx} */ c) => !!c.p.uv, xw = (/** @type {Ctx} */ c) => xwc().then((/** @type {any} */ m) => m.press(c.p, shift(c))), lens = (/** @type {Ctx} */ c) => !!window.XICBTN && XICBTN.lens.ok(c.p);
  const pop = (/** @type {Ctx} */ c) => xwc().then((/** @type {any} */ m) => m.pop(c.p, c.b)), B = ' type="button"', P = ' aria-haspopup="dialog"';
  const W = (/** @type {string} */ n) => /** @type {any} */ (window)[n];
  const mode = (/** @type {string} */ m) => (/** @type {Ctx} */ c) => {
    const p = c.p;
    p._mode(m);
    if (p.imode !== m || m === "zoom") return;
    // The shared toolbar stays visible when a new panel pushes the chart below the fold.
    const r = p.cv.getBoundingClientRect();
    if (r.bottom > innerHeight || r.top < hdrH()) {
      p.cv.scrollIntoView({ block: "center", inline: "nearest", behavior: "instant" });
    }
  };
  const XU = (/** @type {Ctx} */ c) => window.XICBTN ? XICBTN.ui(c.p) : { vis: !c.p.uv, off: false, pend: false, tip: T("xicbtn.title"), ion: null };   // the XIC button of a spectrum (xic-spettro.js)
  const zoomed = (/** @type {Ctx} */ c) => !!(c.p._a && (c.p.zoom || c.p.zoomY)), full = (/** @type {Ctx} */ c) => !!c.p.el?.classList.contains("max"), dw = (/** @type {Ctx} */ c) => c.p._dwUi;
  /** @typedef {any} Ctx
   * @typedef {(c: Ctx) => any} F
   * State hooks (read `c.p`): needs (a key of NEEDS: grey with the reason when the files lack it), available, gone (hidden), dis, checked, tip, al (aria-label, "=": the tip), tx (content), ad (aria-disabled), val (select); pop: aria-expanded from p._xo; sp: Space stays on the button; bind: wire again after a refresh
   * @typedef {{ toggle?: number, bonly?: number, pop?: number, sp?: number, bid?: string, visible?: F, at?: string, nodata?: number, tag?: string, after?: () => string, ti0?: F, tip?: F, al?: string | F, tx?: string | F, checked?: F, available?: F, gone?: F, dis?: F, ad?: F, val?: F, bind?: (c: Ctx, b: HTMLElement) => void, run?: F }} Opt */
  // [data-a, views, group, title key, aria key ("=": title), text or icon, class, Opt]
  /** @type {[string, string[], string, string, string, string | ((c: Ctx) => string), string, Opt][]} */
  const ROWS = [
    ["ddaw", ["spec"], "dd", "dda.win.wait", "", "", "bt ddaw", { pop: 1, sp: 1, at: ' aria-haspopup="listbox"', needs: "ms2f", available: c => !!c.p._dws, tip: c => dw(c)?.tip ?? T("dda.win.wait"), al: c => dw(c) ? dw(c).txt + ". " + dw(c).tip : "", tx: c => dw(c)?.txt ?? I18N.t("dda.win.btn", { n: 0 }), ad: c => !!dw(c) && !dw(c).n, run: c => W("DDAELENCO").open(c.p, c.b) }],
    ["ms2tri", ["chrom", "xic"], "dd", "ctl.ms2tri.title", "ctl.ms2tri", () => T("dda.tri.btn"), "bt tgl", { toggle: 1, at: B, needs: "ms2f", available: c => !!c.p._tri, checked: c => !!c.p.ms2tri, run: c => { W("DDAELENCO").flip(c.p); AZIONI.refresh(c); } }],
    ["xicb", ["spec"], "xb", "xicbtn.title", "xicbtn.aria", "XIC", "bt xbb", { toggle: 1, sp: 1, available: c => XU(c).vis, dis: c => XU(c).off, checked: c => XU(c).pend, tip: c => XU(c).tip, run: c => XICBTN.press(c.p, shift(c)) }],
    ["xicl", ["spec"], "xb", "xicbtn.ion.title", "", "", "bt xbl", { pop: 1, at: P, gone: c => !XU(c).ion, tx: c => XU(c).ion || "", al: c => XU(c).ion ? I18N.t("xicbtn.ion.aria", { ion: XU(c).ion }) : "", run: c => XICBTN.openPop(c.p) }],
    ["xwc", ["spec"], "xb", "panel.wl.title", "", "XWC", "bt xbb", { visible: uv, at: B, gone: c => c.p._xwHas === false, run: xw }],
    ["xwcs", ["spec"], "xb", "xwc.pop.open", "=", "▾", "bt xbl", { bid: "xwcl", visible: uv, pop: 1, at: B + P, gone: c => !c.p._xwHas, run: pop }],
    ["izoom", LENS, "v", "panel.izoom.title", "ctl.izoom.aria", () => IC_ZOOM, "bt", { checked: c => c.p.imode === "zoom", run: mode("zoom") }],
    ["fit", ALL, "v", "panel.fit.title", "ctl.zreset", () => IC_FIT, "bt", { dis: c => !zoomed(c), tip: c => T(zoomed(c) ? "panel.fit.title" : "ctl.zreset.off"), run: c => { const p = c.p; pushZh(p); p.zoom = null; p.zoomY = null; if (p.type === "spec") p.lock = null; draw(p); uiSave(); } }],
    ...["mapzin", "mapzout", "maphelp"].map(id => /** @type {any} */ ([id, ["map"], "v", `cmd.${id}.tip`, `cmd.${id}.name`, navIc(id), "bt", nav(id)])),
    ["tlink", LENS, "l", "panel.tlink.title", "panel.tlink.aria", () => IC_SYNC, "bt", { toggle: 1, checked: c => !!c.p.tl, run: c => toggleTl(c.p) }],
    ["rul", ["spec"], "s", "panel.rul.title", "=", () => IC_RULER, "bt", { checked: c => !!c.p.rul, run: c => { const p = c.p; COMMANDS.run("spec.ruler", p, () => { p.rul = !p.rul; if (!p.rul && p.meas && p.meas.ref != null && !p.meas.list.length) { p.meas = null; draw(p); } }); AZIONI.refresh(c); } }],
    ["par", ["spec"], "s", "panel.par.title", "panel.par.aria", IC_PAR, "bt", { run: c => specParams(c.p, c.b) }],
    ["rel", ["spec"], "s", "panel.rel.title", "=", "%", "bt", { checked: c => !!specRel(c.p), run: c => { const p = c.p; COMMANDS.run("spec.display", p, () => { p.rel = !specRel(p); }); AZIONI.refresh(c); draw(p); uiSave(); } }],
    ["lock", ["spec"], "s", "lock.off.title", "=", c => c.p.lock || c.p.ymaxFix ? IC_LOCK : IC_UNLOCK, "bt", { toggle: 1, checked: c => !!(c.p.lock || c.p.ymaxFix), gone: c => !!c.p._exp, tip: c => T(c.p.lock || c.p.ymaxFix ? "lock.on.title" : "lock.off.title"), run: c => toggleLock(c.p) }],
    ["iauto", LENS, "i", "panel.iauto.title", "ctl.iauto.aria", () => IC_AUTO, "bt", { checked: c => c.p.imode === "auto", run: mode("auto") }],
    ["iall", LENS, "i", "panel.iall.title", "=", "&#9662;", "bt iall", { at: B + ' aria-haspopup="true"', run: c => intMenu(c.p, c.e) }],
    ["iman", LENS, "i", "panel.iman.title", "ctl.iman.aria", () => IC_MAN, "bt", { checked: c => c.p.imode === "man", run: mode("man") }],
    ["idel", LENS, "i", "panel.idel.title", "int.menu.del", () => IC_DEL_INT, "bt", { checked: c => c.p.imode === "idel", run: mode("idel") }],
    ["intf", LENS, "i", "panel.intf.title", "", "", "bt", { tag: "select", gone: c => !intfOn(c.p), tx: c => intfOpts(c.p), val: c => c.p.intf || "", run: c => { c.p.intf = c.e.target.value; } }],
    ["smooth", LENS, "t", "ctl.smooth.title", "ctl.smooth", () => IC_SMOOTH, "bt tgs", { toggle: 1, at: B, checked: c => !!c.p.smooth, tip: c => T(ESP.mrm({ type: c.p.type }) ? "ctl.mrm.smooth.title" : "ctl.smooth.title"),
      run: c => { const p = c.p; pushFields(p, "history.smooth"); p.smooth = !p.smooth; AZIONI.refresh(c); draw(p); uiSave(); } }],
    ["log", LENS, "t", "ctl.log.title", "ctl.log.aria", () => T("ctl.log"), "bt tgl", { toggle: 1, at: B, checked: c => !!c.p.log, available: c => !(MS(c) || (c.p.type === "chrom" && c.p.kind === "pda")), tip: c => T(MS(c) ? "ctl.noMs2" : "ctl.log.title"),
      run: c => { const p = c.p; COMMANDS.run("panel.source", p, () => { p.log = !p.log; }); AZIONI.refresh(c); draw(p); uiSave(); } }],
    ["xic", ["chrom", "xic", "map"], "x", "ctx.chrom.xic", "", c => c.p.kind === "pda" ? "XWC" : "XIC", "bt", { available: c => !MS(c), needs: c => (c.p.kind === "pda" ? "" : "scans"), gone: c => c.p.kind === "pda" && c.p._xwHas === false, ti0: c => T(c.p.kind === "pda" ? "panel.wl.title" : MS(c) ? "panel.xic.off" : "ctx.chrom.xic"), run: c => c.p.kind === "pda" ? xw(c) : AZIONI.run("data.xic", { ...c, view: "data" }) }],
    ["xblk", ["xic"], "x", "xblank.title", "=", IC_BLANK, "bt", { pop: 1, at: B + P, needs: "scans", run: c => loadScript("m:xic-bianco.js").then(() => W("XICBIANCO").pop(c.p, c.b)) }],      // same window in every file, blank overlay and sample/blank ratio (xic-bianco.js, lazy)
    ["ionimg", LENS, "tp", "img.btn", "=", IC_IMG, "bt", { pop: 1, at: B + P, needs: "pixels", run: async c => { (await ionImage()).open(c.p); } }],      // the image of the ion over the pixels of an imaging run (ion-image.js, lazy)
    ["xwcl", ["chrom"], "x", "xwc.pop.open", "=", "▾", "bt xbl", { pop: 1, at: B + P, gone: c => !c.p._xwHas, run: pop }],
    ["ticbg", ["chrom"], "tb", "ctl.ticbg.on", "=", "", "bt tgl", { pop: 1, toggle: 1, at: B + P, available: c => W("TICBG")?.applies(c.p), checked: c => !!W("TICBG")?.on(c.p), tip: c => T(W("TICBG")?.on(c.p) ? "ctl.ticbg.off" : "ctl.ticbg.on"), tx: () => W("TICBG")?.icon || "", bind: (c, b) => W("TICBG")?.wire(c.p, b), run: c => W("TICBG").press(c.p) }],
    ["ms2mk", ["spec"], "e", "ctl.ms2mk.title", "=", "", "bt xbp", { toggle: 1, sp: 1, at: B, needs: "ms2f", tx: c => IC_MK[markLvl(c.p)], tip: c => T([ "ctl.ms2mk.t0", "ctl.ms2mk.t1", "ctl.ms2mk.t2" ][markLvl(c.p)]), available: c => !!c.p._dws, checked: c => !!c.p._a && c.p._a.markN != null && markOn(c.p),      // flags on the peaks that started an MS2; without the MS2 panel it brings the panel back and shows them
      run: c => { const p = c.p; COMMANDS.run("spec.display", p, () => { if (p.duo == null && W("DDA")) W("DDA").ensure(p); p.mk = p._a && p._a.markN != null ? markNext(p) : 1; }); AZIONI.refresh(c); draw(p); uiSave(); } }],      // in the spectrum header, always in view (owner, 15 Dec): the flags of the MS2 on the Full Scan
    ["xicp", ["spec"], "e", "xiclens.toggle", "=", IC_LENS, "bt xbp", { toggle: 1, checked: c => uv(c) ? !!UIP.uvLens : !!UIP.xicLens && lens(c), available: c => uv(c) || lens(c), tip: c => T(uv(c) ? "xiclens.uvtoggle" : "xiclens.toggle"), run: c => uv(c) ? XICBTN.setUvLens(!UIP.uvLens) : XICBTN.setLens(!UIP.xicLens) }],      // in the spectrum header, not in the shared bar (owner, 11 Dec); on a UV spectrum it is the chromatogram lens
    ["xicf", ["spec"], "e", "xiclens.fullrun", "=", IC_FULLRUN, "bt xbp", { toggle: 1, visible: c => !uv(c), checked: c => window.XICLENS ? XICLENS.isFull() : !!UIP.xicFull, available: lens, run: () => XICBTN.setFull(!(window.XICLENS ? XICLENS.isFull() : UIP.xicFull)) }],      // peak window / whole run of the lens, reachable while the lens is off
    ["tabp", ["spec"], "tp", "tabp.btn.title", "=", IC_TAB, "bt tpb", { pop: 1, at: B + P, run: c => TABPICCHI.open(c.p) }],
    ["imob", ["spec"], "tp", "ims.btn", "=", IC_IMS, "bt", { pop: 1, at: B + P, needs: c => uv(c) ? "" : "ims", available: c => !uv(c) && [1, 2].includes(c.p.level) && c.p.r0 != null, run: async c => { (await imsMap()).open(c.p); } }],      // m/z against ion mobility for the window of the spectrum (ims-map.js, lazy)
    ["more", ALL, "e", "panel.more.title", "=", () => typeof AZIONI_ICONE === "undefined" ? "⋯" : AZIONI_ICONE.svg("gear"), "bt hmb", { at: B + ' hidden aria-expanded="false"', after: () => h`<span class="hmore" hidden role="group" aria-label="${T("panel.more.title")}"></span>` }],
    ["dl", ALL, "e", "panel.dl.title", "=", () => IC_DL.replace(";margin-right:4px", ""), "bt", { sp: 1, at: B + ' aria-haspopup="menu"', run: c => dlMenu(c.p, c.e) }],      // in the panel header, just left of «maximise» (owner, 8 Dec)
    ["max", ALL, "e", "panel.max.title", "=", c => full(c) ? IC_FSX : IC_FS, "bt fsb", { tip: c => T(full(c) ? "panel.max.exit" : "panel.max.title"), run: c => c.p._setMax(!c.p.el.classList.contains("max")) }],
    ["close", ALL, "e", "panel.close", "=", "&times;", "x", { nodata: 1, run: c => closePanelWithUndo(c.p) }],
  ];
  for (const [id, views, bar, ti, al, tx, cl, o] of ROWS) AZIONI.register({ id: "panel." + id, group: "tools", views, menu: false, barra: true, scope: "panel", bar, bid: id, ti, al, tx, cl, name: () => T(ti), svg: () => "", ...o, toggle: o.toggle ?? (o.checked ? 1 : 0) });   // on/off: aria-pressed
  /** the state of a button, from the panel only @param {any} a @param {Ctx} c */
  const st = (a, c) => {
    // `needs` the open files lack (AZIONI.why): the button stays, grey (aria-disabled, so the tooltip shows in every browser), the reason as its tooltip
    const w = AZIONI.why(a, c), ok = !a.available || !!a.available(c), gone = !w && (!ok || !!(a.gone && a.gone(c))), tip = w || (a.tip || a.ti0 || (() => T(a.ti)))(c);
    return { gone, dis: !gone && !w && !!(a.dis && a.dis(c)), on: ok && !w && !!a.checked && !!a.checked(c), tip, al: typeof a.al === "function" ? a.al(c) : a.al === "=" ? tip : a.al ? T(a.al) : "",
      tx: typeof a.tx === "function" ? a.tx(c) : a.tx, ex: a.pop ? !!(c.p._xo && c.p._xo[a.bid]) : null, ad: w ? true : a.ad ? !!a.ad(c) : null, val: a.val ? a.val(c) : null };
  };
  const html = (/** @type {any} */ a, /** @type {Ctx} */ c) => {
    const s = st(a, c), tag = a.tag || "button";
    return h`<${raw(tag)} class="${a.cl + (s.on ? " on" : "")}"${raw((a.nodata ? "" : ` data-a="${a.bid}"`) + (a.toggle ? ` aria-pressed="${s.on}"` : "") + (a.at || "") + (s.ex == null ? "" : ` aria-expanded="${s.ex}"`) + (s.ad == null ? "" : ` aria-disabled="${s.ad}"`) + (s.gone ? " hidden" : "") + (s.dis ? " disabled" : ""))}${raw(s.al ? h` aria-label="${s.al}"` : "")} title="${s.tip}">${raw(s.tx)}</${raw(tag)}>${raw(a.after ? a.after() : "")}`;
  };
  const wire = (/** @type {any[]} */ l, /** @type {Ctx} */ c, /** @type {HTMLElement} */ host) => {
    for (const a of l) {
      const b = /** @type {HTMLElement | null} */ (host.querySelector(a.nodata ? ".x" : `[data-a="${a.bid}"]`));
      if (!b) continue;
      if (a.run) /** @type {any} */ (b)[a.tag ? "onchange" : "onclick"] = (/** @type {Event} */ e) => AZIONI.run(a.id, { ...c, e, b });
      if (a.sp) for (const t of ["keydown", "keyup"]) b.addEventListener(t, e => { if (/** @type {KeyboardEvent} */ (e).key === " ") e.stopPropagation(); });   // Space must not start the scan walk (scroll.js)
      if (a.bind) a.bind(c, b);
    }
  };
  /** the buttons of `c.p` into `host`: the shared bar with `pb` ({of, groups, wrap}), a group only when it has a button; without `pb` the header (group `e`) @param {any} c {view, p} @param {HTMLElement} host @param {any} [pb] */
  AZIONI.bar = (c, host, pb) => {
    const l = AZIONI.list(c, "barra").filter(a => pb ? pb.of(a) : a.bar === "e"), g = (/** @type {string} */ k) => l.filter(a => pb.of(a) === k).map(a => html(a, c)).join("");
    host.innerHTML = pb ? pb.groups.map((/** @type {string[]} */ [k, t]) => { const s = g(k); return s ? pb.wrap(k, t, s, l.filter(a => pb.of(a) === k).length) : ""; }).join("") : l.map(a => html(a, c)).join("");
    wire(l, c, host);
  };
  /** writes only what changed: the signature of the state is kept on the button */
  const patch = (/** @type {any} */ b, /** @type {any} */ a, /** @type {ReturnType<typeof st>} */ s) => {
    const sig = [s.gone, s.dis, s.on, s.tip, s.al, s.tx, s.ex, s.ad, s.val].join("\u0001");
    if (b._sig === sig) return false; b._sig = sig;
    b.hidden = s.gone; if ("disabled" in b) b.disabled = s.dis;
    b.classList.toggle("on", s.on); if (a.toggle) b.setAttribute("aria-pressed", String(s.on));
    if (a.bid === "fit" && b.dataset.tip != null) {
      b.dataset.tip = s.tip;
      b.setAttribute("aria-description", s.tip);
    } else if (b.title !== s.tip) b.title = s.tip;
    if (s.al) { if (b.getAttribute("aria-label") !== s.al) b.setAttribute("aria-label", s.al); } else b.removeAttribute("aria-label");
    if (s.ex != null) b.setAttribute("aria-expanded", String(s.ex));
    if (s.ad != null) b.setAttribute("aria-disabled", String(s.ad)); else b.removeAttribute("aria-disabled");      // a `needs` met again (files loaded) leaves no stale grey
    if (s.tx !== "" && s.tx != null && b._tx !== s.tx) { b._tx = s.tx; b.innerHTML = s.tx; }
    if (s.val != null && "value" in b) b.value = s.val;
    return true;
  };
  /** the bar button `id` while the bar shows `p`, else null @param {any} p @param {string} id @returns {HTMLElement | null} */
  AZIONI.btn = (p, id) => window.PBAR?.btn(p, id) || p?.el?.querySelector(`.hd [data-a="${id}"]`) || null;      // download and expand live in the panel header
  /** a popover opens or closes: aria-expanded is kept in p._xo @param {any} p @param {string} id @param {boolean} on */
  AZIONI.expanded = (p, id, on) => { (p._xo ||= {})[id] = !!on; AZIONI.refresh({ view: p.type, p }); };
  /** draws the state of p into the bar buttons (no-op while the bar shows another panel) @param {Ctx} c {view, p} */
  AZIONI.refresh = c => {
    const p = c.p; if (!p.el) return;
    const hd = p.el.querySelector(".hd");      // the header buttons (lens switch, expand) follow their own panel, whichever panel the bar shows
    if (hd) for (const a of AZIONI.list(c, "barra")) { if (a.bar !== "e" || a.nodata || a.bid === "more") continue; const b = hd.querySelector(`[data-a="${a.bid}"]`); if (b) patch(b, a, st(a, c)); }
    const bar = window.PBAR; if (!bar) return;
    bar.dots(p);
    const host = bar.tools(p); if (!host) return;
    let ch = false;
    for (const a of AZIONI.list(c, "barra")) {
      if (a.nodata || a.bid === "more") continue;
      const b = /** @type {HTMLElement | null} */ (host.querySelector(`[data-a="${a.bid}"]`)); if (!b) continue;
      ch = patch(b, a, st(a, c)) || ch;
      if (a.bind) a.bind(c, b);
    }
    if (ch) bar.paint(p);
  };
  const lazy = () => setTimeout(() => { loadScript("panel-menu.js"); loadScript("m:amplifica.js"); }, 1000);      // only after the load event: asked earlier, the scripts race the start-up (red e2e_menu_coerenti, #5056)
  if (typeof document === "undefined" || document.readyState === "complete" || !window.addEventListener) lazy(); else window.addEventListener("load", lazy, { once: true });      // «Amplify region…» of the spectrum menu (amplifica.js)
})();
