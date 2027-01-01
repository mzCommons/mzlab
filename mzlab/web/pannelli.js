// @ts-strict
// @ts-noany
// @ts-check
// Floating panels of the Dati view: placement, drag, resize, tabs, saved images / Excel names. Classic script loaded right after explore.js (shared globals).
// ------------------------------------------------------------------ floating panels
/** @param {number} [w] @param {number} [h] */
function place(w, h) {
  // a new panel goes under the existing ones, as wide as the page
  const W = w || hostWidth(), H = h || 300;
  const tp = tabPanels(), y = tp.length ? maxOf(tp.map((/** @type {Pannello} */ p) => p.y + p.h)) + pnlGap() : 0;
  return { x: 0, y, w: W, h: H, full: !w };
}
// fixed slots: full-width panels sit one under the other; dragging one up or down makes the others change place
// (final = false: the dragged panel follows the mouse; final = true: it drops into its slot)
// spectra made from a chromatogram (double click, or linked) travel with it when it is dragged
const dockedP = (/** @type {Pannello} */ q) => !!(window.DDA && DDA.docked(q));  // MS2 spectrum of a DDA trio sitting to the right of its Full Scan (dda.js)
const hasDocked = (/** @type {Pannello} */ p) => !!(window.DDA && E.panels.some((/** @type {Pannello} */ q) => q.dock === p.id && DDA.docked(q)));
const followers = (/** @type {Pannello} */ p) => {
  const f = tabPanels().filter((/** @type {Pannello} */ q) => q !== p && q.full && q.el && q.type === "spec" && (q.link === p.id || q.src === p.id));
  return [...f, ...tabPanels().filter((/** @type {Pannello} */ q) => q.full && q.el && q.type === "spec" && q.dock != null && f.some((/** @type {Pannello} */ x) => x.id === q.dock))];  // + the MS2 panel docked to one of them
};
const pnlGap = () => /** @type {any} */ (pnlGap).v ??= (parseFloat(getComputedStyle(document.documentElement).getPropertyValue("--pnl-gap")) || 6);  // space between stacked panels: the CSS token
const gapAfter = (/** @type {Pannello} */ a, /** @type {Pannello} */ b) => (window.DDA && b && DDA.joined(a, b)) ? 0 : pnlGap();  // the chromatogram and its Full Scan of a DDA trio touch each other
function restack(/** @type {Pannello} */ drag, /** @type {boolean} */ final, /** @type {Pannello[]} */ grp = []) {
  grp = grp.filter(q => !dockedP(q));
  const st = tabPanels().filter((/** @type {Pannello} */ q) => q.full && q.el && !dockedP(q));
  const others = st.filter((/** @type {Pannello} */ q) => q !== drag && !grp.includes(q)).sort((/** @type {Pannello} */ a, /** @type {Pannello} */ b) => a.y - b.y), c = drag.y + drag.h / 2;
  let idx = others.filter((/** @type {Pannello} */ q) => q.y + q.h / 2 < c).length;
  if (others.length && drag.y < others[0].y + others[0].h * 0.5) idx = 0;
  const order = others.slice(); order.splice(idx, 0, drag, ...grp);  // the group stays together, in its own order
  placeRows(order, (/** @type {Pannello} */ q) => final || (q !== drag && !grp.includes(q)));  // the others close the gap; the dragged ones are placed at the drop
  E.panels.sort(LAYOUT.ordine);
  if (window.DDA) DDA.sync();
}
function relayout() {  // after a panel changes height: keep the order, close or open the gap
  placeRows(stackOrder());
  if (window.DDA) DDA.sync();
}
const minW = (/** @type {Pannello} */ q) => q.type === "map" ? 480 : 440;  // narrowest a panel is drawn side by side (a row that does not fit is shown stacked)
/** @param {Pannello[]} order @param {(q: Pannello) => boolean} [only] */
function placeRows(order, only) {  // rows of the stack (layout.js): y for all, x/w/h for the panels that share a row
  const g = LAYOUT.colloca(order, hostWidth(), pnlGap(), minW, gapAfter);
  order.forEach((/** @type {Pannello} */ q) => { const r = g.pos.get(q); if (!r || only && !only(q)) return; q.x = r.x; q.y = r.y; q.w = r.w; q.h = r.h; apply(q); });
}
// the «#n» of every panel of the tab, in the title, in order from the top (follows moves); keys 1-9 activate the panel
// a two-link chain: the link to the paired panel (one stroke weight, currentColor); `off`: the broken chain of a spectrum that follows nothing
function linkGlyph(off = false) { const s = document.createElementNS("http://www.w3.org/2000/svg", "svg"); for (const [k, v] of Object.entries({ viewBox: "0 0 24 24", width: "15", height: "15", fill: "none", stroke: "currentColor", "stroke-width": "2", "stroke-linecap": "round", "stroke-linejoin": "round", "aria-hidden": "true" })) s.setAttribute(k, v); s.classList.add(off ? "plu" : "plk"); s.innerHTML = off ? '<path d="M9 17H7A5 5 0 0 1 7 7M15 7h2a5 5 0 0 1 4 8M8 12h4M2 2l20 20"/>' : '<path d="M15 7h3a5 5 0 0 1 0 10h-3m-6 0H6A5 5 0 0 1 6 7h3"/><path d="M8 12h8"/>'; return s; }
function panelNumEl(/** @type {any} */ n, /** @type {boolean} */ light = false) { const e = document.createElement("span"); e.className = light ? "pn pnl2" : "pn"; e.textContent = I18N.t("panel.num.label", { n: n ?? "?" }); return e; }
const panelGo = (/** @type {Pannello} */ q) => loadScript("panel-reveal.js").then(() => revealPanel(q), () => {});
function numberPanels() {
  const st = tabPanels().filter((/** @type {Pannello} */ q) => q.el).sort(LAYOUT.ordine);
  E.panels.forEach((/** @type {Pannello} */ q) => { const n = q.el && q.el.querySelector(".pnum"); if (n) n.hidden = true; });
  st.forEach((/** @type {Pannello} */ q, /** @type {number} */ i) => { const n = q.el.querySelector(".pnum"); q.num = i + 1; n.textContent = I18N.t("panel.num.label", { n: i + 1 }); n.hidden = false; n.setAttribute("role", "img"); n.setAttribute("aria-label", I18N.t("panel.num.aria", { n: i + 1 })); n.title = I18N.t("panel.num.title", { n: i + 1 }); });
  markPairs(st); }
// hover or focus on a panel of a pair lights its mate. A function of its own: a listener written inside markPairs would keep the whole list of that moment, so every spectrum closed since
function pairHover(/** @type {Pannello} */ a) {
  const el = /** @type {Bag} */ (a.el); if (el._pairBound) return;
  el._pairBound = true;
  const lit = (/** @type {boolean} */ on) => { const m = a._mate; if (m && m.el) m.el.classList.toggle("pair-hi", on); };
  let at = ""; a.el.addEventListener("pointermove", e => { const p = e.clientX + "," + e.clientY; if (e.movementX || e.movementY || (at && at !== p)) lit(true); at = p; }); a.el.addEventListener("mouseleave", () => { at = ""; lit(false); });      // a real move (the coordinates too: movementX of a pointermove stays 0 in WebKit), not mouseenter or the synthetic move after a layout: a panel that appears under a parked pointer must not thicken the line
  a.el.addEventListener("focusin", () => lit(true)); a.el.addEventListener("focusout", () => lit(false));
}
// a spectrum following a chromatogram: both share a coloured side bar and a link-glyph + n title tag (not colour alone); hover or focus on one lights the other. The spectrum's tag (a broken chain: follows nothing) is the button of the follow menu; the MS2 tab follows by precursor
function markPairs(/** @type {Pannello[]} */ st) {
  let ord = 0; const idx = new Map(), tag = (/** @type {Pannello} */ a, /** @type {string} */ arrow, /** @type {number | null} */ num, /** @type {string} */ tip, /** @type {Pannello | null} */ target) => {
    const fo = a.type === "spec" && a.dda == null && (a.tab || E.tab) !== "ms2", t = document.createElement(fo || target ? "button" : "span"); t.className = fo ? "ppair fol" : "ppair"; t.append(...(arrow === "link" || arrow === "unlink" ? [linkGlyph(arrow === "unlink")] : [arrow]), ...(num != null ? [panelNumEl(num, true)] : [])); t.title = tip; t.setAttribute("aria-label", tip);
    if (fo || target) { /** @type {HTMLButtonElement} */ (t).type = "button"; t.classList.add("go"); } if (fo) { t.setAttribute("aria-haspopup", "menu"); t.onclick = (/** @type {MouseEvent} */ e) => { if (target) panelGo(target); followMenu(a, e); }; } else if (target) t.onclick = () => panelGo(target);
    // the badge lights the cursor of its own panel with a class: a `:has()` rule on the header restyled every part of the panel at each readout written there
    const own = () => a.el.classList.toggle("pair-own", t.matches(":hover,:focus-visible"));
    for (const ev of ["pointerenter", "pointerleave", "focus", "blur"]) t.addEventListener(ev, own);
    (a.el.querySelector(".pnum") || a.el.firstChild).after(t);
  };
  E.panels.forEach((/** @type {Pannello} */ q) => { q._mate = null; if (q.el) { delete q.el.dataset.pair; q.el.classList.remove("pair-own"); q.el.querySelectorAll(".ppair").forEach((/** @type {Element} */ x) => x.remove()); } });
  st.forEach((/** @type {Pannello} */ sp) => {
    const src = sp.type === "spec" && sp.link ? st.find((/** @type {Pannello} */ q) => q.id === sp.link) : null;
    if (!src) { const s1 = sp.dda != null ? st.find((/** @type {Pannello} */ q) => q.id === sp.dda) : null; /* the MS2 panel of a DDA trio follows its Full Scan: same colour, its link chip */ if (s1) { sp.el.dataset.pair = s1.el.dataset.pair ||= "1"; tag(sp, "link", s1.num, I18N.t("dda.link.aria", { n: s1.num }), s1); sp._mate = s1; } else if (sp.type === "spec" && (sp.tab || E.tab) !== "ms2") tag(sp, "unlink", null, I18N.t("spec.follow.none.title"), null); return; }
    if (!idx.has(src)) idx.set(src, ++ord);
    const c = (idx.get(src) - 1) % 4 + 1;
    /** @type {[Pannello, string, Pannello, string][]} */ ([[src, "link", sp, "panel.pair.to"], [sp, "link", src, "spec.follow.aria"]]).forEach(([a, arrow, b, key]) => {
      a.el.dataset.pair = String(c);
      tag(a, arrow, b.num, I18N.t(sp.uv ? (a === sp ? "spec.follow.uv.aria" : "panel.pair.to.uv") : key, { n: b.num }), b);
      pairHover(a);
      a._mate = b;
    });
    if (sp.uv && src.cur != null) cursorLine(src, false);  // Refresh the link label without broadcasting a stale RT while a different trace redraws.
  });
  paintScanOf();
}
function followMenu(/** @type {Pannello} */ p, /** @type {MouseEvent} */ e) { e.stopPropagation(); loadScript("panel-reveal.js").then(() => followMenuL(p, e), () => {}); }
document.addEventListener("keydown", e => {
  if (S.view !== "data" || e.ctrlKey || e.metaKey || e.altKey || !/^[1-9]$/.test(e.key) || /INPUT|SELECT|TEXTAREA/.test(document.activeElement?.tagName || "") || Q("dialog[open]")) return;
  if (fsPanel()) return;
  const q = tabPanels().filter((/** @type {Pannello} */ x) => x.el).sort(LAYOUT.ordine)[Number(e.key) - 1]; if (!q) return;
  setActive(q); front(q.el); window.scrollTo({ top: Q("#dpanels").getBoundingClientRect().top + scrollY + q.y - hdrH() - 12, behavior: FRAME.behavior() });
});
function fitHost() { syncWorkEmpty(); if (window.DDA) DDA.sync(); numberPanels(); if (window.ARRANGE) ARRANGE.sync(); Q("#dpanels").style.height = maxOf(tabPanels().map((/** @type {Pannello} */ p) => p.y + p.h + 16), tabPanels().length ? 0 : 520) + "px"; }
// a full-width panel (with its child spectra) swaps with its neighbour, dragged by its header (movePanel: the same move, for tests)
function stackOrder() { return tabPanels().filter((/** @type {Pannello} */ q) => q.full && q.el && !dockedP(q)).sort(LAYOUT.ordine); }
// block that moves together: a chromatogram with its child spectra; the others, in order
function blockOf(/** @type {Pannello} */ p) { const grp = [p, ...(p.type === "chrom" || p.type === "xic" || p.type === "mrm" ? followers(p).sort((a, b) => a.y - b.y) : [])].filter(q => q === p || !dockedP(q)), st = stackOrder(), others = st.filter((/** @type {Pannello} */ q) => !grp.includes(q)); return { grp, others, at: others.filter((/** @type {Pannello} */ q) => q.y < p.y).length }; }
function movePanel(/** @type {Pannello} */ p, /** @type {number} */ dir) {
  if (!p.full) return;
  const b = blockOf(p), j = b.at + dir; if (j < 0 || j > b.others.length) return;
  const order = b.others.slice(); order.splice(j, 0, ...b.grp);
  placeRows(order);
  if (window.DDA) DDA.sync();
  E.panels.sort(LAYOUT.ordine); front(p.el); uiSave();
}
const apply = (/** @type {Pannello} */ p) => { p.el.style.left = p.x + "px"; p.el.style.top = p.y + "px"; p.el.style.width = p.w + "px"; p.el.style.height = p.h + "px"; };

// a panel just asked for may be below the fold: the page scrolls to it and its border flashes (only the scroll under reduced motion)
function reveal(/** @type {Pannello} */ p) {
  if (!p || !p.el) return p;
  const calm = FRAME.calm();
  FRAME.next(() => FRAME.next(() => {
    p.el.scrollIntoView({ block: "nearest", behavior: FRAME.behavior() });
    if (!calm) { p.el.classList.remove("flash"); void p.el.offsetWidth; p.el.classList.add("flash"); setTimeout(() => p.el.classList.remove("flash"), 1100); }
  }));
  return p;
}
// Panel titles: the default ones are saved as CODES ("@chrom"), never as translated text, so a saved session opens in either language.
// A title the student typed is kept as written. Italian titles saved by earlier versions become codes when the panel is created.
const PT = { chrom: "@chrom", spec: "@spec", xic: "@xic", mrm: "@mrm", map: "@map", product: "@product", isosim: "@isosim", composite: "@composite" };
/** @type {Record<string, string>} */
const PT_OLD = { "Cromatogramma": PT.chrom, "Spettro di massa": PT.spec, "Ione estratto (XIC)": PT.xic, "Transizioni MRM": PT.mrm, "Mappa RT-m/z": PT.map, "Spettro degli ioni prodotto": PT.product, "Simulazione isotopica": PT.isosim, "Spettro composito": PT.composite };
const ptProduct = (/** @type {number | null} */ prec) => prec != null ? `@product:${prec}` : PT.product;
// a chromatogram of the MS2 tab is a TIC of its experiment; it names a precursor only when the file holds several (titoli.js)
const ptMs2 = (/** @type {number | null} */ prec) => prec == null ? "@ms2tic" : window.TITOLI && TITOLI.nPrecOf(tabFiles("ms2")) <= 1 ? "@ms2tic" : `@ms2prec:${prec}`;
const ptComposite = (/** @type {string} */ t0, /** @type {string} */ t1) => `@composite:${t0}:${t1}`;
function ptNorm(/** @type {string} */ s) {
  if (!s || typeof s !== "string") return s;
  if (PT_OLD[s]) return PT_OLD[s];
  let m = /^Spettro degli ioni prodotto · (\S+)$/.exec(s); if (m) return "@product:" + m[1];
  m = /^MS2 · precursore (\S+)$/.exec(s); if (m) return "@ms2prec:" + m[1];
  m = /^Spettro composito · RT (\S+)–(\S+) min$/.exec(s); if (m) return ptComposite(m[1], m[2]);
  return s;
}
function ptitle(/** @type {string} */ s) {  // the title to show
  if (!s || s[0] !== "@") return s || "";
  const [c, ...a] = s.slice(1).split(":");
  if (c === "product") return a[0] != null ? I18N.t("panel.title.productOf", { ms: "MS²", prec: a[0] }) : I18N.t("panel.title.product");
  if (c === "ms2tic") return I18N.t("panel.title.ticMs2", { ms: "MS²" });
  if (c === "ms2prec") return I18N.t("panel.title.ms2prec", { ms: "MS²", prec: a[0] });
  if (c === "composite") return a.length ? I18N.t("panel.title.composite", { t0: a[0], t1: a[1] }) : I18N.t("panel.title.compositeBare");
  return ["chrom", "spec", "xic", "mrm", "sim", "map", "isosim", "uv"].includes(c) ? I18N.t(`panel.title.${c}`) : s;
}
const ptitleP = (/** @type {Pannello} */ p) => window.TITOLI ? TITOLI.di(p) : ptitle(p.title);  // the shown title of a live panel (a typed title is kept)
function closePanel(/** @type {Pannello} */ p) {
  if (!p) return;
  // the last mate of a row goes back to the full width (a panel resized alone is not touched: it has no mates)
  const mates = E.panels.filter((/** @type {Pannello} */ q) => q !== p && q.full && q.riga != null && q.riga === p.riga);
  if (mates.length === 1) { mates[0].quota = null; mates[0].x = 0; mates[0].w = hostWidth(); }
  if (window.DDA) DDA.onClose(p);
  fsInert(null, p); hideHover(p);
  if (p._ro) p._ro();
  if (p._ac) p._ac.abort(0);  // every listener it put on document/window goes too
  p._a = null;
  // the bitmaps go back now: whatever still holds the detached canvas (a late draw, the undo list) holds 1x1, not the picture (the undo draws a new panel)
  if (p.el) { p.el.querySelectorAll("canvas").forEach((/** @type {HTMLCanvasElement} */ c) => { c.width = c.height = 1; }); p.el.querySelectorAll(".ppair").forEach((/** @type {Element} */ x) => x.remove()); p.el.remove(); }
  // nor may a closed panel lead to the ones closed before it (its chips, its mate, the last active panel of a tab): a long session would keep them all in a chain
  p._mate = null; for (const t in E.activeBy) if (E.activeBy[t] === p) E.activeBy[t] = null;
  STATO.rimuovi(p, "close");
  if (E.active === p) setActive(null); // after the removal (PBAR.sync)
}

/** Focus held by a panel or the toolbar that closes it falls on the body when it goes: give it to the last panel left or the drop area. @param {any[]} list */
const holdsFocus = list => { const a = document.activeElement; return !!a && a !== document.body && (list.some(q => q.el && q.el.contains(a)) || !!a.closest("#tools")); };
function focusAfterClose(/** @type {boolean} */ had) {
  const a = document.activeElement, t = E.panels[E.panels.length - 1]?.el?.querySelector("button:not(:disabled)") || document.getElementById("drop");
  if (had && (!a || a === document.body || !a.isConnected) && t instanceof HTMLElement && t.offsetParent) { t.focus({ preventScroll: true }); t.scrollIntoView({ block: "nearest" }); }
}

const PANEL_REL = /** @type {const} */ (["link", "src", "dda", "dock", "duo"]);
/** Where every panel stands (height, row, share of the row) and what it is tied to, by id: a step that closes or opens panels moves the others and cuts their ties, and rows are renumbered, so a panel that comes back needs all of them. */
const placesNow = () => E.panels.map((/** @type {any} */ p) => [p.id, p.y, p.riga, p.quota, PANEL_REL.map(k => p[k] ?? null)]);
/** A tie made meanwhile stays, and so does a panel opened meanwhile: after the row at its height, on a row of its own (the row numbers of `l` are of another moment). @param {any[][]} l */
function placesBack(l) {
  const live = (/** @type {number | null} */ was) => { const id = HISTORY ? HISTORY.idNow(was) : was; return id == null ? undefined : E.panels.find((/** @type {any} */ x) => x.id === id); };
  l.forEach(([id, y, riga, quota, rel]) => {
    const q = /** @type {any} */ (live(id)); if (!q) return;
    Object.assign(q, { y, riga, quota }); PANEL_REL.forEach((k, i) => { q[k] = (live(q[k]) ?? live(rel[i]))?.id ?? null; });
  });
  const back = new Set(l.map(r => live(r[0]))), top = l.reduce((m, r) => Math.max(m, (r[2] ?? -1) + 1), 0);
  E.panels.forEach((/** @type {any} */ q) => { if (q.full && !back.has(q)) { q.y += .5; if (q.riga != null) q.riga += top; } });
  fitWidth();      // a panel alone in its row is as wide as the page is now: the window can have changed since
}
/** Opens a closed panel again: the older steps that name it (`id`) act on the new one; its ties come back with placesBack. @param {number} id @param {any} rec */
function reopenAs(id, rec) { const q = reopenPanel(rec); PANEL_REL.forEach(k => { q[k] = null; }); HISTORY?.follow({ id }, q); HIDDEN.prune(); return q; }

/** The X of a panel: it closes at once and «Removed · Undo» opens it again, in its place and with its integrations, zoom and settings (history.js). @param {any} p */
function closePanelWithUndo(p) {
  const snapshot = JSON.stringify(panelRec(p)), places = placesNow(), tab = p.tab;
  const automatic = autoPlotHeight.get(p) === p.h;
  const pid = p.id, dda = p.dda, primary = dda != null && !p.extra && E.panels.find((/** @type {Pannello} */ x) => x.id === dda)?.duo === pid;
  const what = typeof p.title === "string" && p.title ? p.title : I18N.t("history.panel");
  const after = () => { relayout(); fitHost(); uiSave(); if (tabFiles("ms2").length) renderFileList(); };
  let /** @type {string[]} */ unticked = [];
  let id = pid;      // the id, not the panel: a closed one must not live as long as the stack
  const chiudi = () => {
    const cur = E.panels.find((/** @type {Pannello} */ x) => x.id === (HISTORY ? HISTORY.idNow(id) : id)); if (!cur) return;
    // Slide neighbours into a gap. At the bottom, settle the refit before the next close target moves.
    const last = cur.full && !E.panels.some((/** @type {Pannello} */ q) => q !== cur && q.full && q.tab === cur.tab && q.y >= cur.y);
    const had = holdsFocus([cur]); closePanel(cur); id = cur.id;
    // A file opened by name after this close has no history step of its own.
    unticked = E.panels.length ? [] : visNow();
    if (!E.panels.length) untickAll();
    const settle = () => { after(); fitPlotHeightsNow(); };
    if (last && window.TRANS) TRANS.jump(settle); else settle();
    focusAfterClose(had);
  };
  chiudi();
  if (!HISTORY) return;
  HISTORY.removed({ what, tab, data: snapshot, redo: chiudi, undo: () => {
    if (unticked.length) E.files.forEach((/** @type {MzFile} */ f) => { if (!f.gone && unticked.includes(f.file)) f.vis = true; });
    const q = reopenAs(id, JSON.parse(snapshot)); placesBack(places);
    // Undo gives the product a new id. Keep a replacement primary even when this close is redone.
    if (q.dda != null && !q.extra) {
      const survey = E.panels.find((/** @type {Pannello} */ x) => x.id === q.dda);
      if (primary && survey && (survey.duo == null || survey.duo === q.id)) survey.duo = q.id;
      else q.extra = true;
    }
    if (automatic) trackAutomaticPlots([q]);
    after(); ctl(q); redrawAll();
  } });
}

/** The files ticked in the side list, to give them back with the undo of the close that emptied the work area. */
const visNow = () => E.files.filter((/** @type {MzFile} */ f) => f.vis).map((/** @type {MzFile} */ f) => f.file);      // names: the numbers move when a file leaves for good
/** Closing the last panel leaves no file ticked: the work area goes back to the landing. */
function untickAll() { E.files.forEach((/** @type {MzFile} */ f) => { f.vis = false; }); renderFileList(); renderNav(); syncWork(); }
function visBack(/** @type {string[]} */ names) { E.files.forEach((/** @type {MzFile} */ f) => { f.vis = names.includes(f.file) && !f.gone; }); }

/** The X of the toolbar: every panel closes and no file stays ticked; one entry of the stack opens them all again with the ticks. `leaving`: their files close too, so the saved work keeps the panels and the caller has its own undo (open-now-raro.js) */
function closeAllPanels(leaving = false) {
  const recs = E.panels.map((/** @type {Pannello} */ p) => /** @type {[number, any]} */ ([p.id, panelRec(p)])), places = placesNow(), vis0 = visNow();
  const go = () => {
    const had = holdsFocus(E.panels); E.panels.slice().forEach((/** @type {Pannello} */ p) => closePanel(p));
    untickAll(); relayout(); fitHost(); if (!leaving) uiSave();
    if (tabFiles("ms2").length) renderFileList();
    redrawAll();
    workClosedAll(); focusAfterClose(had);
  };
  go();
  if (leaving || !HISTORY || !recs.length) return;
  HISTORY.removed({ what: I18N.t("history.panels"), data: JSON.stringify(recs.map((/** @type {any[]} */ r) => r[1])), redo: go, undo: () => {
    visBack(vis0); workClosedAll(false);
    const made = recs.map((/** @type {[number, any]} */ [id, rec]) => reopenAs(id, rec)); placesBack(places);
    relayout(); fitHost(); renderFileList(); renderNav(); syncWork(); uiSave(); made.forEach((/** @type {Pannello} */ q) => ctl(q)); redrawAll();
  } });
}

function cleanupOrphanPanels() {
  let changed = false;
  for (let iter = 0; iter < 5; iter++) {
    const /** @type {Pannello[]} */ toClose = [];
    for (const p of E.panels) {
      if (p._pre) continue;      // the panels of a file being indexed wait for its first layout (tic-provvisorio.js)
      if (p.type === "spec") {
        const f = E.files[p.k];
        const linked = p.link ? E.panels.find((/** @type {Pannello} */ q) => q.id === p.link) : null;
        if (p.link) {
          if (!linked || toClose.includes(linked)) {
            toClose.push(p);
          } else if (!f || !f.vis || f.gone) {
            // a file of its own tab; an MS2 spectrum takes one holding its precursor
            const vf = tabFiles(p.tab || E.tab).filter((/** @type {MzFile} */ x) => x.vis && !x.gone), nf = (p.level > 1 && p.prec != null ? vf.find((/** @type {MzFile} */ x) => ms2Holds(x, p.prec)) : null) || vf[0];
            if (nf) { p.k = nf.k; if (p.el) draw(p); }
            else toClose.push(p);
          }
        } else if (!f || !f.vis || f.gone) {
          // the MS2 panel of a DDA file stays with its Full Scan: ticking another file hides this file's MS2 entry, not its Full Scan
          const s1 = p.dda == null ? null : E.panels.find((/** @type {Pannello} */ q) => q.id === p.dda && !toClose.includes(q)), m2 = s1 && E.files[s1.k] && window.DDA ? DDA.ms2Item(E.files[s1.k]) : null;
          if (!m2 || m2.gone) toClose.push(p);
          else if (p.k !== m2.k) { p.k = m2.k; p.sid = p.ion = p.avg = null; p.title = "MS2"; if (p.el) draw(p); }
        }
      } else if (p.type === "map") {
        const f = E.files[p.k];
        if (!f || !f.vis || f.gone) {
          toClose.push(p);
        }
      } else if ((p.type === "chrom" || p.type === "mrm" || p.type === "xic")) {
        const tab = p.tab || E.tab;
        const own = p.type === "chrom" && tab === "trace";      // the chart of a detector stays while a file with that detector is shown
        const fs = ms2PairFiles(p) || (own || tab && tab !== E.tab ? tabFiles(tab) : shownFor(p)).filter((/** @type {MzFile} */ f) => f.vis && !f.gone && (!own || holdsTrace(p, f)));
        if (fs.length === 0 && !ms2Rehome(p)) {
          toClose.push(p);
        }
      }
    }
    if (!toClose.length) break;
    toClose.forEach(p => closePanel(p));
    changed = true;
  }
  if (changed) {
    relayout();
    fitHost();
    if (tabFiles("ms2").length) renderFileList();
  }
}

/** a chromatogram of the MS2 scans @param {Pannello | Bag} p */
const ms2Chrom = p => p.type === "chrom" && (p.tab || E.tab) === ESP.ms2 && !/^(pda|press|reg|an:)/.test(p.kind);
/** «+» panel tab: the active one if it shows a file, else the first ticked file's (no MRM if `scan`) @param {boolean} [scan] */
const tabNuovo = (scan = false) => {
  const files = /** @type {MzFile[]} */ (E.files).filter(f => !f.gone && ESP.ids.includes(f.kind) && (!scan || ESP.voce(f.kind)?.spettri));
  return (files.find(f => f.vis && f.kind === E.tab) || files.find(f => f.vis) || { kind: E.tab }).kind;
};
/** @param {string} t */
const suTab = t => { if (t !== E.tab) window.setTab?.(t, true, "new-panel"); return t; };
/** @param {string} type @param {Bag} o @param {Pannello} [after] */
function addPanel(type, o, after) {
  // the panel is completed field by field below, by type: it only satisfies Pannello at the end
  const p = /** @type {Pannello} */ (/** @type {unknown} */ ({ id: E.seq++, type, anns: [], ints: [], ...o }));
  if (!p.tab) { p.tab = type === "mrm" || (E.tab === "mrm" && /^(pda|press|an:)/.test(o.kind)) ? "mrm" : E.tab === "mrm" ? (tabFiles("full").length || !tabFiles("ms2").length ? "full" : "ms2") : E.tab; if (p.tab !== E.tab && window.setTab) window.setTab(p.tab, true, "new-panel"); }
  const lv0 = (E.files[o?.k ?? 0] || {}).lv || 1;
  if (type === "chrom") Object.assign(p, { prec: o.prec ?? null, ks: o.ks ?? null, ptol: o.ptol ?? null, kind: o.kind || "tic", sel: null, cur: null, smooth: o.smooth ?? false, zoom: o.zoom || null, title: ptNorm(o.title) || PT.chrom });
  if (type === "spec") Object.assign(p, { k: o.k ?? 0, all: !!o.all, r0: o.r0 ?? null, r1: o.r1 ?? null, level: o.level ?? lv0, prec: o.prec ?? null, zoom: o.zoom || null, title: ptNorm(o.title) || PT.spec });
  if (type === "xic") Object.assign(p, { traces: o.traces || [], tol: o.tol ?? TOL0, smooth: o.smooth ?? false, sel: null, cur: null, zoom: o.zoom || null, title: ptNorm(o.title) || PT.xic });
  if (type === "mrm") Object.assign(p, { tr: o.tr ?? "", smooth: o.smooth ?? false, sel: null, cur: null, zoom: o.zoom || null, title: ptNorm(o.title) || (window.SIMUI && SIMUI.allSim() ? "@sim" : PT.mrm), area: o.area ?? true, _trs: [] });
  if (type === "map") Object.assign(p, { k: o.k ?? 0, mapKind: o.mapKind === "pda" && E.files[o.k ?? 0]?.pda ? "pda" : null, scale: o.scale || "lin", gamma: o.gamma, ref: o.ref ?? "", norm: o.norm || "abs", corr: o.corr, bgr: o.bgr || null, zoom: o.zoom || null, zoomY: o.zoomY || null, sel: null, cur: null, title: ptNorm(o.title) || PT.map });
  if (type !== "map") p.zoomY = Array.isArray(o.zoomY) && o.zoomY.length === 2 ? o.zoomY : null;   // y zoom of the plot (an old notebook's "yz" is simply ignored)
  if (type !== "spec" && type !== "map") Object.assign(p, { mode: o.mode || "ovl", log: !!o.log, hid: o.hid || {} });
  if (type !== "spec" && type !== "map") Object.assign(p, { bk: o.bk ?? "", fondo: FONDO.migra(o), clipDraw: FONDO.clipOld(o) });
  if (type !== "spec" && type !== "map") {
    p.pdaAlign = !!o.pdaAlign; p.pdaDelay = typeof o.pdaDelay === "number" ? o.pdaDelay : null; p.overlay = ["grad", "press", "twc"].includes(o.overlay) || String(o.overlay || "").startsWith("an:") ? o.overlay : null; p.gdelay = +o.gdelay || 0;  // gradient over the traces (gradiente.js) and its delay at the column, in min
    p.etpk = typeof o.etpk === "boolean" ? o.etpk : undefined;  // peak labels (etichette-picchi.js): undefined = the default for the number of traces
    p.tl = o.tl ?? true;  // the chromatograms of a view are linked by default (one panel can be unlinked)
    const mate = p.tl && o.zoom === undefined ? E.panels.find((/** @type {Pannello} */ q) => q.tl && q.tab === p.tab && q.type !== "spec" && q.type !== "map" && q.zoom) : null;
    if (mate) p.zoom = /** @type {[number, number]} */ ([...mate.zoom]);
    if (window.DISP && o.pdaAlign === undefined && o.pdaDelay === undefined) takeDelay(p);
  }  // linked time axis
  if (type === "chrom") p.ms2tri = !!o.ms2tri;  // triangles of the MS2 scans on the survey chromatogram
  if (type === "xic") p.adduct = o.adduct || defAdduct();
  if (type === "spec") Object.assign(p, { bg: o.bg ?? "", bw0: o.bw0 ?? null, bw1: o.bw1 ?? null, bw2: o.bw2 ?? null, bw3: o.bw3 ?? null, bwi: o.bwi ?? 0, lock: o.lock ? { pending: true } : null, ymaxFix: o.ymaxFix > 0 ? +o.ymaxFix : null, si: null,
    rel: typeof o.rel === "boolean" ? o.rel : null, sticks: !!o.sticks, sty: ["stick", "line", "fill"].includes(o.sty) ? o.sty : null, nrm: ["scan", "view", "all"].includes(o.nrm) ? o.nrm : null, dots: !!o.dots, mk: typeof o.mk === "boolean" || typeof o.mk === "number" ? o.mk : null, noCont: !!o.noCont, thr: o.thr ?? 5, nlab: o.nlab ?? 10, lblOn: Array.isArray(o.lblOn) ? o.lblOn : undefined, lblOff: Array.isArray(o.lblOff) ? o.lblOff : undefined, lblz: o.lblz === true ? true : undefined, lblr: o.lblr === true ? true : undefined, nz: o.nz === true ? true : undefined, pv: o.pv === "profile" || o.pv === "both" ? o.pv : undefined, dec: o.dec ?? null, meas: o.meas && Array.isArray(o.meas.list) ? o.meas : null, rul: false });   // lock: only open/closed is saved, the values are measured again
  if (type !== "xic") p.traces = p.traces || [];
  const g = (p.w && p.h) ? { x: p.x ?? 0, y: p.y ?? 0, w: p.w, h: p.h } : place(undefined, type === "map" ? 360 : undefined);
  Object.assign(p, g);
  const el = document.createElement("div");
  el.className = "card pnl " + type;
  el.innerHTML = `<div class="hd"><span class="pnum pn" hidden></span><b class="ttl" tabindex="0" title="${I18N.t("panel.rename.hint")}"></b>${type === "spec" ? '<span class="rtl" aria-live="polite" aria-atomic="true"></span>' : ""}<span class="ctl"></span>${type === "map" ? "" : '<span class="rd"></span>'}<span class="tbs"></span></div><canvas></canvas><div class="vl" hidden></div><div class="cl" hidden></div>${type === "spec" || type === "map" ? "" : '<button type="button" class="clh" role="slider" hidden></button>'}<div class="tip" hidden></div><div class="leg"></div>${["chrom", "xic", "mrm", "spec", "map"].includes(type) ? `<div class="corrbar" role="dialog" tabindex="-1" hidden aria-label="${EH(I18N.t("corr.info.dlg"))}"></div>` : ""}${type === "spec" ? '<div class="leg2"></div>' : ""}`;
  p._ac = new AbortController();
  p.el = el; p.vl = el.querySelector(".vl"); p.cl = el.querySelector(".cl"); p.ch = el.querySelector(".clh"); p.tip = el.querySelector(".tip"); p.cv = el.querySelector("canvas"); p.rd = el.querySelector(".rd"); p.leg = el.querySelector(".leg"); p.leg2 = el.querySelector(".leg2"); p.corrbar = el.querySelector(".corrbar");
  AZIONI.bar({ view: type, p }, /** @type {HTMLElement} */ (el.querySelector(".tbs")));
  Q("#dpanels").appendChild(el);
  STATO.aggiungi(p, "open"); apply(p); fitHost();
  // move (drag the header), bring to front, resize (handle at the bottom right), maximize
  el.addEventListener("mousedown", () => { front(el); setActive(p); });
  el.querySelector(".hd").addEventListener("mousedown", (/** @type {MouseEvent} */ e) => {
    if (/** @type {Element} */ (e.target).closest("input,select,button,label,option") || el.classList.contains("max")) return;
    const sx = e.clientX - p.x, sy = e.clientY - p.y;
    const grp = p.full ? followers(p).sort((a, b) => a.y - b.y) : [], off = new Map(grp.map(q => [q, q.y - p.y]));
    if (p.full) { el.classList.add("drag"); grp.forEach(q => q.el.classList.add("drag")); }
    let left = false;
    const mv = (/** @type {MouseEvent} */ ev) => {
      if (!left && p.full) { left = true; if (LAYOUT.inRiga(p, stackOrder())) LAYOUT.esci(p, E.panels, hostWidth()); }  // a panel dragged by its header leaves its row
      p.y = Math.max(0, ev.clientY - sy);
      if (p.full) { p.x = 0; grp.forEach(q => { q.y = Math.max(0, p.y + /** @type {number} */ (off.get(q))); q.x = 0; apply(q); }); restack(p, false, grp); } else p.x = Math.max(0, ev.clientX - sx);
      apply(p); fitHost();
    };
    const up = () => { removeEventListener("mousemove", mv); removeEventListener("mouseup", up); if (p.full) { el.classList.remove("drag"); grp.forEach(q => q.el.classList.remove("drag")); restack(p, true, grp); fitHost(); } uiSave(); };
    addEventListener("mousemove", mv); addEventListener("mouseup", up); e.preventDefault();
  });
  let skip = 2;  // the first notification of each of the two watched elements is the initial size
  const onSize = () => {
    if (skip > 0) { skip--; return; }
    if (!el.classList.contains("max") && el.offsetWidth > 60) { p.w = el.offsetWidth; p.h = el.offsetHeight; const row = p.full && LAYOUT.inRiga(p, stackOrder()); if (row) LAYOUT.altezza(p, E.panels); if (p.full && !row && !dockedP(p) && !hasDocked(p) && Math.abs(p.w - Q("#dpanels").clientWidth) > 8) { if (p._hw != null && Math.abs(Q("#dpanels").clientWidth - p._hw) > 1) fitWidth(); else p.full = false; } if (p.full) relayout(); fitHost(); uiSave(); }
    FRAME.cancel(p._raf); p._raf = FRAME.next(() => drawSized(p));
    if (p._fitW !== el.offsetWidth) { p._fitW = el.offsetWidth; hideHover(p); fitHdNow(p); }  // both observers fire: one fit per width; the hover line and box stand at a place of the old width
  };
  const offA = FRAME.ro(el, onSize), offB = FRAME.ro(p.cv, onSize); p._ro = () => { offA(); offB(); };   // the canvas too: it shrinks when the legend or the controls wrap
  // full screen of THIS panel (any panel, also the ones added later): the button, Esc, and the graph is redrawn at the new size on the way in and out
  const fsB = el.querySelector('[data-a="max"]');
  p._setMax = (/** @type {boolean} */ on) => {
    el.classList.toggle("max", on); fsB.innerHTML = on ? IC_FSX : IC_FS; fsInert(on ? p : null);
    if (on) { setActive(p); front(el); p._sy = scrollY; loadScript("panel-reveal.js").catch(() => {}); } else if (p._sy != null && window.fsBack) fsBack(p._sy);
    fsB.title = I18N.t(on ? "panel.max.exit" : "panel.max.title");
    AZIONI.refresh({ view: p.type, p });   // the bar's expand button shows the same
    FRAME.cancel(p._raf); p._raf = FRAME.next(() => { draw(p); setTimeout(() => draw(p), 120); });
  };
  hdMoreInit(p);
  ARRANGE.grip(p);
  if (p.type === "spec" && window.XICBTN) XICBTN.wire(p);
  if (["chrom", "xic", "mrm"].includes(type)) {  // tools (one at a time): zoom (drag an interval), automatic integration (click a peak), manual integration (drag an interval), delete integration (click a peak); the buttons follow p.imode (AZIONI.refresh)
    p._mode = (/** @type {string} */ m) => { p.imode = p.imode === m ? null : m; if (p.imode && p.imode !== "zoom") toOverlaid(p); AZIONI.refresh({ view: p.type, p }); p.cv.style.cursor = p.imode === "zoom" ? "zoom-in" : p.imode === "idel" ? "pointer" : p.imode ? "cell" : "crosshair"; cursorLine(p); };
    if (p.imode) p.cv.style.cursor = p.imode === "idel" ? "pointer" : "cell";  // MRM panels open with the manual integration tool ready
  }
  el.querySelector(".ttl").ondblclick = async () => { const v = await ask(I18N.t("panel.rename.prompt"), ptitle(p.title)); if (v) { COMMANDS.run("panel.rename", p, () => { p.title = v === ptitle(p.title) ? p.title : v; }); ctl(p); uiSave(); } };
  attach(p); ctl(p); p.ready = draw(p);
  return p;
}
const redrawAll = () => tabPanels().forEach(draw);
// many requests in the same frame (window resize, a burst of answers) become one redraw
let redrawRaf = 0;
const redrawSoon = () => { if (!redrawRaf) redrawRaf = FRAME.next(() => { redrawRaf = 0; redrawAll(); }); };
// Esc leaves the full screen of a panel (after the measure and the playback: azioni-esc.js)
ESC.registra({
  id: "schermo-intero", prio: 50,
  aperto: () => !!E.panels.find((/** @type {Pannello} */ q) => q.el && q.el.classList.contains("max") && q._setMax),
  chiudi: () => { const m = E.panels.find((/** @type {Pannello} */ q) => q.el && q.el.classList.contains("max")); if (m && m._setMax) m._setMax(false); },
});
// full screen: ONLY that panel exists; the rest (header, file list, tabs, toolbar, other panels) is inert to click, wheel and keys
const fsPanel = () => E.panels.find((/** @type {Pannello} */ q) => q.el && q.el.classList.contains("max"));
/** @param {Pannello | null} on @param {Pannello | null} [closing] */
function fsInert(on, closing) {
  document.querySelectorAll("header,#dfiles,#tools,#dpanels>.pnl").forEach(e => {
    if (on && e !== on.el) e.setAttribute("inert", ""); else if (!on) e.removeAttribute("inert");
  });
  if (!on && !closing) document.documentElement.classList.remove("fs-on"); else if (on) document.documentElement.classList.add("fs-on");
}
const imageStrip = async () => (await window.sayLoading(import("./panel-image.js"))).strip;          // here also for banco.js: a script with an import() of its own leaves the start-up packs
// copy of a plot on a white background (a transparent PNG looks black in some viewers), under the strip of panel-image.js
function whiteCanvas(/** @type {HTMLCanvasElement} */ cv, /** @type {{ height: number, paint: (g: CanvasRenderingContext2D) => void }} */ strip) {
  const sc = cv.width / Math.max(cv.clientWidth, 1), top = Math.round(strip.height * sc);
  const c = document.createElement("canvas"); c.width = cv.width; c.height = cv.height + top;
  const g = /** @type {CanvasRenderingContext2D} */ (c.getContext("2d")); g.fillStyle = "#ffffff"; g.fillRect(0, 0, c.width, c.height); g.drawImage(cv, 0, top);
  g.scale(sc, sc); strip.paint(g);
  return c;
}
/** Where a spectrum comes from: MS level, precursor, time and scan, each once. @param {Pannello} p @returns {string[]} */
function specCaption(p) {
  const d = p._a?.data || [], out = [I18N.t("export.desc.spec", { ms: "MS" + (p.level || 1) })];
  if (p.level > 1 && p.prec != null && p.prec !== "") out.push(I18N.t("dda.kid.prec", { prec: p.prec }));
  if (p.r0 != null && p.r1 != null) out.push(I18N.t("hov.rt", { v: p.r1 - p.r0 > 1.6 * scanStep(p.k) ? `${p.r0.toFixed(2)}–${p.r1.toFixed(2)}` : ((p.r0 + p.r1) / 2).toFixed(2) }));
  return d.length > 1 ? out : [...out, p.leg.textContent.trim()];          // the scan number belongs to one file
}
/** One line that says what the plot shows: files, kind of plot, range, corrections. @param {Pannello} p */
function plotCaption(p) {
  const a = p._a || {}, fs = imageFiles(p), typed = p.title && p.title[0] !== "@" ? p.title : "";
  const pol = [...new Set(fs.map((/** @type {MzFile} */ f) => polLabel(f)).filter((/** @type {string} */ x) => x && x !== "ESI?"))].join(" ");
  const fn = p.type === "map" && a.ref ? `${a.f.label} − ${a.ref.label}` : fs.map((/** @type {MzFile} */ f) => f.label).join(", ");
  const kind = ptitleP({ ...p, title: "" }), parts = [fn && fn + (pol ? ` (${pol})` : ""), typed];
  if (p.uv) parts.push(kind, p.leg.querySelector(".uvrt")?.textContent.trim());
  else if (p.type === "spec") parts.push(...specCaption(p));
  else if (p.type === "xic") parts.push("XIC", (p.traces || []).map((/** @type {Traccia} */ t) => t.label || ("m/z " + t.mz.toFixed(mzd(p)))).join(", "));
  else if (p.type === "map") parts.push(a.ref ? I18N.t("figure.cap.diff", { map: kind }) : kind, a.y0 != null ? `${a.pda ? "nm" : "m/z"} ${a.y0.toFixed(0)}–${a.y1.toFixed(0)}` : "");
  else parts.push(kind);
  if (p.type !== "spec" && a.x0 != null && a.x1 != null) parts.push(`RT ${a.x0.toFixed(2)}–${a.x1.toFixed(2)} min`);
  return [...parts, ...a.map && a.ref ? [] : plotCorr(p)].filter(Boolean).join(" · ");
}

// bring a panel to the front (z-index is renumbered before it can reach the menus, which sit above 10000)
function front(/** @type {HTMLElement} */ el) {
  el.style.zIndex = String(++E.z);
  if (E.z > 5000) { E.panels.slice().sort((/** @type {Pannello} */ a, /** @type {Pannello} */ b) => (+a.el.style.zIndex || 0) - (+b.el.style.zIndex || 0)).forEach((/** @type {Pannello} */ q, /** @type {number} */ i) => { q.el.style.zIndex = String(10 + i); }); E.z = 10 + E.panels.length; el.style.zIndex = String(++E.z); }
}
// active panel (outlined): its cursor can be moved scan by scan with the arrow keys
function setActive(/** @type {Pannello | null} */ p) { STATO.attiva(p, "activate"); E.panels.forEach((/** @type {Pannello} */ q) => q.el.classList.toggle("act", q === p)); if (window.BANCO) BANCO.sync2(); if (window.PBAR) PBAR.sync(); }
// a point the arrows stop at: an MS scan with no signal (0) is skipped; an optical or pump trace is measured at every point, zero and below included
const hasPoint = (/** @type {Pannello} */ p, /** @type {number} */ y) => (p.kind === "pda" || isAnalog(p.kind) ? Number.isFinite(y) : !!y);
// MS2 precursor chromatograms: scans are sparse (one every few cycles) and many are empty. Nearest scan WITH data, either around x (d = 0)
// or strictly beyond x in the direction d; g = half the smaller gap to its neighbours, so the spectrum window holds that scan and no other.
function ms2Near(/** @type {Pannello} */ p, /** @type {number} */ x, /** @type {number} */ d) {
  let best = null;
  for (const s of p._a.sr) {
    if (E.files[s.k]?.kind === "mrm") continue;
    const xs = s.x, yy = s.y, e = 1e-6;
    for (let i = 0; i < xs.length; i++) {
      if (!hasPoint(p, yy[i]) || (d > 0 && xs[i] <= x + e) || (d < 0 && xs[i] >= x - e)) continue;
      const dist = Math.abs(xs[i] - x); if (best && dist >= best.dist) { if (d > 0) break; continue; }
      best = { dist, rt: xs[i], k: s.k, i, s };
      if (d > 0) break;  // first scan beyond x going right
    }
  }
  if (!best) return null;
  const xs = best.s.x, i = best.i, gaps = [xs[i] - xs[i - 1], xs[i + 1] - xs[i]].filter(v => v > 0);
  return { ...best, g: (gaps.length ? minOf(gaps) : scanStep(best.s.k)) * 0.9 };
}
// One step along the scans of the active chromatogram (d = +-1, or +-5 with Maiusc). The cursor line moves by itself (no redraw of the whole chromatogram
// unless the view or the selection changes) and the linked spectra are asked to redraw once per frame. Returns false at the first/last scan.
function stepScan(/** @type {Pannello} */ p, /** @type {number} */ d, /** @type {Bag} */ o = {}) {
  const sg = Math.sign(d), n = Math.abs(d);
  let rt, i, k, lo, hi, tot;
  if (p.tab === "ms2") {  // jump straight to the nearest scan with data in the direction pressed
    let b = null, x = p.cur;
    for (let j = 0; j < n; j++) { const q = ms2Near(p, x, sg); if (!q) break; b = q; x = q.rt; }
    if (!b) { stepMsg(p, I18N.t(sg > 0 ? "ctl.lastScan" : "ctl.firstScan")); return false; }
    rt = b.rt; i = b.i; k = b.k; lo = rt - b.g / 2; hi = rt + b.g / 2; tot = b.s.x.length;
  } else {
    const a = p._a, ok = (/** @type {Bag} */ s) => E.files[s.k]?.kind !== "mrm";
    const cf = E.files[E.cur], k0 = cf && a.sr.some((/** @type {Bag} */ x) => x.k === cf.k && ok(x)) ? cf.k : p._sk != null && a.sr.some((/** @type {Bag} */ x) => x.k === p._sk && ok(x)) ? p._sk : nearestFile(p, p.cur);  // the side-selected file first, then the same one even if another gets higher
    const s = a.sr.find((/** @type {Bag} */ x) => x.k === k0 && ok(x)) || a.sr.find(ok) || a.sr[0]; if (!s || !s.x.length) return false;
    const yy = s.y || s.ys, i0 = nearIdx(s.x, p.cur); i = i0;
    for (let j = 0; j < n; j++) {
      let /** @type {number} */ t = i + sg;
      while (t >= 0 && t < s.x.length && !hasPoint(p, yy[t])) t += sg;  // empty scans (MS2 files have many) are skipped: the cursor jumps to the nearest scan with data
      if (t < 0 || t >= s.x.length) break;
      i = t;
    }
    if (i === i0) { stepMsg(p, I18N.t(sg > 0 ? "ctl.lastScan" : "ctl.firstScan")); return false; }
    rt = s.x[i]; k = s.k; tot = s.x.length;
    const dt = Math.abs(s.x[Math.min(i + 1, s.x.length - 1)] - s.x[Math.max(i - 1, 0)]) / 2 || scanStep(k);
    lo = rt - dt / 2; hi = rt + dt / 2;
  }
  const a = p._a; let full = false;
  p.cur = rt; if (p.sel && !o.keepSel) { p.sel = null; full = true; }
  if (p.zoom && (rt < p.zoom[0] || rt > p.zoom[1])) { const w = p.zoom[1] - p.zoom[0]; p.zoom = /** @type {[number, number]} */ (clampView(rt - w / 2, rt + w / 2, a.full[0], a.full[1])); full = true; }
  p._sk = k;
  if (!o.noLock) lockStart(p, k);
  if (full) draw(p); else { cursorLine(p); uiSave(); }
  pushLinked(p, lo, hi, k, true, { step: true, i, dir: sg });
  stepMsg(p, I18N.t("ms2.scanStep", { i: i + 1, tot, rt: rt.toFixed(2) }), true);
  return true;
}
/** @param {Pannello} p @param {string} t @param {boolean} [keep] @param {boolean} [notice] */
function stepMsg(p, t, keep, notice) { if (p.rd) { p.rd.textContent = t; p.rd.classList.toggle("show", !!notice); } if (keep) p._msg = t; }   // the line under the graph is gone: only the "nearest scan with data" notice of MS2 still shows
// legend INSIDE the graph (top right) for chromatograms, XIC, MRM; a spectrum's scan line is on the x-axis title row, its file legend inside
function placeLeg(/** @type {Pannello} */ p) {
  if (!p.cv || p.type === "map") return;
  if (p.type === "spec") {
    const right = p.el.clientWidth - p.cv.offsetLeft - p.cv.offsetWidth + M.r;  // flush with the end of the x axis
    p.leg.style.right = right + "px"; p.leg.style.top = p.cv.offsetTop + p.cv.offsetHeight - 17 + "px";
    p.leg.style.maxWidth = Math.max(0, (p.cv.offsetWidth - M.l - M.r) / 2 - 24) + "px";  // ends before the «m/z» title, which sits at the middle of the plot
  }
  const el = p.type === "spec" ? p.leg2 : p.leg;
  if (el && LEGENDE.place(p, el)) drawSoon(p);
  const lst = el && el.querySelector(".lgc.on") && el.querySelector(".lgl"); if (lst) LEGENDE.fit(p, el, /** @type {HTMLElement} */ (lst));      // the legend moved: an open list is fitted again to the room it now has
  const top = p.cv.offsetTop, hd = p.el.querySelector(".hd");      // the header can wrap after this draw (narrow screen): the canvas moves down, the legend follows (the next frame, and every later change of the header)
  if (!p._legChk) p._legChk = FRAME.next(() => { p._legChk = 0; if (p.cv && p.cv.offsetTop !== top) placeLeg(p); });
  if (hd && !p._legRo) { const stop = FRAME.ro(hd, () => { if (!p.el.isConnected) { stop(); p._legRo = null; } else if (p.cv.offsetTop !== p._legTop) placeLeg(p); }); p._legRo = stop; }
  p._legTop = top;
}
function rtLabel(/** @type {Pannello} */ p) {
  const rl = p.el.querySelector(".rtl");
  if (rl) { if (p.r0 == null || p.k != null && E.files[p.k]?.no_times) rl.textContent = ""; else { const m = (p.r0 + p.r1) / 2, wide = p.r1 - p.r0 > 1.6 * scanStep(p.k); const rt = wide ? `${p.r0.toFixed(2)}-${p.r1.toFixed(2)} min` : `${m.toFixed(2)} min`; rl.textContent = p.src != null && !p.link && p.type === "spec" ? I18N.t("panel.rt.held", { rt }) : rt; } }
}
// "zoom bar" in the top margin: where the visible window sits in the whole axis (its range in words in an overlay with role=img); "Whole view" button
/** the overlay of the zoom bar: carries the visible range for hover and assistive tech @param {Pannello} p @returns {HTMLElement} */
function zoomBar(p) {
  let z = /** @type {HTMLElement | null} */ (p.el.querySelector(":scope > .zbar"));
  if (!z) { z = document.createElement("span"); z.className = "zbar"; z.setAttribute("role", "img"); z.hidden = true; p.el.appendChild(z); }
  return z;
}
function afterDraw(/** @type {Pannello} */ p) {
  rtLabel(p);
  window.SPECROWS?.update(p);
  if (window.BANCO) BANCO.header(p);
  const z = !!(p._a && (p.zoom || p.zoomY));
  if (p.type !== "spec" && p.type !== "map" && p._rngOn != null && p._rngOn !== rngIsOn(p)) ctl(p);  // the «Range» button follows zooming too
  window.ZRESET?.sync(p, z);  // «Reset zoom» of the «Range» popover (zoom-reset.js)
  AZIONI.refresh({ view: p.type, p });  // the tool buttons follow p
  cursorLine(p, E.panels.includes(p));  // a drawing that ends after its panel closed never moves the cursor of the others
  placeLeg(p);
  { const hd = p.el.querySelector(".hd"); if (hd && hdOver(hd, hd.querySelector(".ctl"))) fitHdSoon(p); }  // the header changed: fit it again
  if (window.TDATI_P) TDATI_P.update(p);  // table of the data and description for screen readers (tdati.js)
  const zb = zoomBar(p);
  if (!(p._a && (p.zoom || p.zoomY)) || p._exp) { zb.hidden = true; return; }
  const a = p._a, g = p.cv.getContext("2d"), bw = 90, x = a.W - M.r - bw, y = 3, f0 = a.full[0], f1 = a.full[1], u = p.type === "spec" ? "m/z" : "RT";
  const txt = `${u} ${a.x0.toFixed(p.type === "spec" ? 1 : 2)}-${a.x1.toFixed(p.type === "spec" ? 1 : 2)}` + (p.type === "spec" ? "" : " min") + (a.map && p.zoomY ? ` · ${a.pda ? "λ" : "m/z"} ${a.y0.toFixed(0)}-${a.y1.toFixed(0)}${a.pda ? " nm" : ""}` : "");
  // the range in words is for screen readers and hover only: on screen the x axis already says it
  const lbl = I18N.t("ctl.zoomed", { range: txt });
  zb.hidden = false; zb.title = lbl; zb.setAttribute("aria-label", lbl);
  Object.assign(zb.style, { left: p.cv.offsetLeft + x + "px", top: p.cv.offsetTop + y + "px", width: bw + "px" });
  g.save(); g.fillStyle = "rgba(120,120,120,.25)"; g.fillRect(x, y, bw, 6);
  g.fillStyle = css("--accent"); const l = x + (a.x0 - f0) / (f1 - f0) * bw, r = x + (a.x1 - f0) / (f1 - f0) * bw; g.fillRect(l, y, Math.max(2, r - l), 6);
  g.restore();
}
// ---- «Correzione» (spectrum, map), «Sottrazione» (chromatograms): one button, one menu; o = { files, cur: "" | "f<k>" | "tract" | "snip", snip, dis: why off }
// o.grp: one labelled group per kind (file, background), each with its own state
const ICN = (/** @type {string} */ d) => `<svg width="18" height="18" viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${d}</svg>`;
/** @type {Record<string, string>} */
const CIC = { none: ICN('<circle cx="9" cy="9" r="6"/><path d="M4.8 13.2L13.2 4.8"/>'), blank: ICN('<path d="M4 2.5h5.5L12.5 5.5v10H4z"/><path d="M9.5 2.5v3h3"/><path d="M6.2 10.5h3.6" stroke-width="2"/>'),
  tract: ICN('<path d="M2 13c3 0 4-8 7-8s4 8 7 8"/><path d="M2 15.5h14" stroke-width="2.2"/><path d="M5 14v3M13 14v3"/>'), snip: ICN('<path d="M2 14c3 0 4-9 7-9s4 9 7 9"/><path d="M2 13c3-2 4-.5 7-.5s4-1.5 7 .5" stroke-dasharray="2 2"/>'),
  msub: ICN('<path d="M1.5 14c2.5 0 3.5-9 6-9s3.5 9 6 9"/><path d="M12 4h4.5" stroke-width="2"/>'),  // a peak and a «−»
  ssub: ICN('<path d="M1.5 16h11M3.5 16v-5M6.5 16V7M9.5 16v-3.5"/><path d="M11.5 4.5h5" stroke-width="2"/>') };  // a spectrum and a «−»: the idle button of spectrum and map («⊘» reads as forbidden)
function corrRows(/** @type {Pannello} */ p, /** @type {Bag} */ o) {  // the file entry has a chooser (default: the session reference, else the t0)
  const T0 = p.tab || E.tab, fileOpts = o.files.length > (o.min ?? 1) ? o.files : [], cfile = o.cur[0] === "f";
  const refK = /** @type {unknown} */ (S.ref.k) !== "auto" && fileOpts.some((/** @type {MzFile} */ x) => x.k === /** @type {unknown} */ (S.ref.k)) ? S.ref.k : (SUBREF.autoFile(T0) || {}).k;  // default file: the reference of the session
  const subK = cfile ? +o.cur.slice(1) : fileOpts.some((/** @type {MzFile} */ x) => x.k === refK) ? refK : fileOpts.length ? fileOpts[0].k : null, subF = subK != null ? E.files[subK] : null;
  // [value, icon, label, subtitle, short label, tooltip]
  const items = [["", "none", I18N.t("corr.none"), "", "", I18N.t("corr.none.desc")],
    [subF ? "f" + subF.k : "", "blank", subF ? I18N.t("corr.file", { label: subF.label }) : I18N.t("corr.fileNone"), subF ? "" : I18N.t("corr.fileNone.desc"), subF ? I18N.t("corr.file.short", { label: subF.label }) : "", subF ? o.fileDesc || I18N.t("corr.file.desc") : ""],
    ["tract", "tract", I18N.t("corr.tract"), o.tractDesc || I18N.t("corr.tract.desc")],
    ...FONDOP.item(o), ...FONDOPOLY.item(o),
    ...(o.snip ? [["snip", "snip", I18N.t("corr.snip"), o.snipDesc || I18N.t("corr.snip.desc")]] : [])].filter(i => (!o.parts || i[1] === "none" || o.parts.includes(i[1])) && (i[1] !== "blank" || subF));  // no second file: «Subtract file» cannot act, so it is not shown
  const now = items.find(i => i[1] === "blank" ? cfile : i[0] === o.cur && i[1] !== "none") || items[0];
  const sel = subF ? `<select class="corrsel" data-o="corrf" aria-label="${EH(I18N.t("corr.file.pick"))}" title="${EH(fileOpts.find((/** @type {MzFile} */ x) => x.k === subK)?.label || I18N.t("corr.file.pick"))}">${fileOpts.map((/** @type {MzFile} */ x) => `<option value="${x.k}"${x.k === subK ? " selected" : ""}>${EH(x.label)}</option>`).join("")}</select>` : "";
  const CK = '<span class="corrck" aria-hidden="true">&#10003;</span>';  // hidden, not removed: the rows stay aligned
  const btn = (/** @type {string[]} */ i, /** @type {string} */ inner) => `<button type="button" class="corri${i === now ? " on" : ""}" aria-pressed="${i === now}" data-c="${EH(i[0])}"${i[0] === "" && i[1] === "blank" ? ` disabled title="${EH(I18N.t("corr.fileNone.desc"))}"` : i[5] ? ` title="${EH(i[5])}"` : ""}${i[1] === "blank" && subF ? ` aria-label="${EH(I18N.t("corr.file", { label: subF.label }))}"` : ""}>${CIC[i[1]]}${inner}</button>`;
  const row = (/** @type {string[]} */ i) => i[1] === "blank" && subF ? `<span class="corrrow${i === now ? " on" : ""}">${btn(i, `<span><b>${EH(I18N.t("corr.file.lab"))}</b></span>`)}${sel}${CK}</span>`  // fixed label · chooser · tick
    : btn(i, `<span><b>${EH(i[2])}</b>${i[3] ? `<span class="sm muted">${EH(i[3])}</span>` : ""}</span>${i === now ? CK : '<span class="corrck" aria-hidden="true"></span>'}`);
  return { now, on: now !== items[0], file: !!subF, rows: items.map(row).join("") };
}
function corrWidget(/** @type {Pannello} */ p, /** @type {Bag} */ o) {
  const g = /** @type {Bag[]} */ (o.grp || [o]).map(q => corrRows(p, q)), on = g.filter(x => x.on), ttl = o.title || I18N.t("corr.button.title"), tip = ttl + (on.length ? ": " + on.map(x => x.now[4] || x.now[2]).join(" · ") : "");
  const body = o.grp ? g.map((x, i) => o.grp[i].parts?.join() === "blank" && !x.file ? "" : `<fieldset class="corrg" data-g="${i}"${o.grp[i].dis ? ` disabled title="${o.grp[i].dis}"` : ""}><legend>${EH(o.grp[i].head)}</legend>${x.rows}</fieldset>`).join("") : g[0].rows;
  return `<span class="corrw"><button type="button" data-o="corr" class="corrb${on.length ? " on" : ""}" aria-haspopup="true" aria-expanded="false"${o.dis ? ` disabled title="${o.dis}"` : ` title="${EH(tip)}"`} aria-label="${EH(tip)}">${on.length === 1 ? CIC[on[0].now[1]] : CIC[o.idle || "none"]}<span aria-hidden="true">&#9662;</span></button>
    <span class="corrm" role="group" aria-label="${EH(ttl)}" hidden>${body}</span></span>`;
}
function corrWire(/** @type {HTMLElement & { disabled: boolean }} */ x, /** @type {(v: string, g?: string) => void} */ pick) {  // pick("" | "f<k>" | "tract" | "snip", group of «Sottrazione»)
  const m = /** @type {HTMLElement} */ (/** @type {ParentNode} */ (x.parentNode).querySelector(".corrm")), items = () => [...m.querySelectorAll("button:not(:disabled),select")];
  let tip0 = /** @type {string | null} */ (null);
  const shut = (/** @type {boolean} */ back) => { m.hidden = true; if (tip0 != null) x.setAttribute("title", tip0); x.setAttribute("aria-expanded", "false"); if (back) x.focus(); };
  x.onclick = () => { m.hidden = !m.hidden; x.setAttribute("aria-expanded", String(!m.hidden)); if (!m.hidden) { tip0 = x.getAttribute("title"); x.removeAttribute("title"); } else if (tip0 != null) x.setAttribute("title", tip0);  // the tooltip would cover the first entry of the open menu
   if (!m.hidden) { PLACE.fit(m, 8); (m.querySelector(".corri.on:not(:disabled)") || items()[0] || m).focus(); } };  // kept in the page (clientWidth: an iPad zooms innerWidth out)
  x.onkeydown = (/** @type {KeyboardEvent} */ e) => { if ((e.key === "ArrowDown" || e.key === "ArrowUp") && m.hidden && !x.disabled) { e.preventDefault(); x.click(); } };
  m.querySelectorAll("[data-c]").forEach((/** @type {HTMLElement} */ b) => b.onclick = () => { shut(false); pick(/** @type {string} */ (b.dataset.c), /** @type {HTMLElement} */ (b.closest("[data-g]"))?.dataset.g); });
  const cf = m.querySelector('[data-o="corrf"]'); if (cf) cf.onchange = () => { shut(false); pick("f" + cf.value); };
  m.onkeydown = (/** @type {KeyboardEvent} */ e) => {  // arrows move between the entries, Enter activates (native), Esc closes and gives the focus back
    if (e.key === "Escape") { e.stopPropagation(); shut(true); return; }
    if ((e.key !== "ArrowDown" && e.key !== "ArrowUp") || /** @type {Element} */ (e.target).tagName === "SELECT") return;
    e.preventDefault(); const l = items(), i = l.indexOf(document.activeElement); if (l.length) l[(i + (e.key === "ArrowDown" ? 1 : l.length - 1)) % l.length].focus();
  };
}
  // «Corrections»: ONE icon opens the .corrbar popover with what is active (reference, factor, background, notes); a dot marks an active one
CIC.sub = ICN('<path d="M8.5 4.5h7M8.5 9h7M8.5 13.5h7"/><path d="M2 4.5l1.3 1.3L5.6 3.5M2 9l1.3 1.3L5.6 8M2 13.5l1.3 1.3 2.3-2.3"/>');  // a checklist: the summary of what is applied («⊖» reads as remove)
function corrActive(/** @type {Pannello} */ p) {
  if (p.corrbar && p.corrbar.querySelector(".subchip,.ibk")) return true;
  if (p.type === "spec") return p.bg === "w" || (p.bg !== "x" && p.bg !== "" && p.bg != null);
  if (p.type === "map") return !!(window.MAPPA && MAPPA.corrState(p).now);
  return (p.bk !== "" && p.bk != null) || !!(p.fondo && p.fondo.mode && p.fondo.mode !== "none");
}
function corrInfo(/** @type {Pannello} */ p) {
  const on = corrActive(p), ttl = I18N.t(on ? "corr.info.titleOn" : "corr.info.title");
  return `<span class="corrw ciw"><button type="button" data-o="cinfo" class="ci${on ? " act" : ""}" aria-haspopup="dialog" aria-expanded="${p.corrbar?.hidden === false}" title="${EH(ttl)}" aria-label="${EH(ttl)}">${CIC.sub}<i class="cidot" aria-hidden="true"${on ? "" : " hidden"}></i></button></span>`;
}
function corrInfoSync(/** @type {Pannello} */ p) {
  const b = p.el && p.el.querySelector('[data-o="cinfo"]'); if (!b) return;
  const on = corrActive(p), ttl = I18N.t(on ? "corr.info.titleOn" : "corr.info.title");
  b.classList.toggle("act", on); b.title = ttl; b.setAttribute("aria-label", ttl); const d = b.querySelector(".cidot"); if (d) d.hidden = !on;
}
function corrInfoWire(/** @type {Pannello} */ p, /** @type {HTMLElement} */ b) {
  const m = p.corrbar; if (!m) return;
  const shut = (/** @type {boolean} */ back) => { m.hidden = true; const x = p.el.querySelector('[data-o="cinfo"]'); if (x) x.setAttribute("aria-expanded", "false"); if (back && x) x.focus(); };
  b.onclick = (/** @type {MouseEvent} */ e) => {
    e.stopPropagation();
    if (!m.hidden) { shut(false); return; }
    if (!m.children.length) { const n = document.createElement("span"); n.className = "sm"; n.textContent = I18N.t("corr.info.none"); m.replaceChildren(n); }
    m.hidden = false; b.setAttribute("aria-expanded", "true");
    const pr = p.el.getBoundingClientRect(), hm = b.closest(".hmore"), br = (hm || b).getBoundingClientRect();  // in the «⋯» menu of a narrow panel the summary opens under that menu, not over it
    m.style.top = Math.round(br.bottom - pr.top + 4) + "px"; m.style.left = hm ? "8px" : Math.max(8, Math.min(Math.round(br.left - pr.left), pr.width - m.offsetWidth - 8)) + "px";
    (m.querySelector("button,input,select") || m).focus();
  };
  if (p._cinfoMo) return;      // once for each panel: the button is new at each redraw of the header, the box is not. Not a signal joined from two: WebKit then keeps the closed panel for good (compat-safari.md)
  const sig = { signal: p._ac.signal };
  document.addEventListener("pointerdown", e => { const t = /** @type {HTMLElement} */ (e.target); if (!m.hidden && p.el.isConnected && !t.closest(".corrbar,#subpop,#ctx") && !t.closest('[data-o="cinfo"]')) shut(false); }, { capture: true, ...sig });
  document.addEventListener("keydown", e => { if (e.key === "Escape" && !m.hidden && p.el.isConnected && !document.querySelector("#subpop:not([hidden])")) { e.stopPropagation(); shut(true); } }, { capture: true, ...sig });
  p._cinfoMo = new MutationObserver(() => corrInfoSync(p)); p._cinfoMo.observe(m, { childList: true, subtree: true });
}
/** MS2 scans of file x whose precursor is v (the 0.6 Da window of the unit-resolution experiments). */
const ms2Scans = (/** @type {MzFile} */ x, /** @type {number} */ v) => (x.ms2_exps || []).filter((/** @type {Bag} */ e) => e.prec != null && Math.abs(e.prec - v) < 0.6).reduce((/** @type {number} */ t, /** @type {Bag} */ e) => t + e.n, 0);
function dlMenu(/** @type {Pannello} */ p, /** @type {MouseEvent} */ e) {
  e.stopPropagation();  // else the click reaches the document and closes the menu at once
  menu(e, [
    { label: I18N.t("panel.dl.png"), icon: IC_DL, fn: async () => {
      let cvs, name, metadata;
      const previous = p._a;
      let strip; try { strip = await imageStrip(); } catch (error) { return info(error instanceof Error ? error.message : I18N.t("figure.error")); }
      p._exp = true; EXPORTING = true; paintFiles();  // light palette for the image, whatever the theme
      try {
        // draw() also resolves on cancellation. Only a fresh, completed spectrum owns the pixels.
        const drawing = draw(p), token = p._tok;
        await drawing;
        if (p.type === "spec" && !p.uv) {
          const selection = p._a?.figureSelection;
          if (!p.el.isConnected || p._a === previous || !selection || p._tok !== token ||
              p._a.figureToken !== token || Object.keys(selection).some(k => selection[k] !== p[k]))
            return info(I18N.t("panel.dl.nodata"));
        }
        cvs = whiteCanvas(p.cv, strip(p, p.cv.clientWidth));
        name = plotName(p) + ".png";
        metadata = plotMeta(p);
      } finally { p._exp = false; EXPORTING = false; paintFiles(); draw(p); }
      cvs.toBlob(async b => {
        if (!b) return info(I18N.t("panel.dl.nodata"));
        let out = b; try { const M = await import("./png-meta.js"); out = await M.pngWithMeta(b, [...metadata, ...M.softwareFields()]); } catch (e) { }
        saveBlob(out, name);
      });
    }},
    ...((p.type === "chrom" ? p._a?.chromFigure?.() : p.type === "spec" && !p.uv && !p.iso?.only && p._a?.data?.length && p._spectrumList?.mode !== "list") ? [{
      label: I18N.t("figure.title"), icon: IC_DL, fn: async () => {
        const axes = p._a, dark = isDark();          // drawn once more in the palette of the saved images: the ink of a dark page is lost on paper
        try {
          const M = await window.sayLoading(p.type === "chrom" ? import("./figure-chrom.js") : import("./figure-preview.js"));
          if (!p.el.isConnected || p._a !== axes) return info(I18N.t("panel.dl.nodata"));
          if (dark) { EXPORTING = true; paintFiles(); await draw(p); }          // not p._exp: the vector layer declines it
          if ("openChromFigure" in M) return M.openChromFigure(p, p._a, saveBlob);
          if (p.type !== "spec" || !p._a?.data?.length) return info(I18N.t("panel.dl.nodata"));
          M.openSpectrumFigure(p, saveBlob, scanStep(p.k));
        } catch (error) { info(error instanceof Error ? error.message : I18N.t("figure.error")); }
        finally { if (dark) { EXPORTING = false; paintFiles(); draw(p); } }
      }
    }] : []),
    ...(p.type === "map" ? [] : [{ label: I18N.t("panel.dl.excel"), icon: IC_DL, fn: () => {
      const t = plotSheets(p); if (t) dlx(plotName(p) + ".xlsx", t, { p, table: "plot" }); else info(I18N.t("panel.dl.nodata"));
    }}]),
    ...(p.type === "map" ? [] : [{ label: I18N.t("panel.dl.csv"), icon: IC_DL, fn: () => {
      const t = plotSheets(p); if (t) dlc(plotName(p) + ".xlsx", t, { p, table: "plot" }); else info(I18N.t("panel.dl.nodata"));
    }}]),
    ...(p.type === "spec" ? [...(window.TABPICCHI && !p.uv ? [TABPICCHI.item(p, IC_DL)] : []), ...AZIONI.downloads({ view: "spec", p, a: p._a })] : []),
    ...(window.BANCO && BANCO.on() ? [{ label: I18N.t("panel.dl.copyPng"), fn: () => BANCO.copyPng(p) }, ...(p.type === "map" ? [] : [{ label: I18N.t("panel.dl.copyData"), fn: () => BANCO.copyText(p) }])] : [])
  ]);
}
function ctl(/** @type {Pannello} */ p) {
  if (FRAME.held(p.el.querySelector(".ctl"), () => { if (p.el.isConnected) ctl(p); })) return;
  hdRestore(p);
  const c = p.el.querySelector(".ctl"), back = FRAME.focus(c), t = p.el.querySelector(".ttl"), wl = p.type === "chrom" ? wlCtl(p) : "";
  const full = ptitleP(p); t.textContent = full;  // titoli.js: the title says what the panel shows
  t.dataset.tip = t.dataset.tip || t.title; t.title = full ? full + "\n" + t.dataset.tip : t.dataset.tip;  // a title cut by its ellipsis stays readable whole in the tooltip
  if (window.SPECBAR && p.type === "spec") SPECBAR.title(p, t);
  t.style.display = p.type === "chrom" && p.title === PT.chrom ? "none" : "";  // the menu of the kind (TIC / BPC / PDA) is the title
  if (p.type === "spec" && p.link && (!E.panels.some((/** @type {Pannello} */ q) => q.id === p.link) || E.panels.some((/** @type {Pannello} */ q) => q !== p && q.type === "spec" && q.link === p.link && q.id > p.id))) { p.src = p.src || p.link; p.link = null; }   // only the newest spectrum of a chromatogram is live; a link to a closed chromatogram is dropped
  const T0 = p.tab || E.tab, prodTab = T0 === "ms2", ms2c = ms2Chrom(p), mrmP = p.type === "mrm";
  if (ms2c) { p.kind = "tic"; p.mz0 = p.mz1 = null; p.bk = ""; p.fondo = { mode: "none", w: p.fondo.w, ib: null }; p.log = false; }  // precursor chromatogram: only the MS2 scans of the precursor
  if (mrmP) p.bk = "";
  if (p.type === "spec" && prodTab && !p.filt) p.level = lvN(p.k);
  const NOMS2 = I18N.t("ctl.noMs2"), NOMRM = I18N.t("ctl.noMrm");
  const off = (/** @type {boolean} */ on, /** @type {string} */ why) => on ? ` disabled title="${why}"` : "";
  const chk = (/** @type {string} */ k, /** @type {string} */ lab, /** @type {boolean} */ dis, /** @type {string} */ why, /** @type {string} */ tip) => `<label class="muted${dis ? " dis" : ""}"${dis ? ` title="${why}"` : tip ? ` title="${tip}"` : ""}><input type="checkbox" data-o="${k}" ${p[k] ? "checked" : ""}${dis ? " disabled" : ""}> ${lab}</label>`;
  const ONEF = tabFiles(p.tab || E.tab).length <= 1;
  const view = `<select data-o="mode" aria-label="${I18N.t("ctl.mode.aria")}"${(p.type === "chrom" || (p.type === "xic" && p.traces.length <= 1)) && ONEF ? " hidden disabled" : ""} title="${I18N.t("ctl.mode.title")}"><option value="ovl" ${p.mode !== "stk" && p.mode !== "cas" ? "selected" : ""}>${I18N.t("ctl.mode.ovl")}</option><option value="stk" ${p.mode === "stk" ? "selected" : ""}>${I18N.t("ctl.mode.stk")}</option><option value="cas" ${p.mode === "cas" ? "selected" : ""}>${I18N.t("ctl.mode.cas")}</option></select>`;
  // low resolution: the gradient delay and the PDA alignment are in this popover (in high resolution: the display options)
  const num = (/** @type {number | string} */ k, /** @type {number | string} */ v, /** @type {number | string} */ lo, /** @type {number | string} */ hi, /** @type {number | string} */ st, vu = false) => `<input data-o="${k}" class="mzf" data-num="${lo}:${hi}${vu ? " v" : ""}" value="${v ?? ""}" style="width:5em">`;
  const lrExtra = window.BANCO && BANCO.on() ? "" :
    (p.overlay === "grad" ? `<label class="muted" title="${I18N.t("disp.gdelay.title")}">${I18N.t("disp.gdelay", { input: num("gdelay", p.gdelay || 0, 0, 10, 0.1) })}</label>` : "") +
    (window.DISP && DISP.pdaHere(p) ? `<label class="muted" title="${I18N.t("disp.pdaDelay.title")}">${I18N.t("disp.pdaDelay", { input: num("pdadelay", DISP.pdaDelayValue(p), -2, 2, 0.01, true) })}</label>${chk("pdaAlign", I18N.t("disp.pdaAlign"), false, "", I18N.t("disp.pdaAlign.title"))}` : "");
  const T = p.tab || E.tab, TF = tabFiles(T), sfl = scanFiles(TF), mlo = minOf(sfl.map((/** @type {MzFile} */ x) => x.mz_min ?? Infinity)), mhi = maxOf(sfl.map((/** @type {MzFile} */ x) => x.mz_max ?? -Infinity));
  const mzbar = `<label class="muted" title="${I18N.t("ctl.mz.title")}"><i>m/z</i> ${I18N.t("ctl.range.from")} <input data-o="mz0" class="mzf" aria-label="m/z ${I18N.t("ctl.range.from")}" inputmode="decimal" autocomplete="off"${ms2c ? " disabled" : ""} value="${p.mz0 != null ? fmz(p.mz0) : ""}" placeholder="${isFinite(mlo) ? mlo.toFixed(mzd(p)) : ""}"> ${I18N.t("ctl.range.to")} <input data-o="mz1" class="mzf" aria-label="m/z ${I18N.t("ctl.range.to")}" inputmode="decimal" autocomplete="off"${ms2c ? " disabled" : ""} value="${p.mz1 != null ? fmz(p.mz1) : ""}" placeholder="${isFinite(mhi) ? mhi.toFixed(mzd(p)) : ""}"></label>`;
  const rtbar = p.type === "map" ? "" : `<label class="muted" title="${I18N.t("ctl.rt.title")}"><i>RT</i> ${I18N.t("ctl.range.from")} <input data-o="rt0" class="mzf" aria-label="RT ${I18N.t("ctl.range.from")}" inputmode="decimal" autocomplete="off" value="${p.zoom ? fmt2(p.zoom[0]) : ""}" placeholder="${I18N.t("ctl.rt.min")}"> ${I18N.t("ctl.range.to")} <input data-o="rt1" class="mzf" aria-label="RT ${I18N.t("ctl.range.to")}" inputmode="decimal" autocomplete="off" value="${p.zoom ? fmt2(p.zoom[1]) : ""}" placeholder="${I18N.t("ctl.rt.max")}"> min</label>`;
  const hasScan = sfl.length > 0, ms2s = TF.filter((/** @type {MzFile} */ x) => x.kind === "ms2"), UF = shownFor(p), hasPda = (p.kind === "pda" || !UF.length ? TF : UF).some((/** @type {MzFile} */ x) => x.pda);   // detectors of the files this panel shows (never of a hidden one: the panel would open empty); the one it plots now stays
  const firstPress = { done: false }, anKinds = [...new Map(TF.flatMap((/** @type {MzFile} */ x) => x.analog || []).map((/** @type {Bag} */ a) => [a.kind === "pressure" && !firstPress.done && (firstPress.done = true) ? "press" : "an:" + a.id, a])).entries()].filter(([v, a]) => v === p.kind || !UF.length || UF.some((/** @type {MzFile} */ x) => (x.analog || []).some((/** @type {Bag} */ b) => v === "press" ? b.kind === "pressure" : b.id === a.id)));  // [value, trace] of the analog traces of the files of the tab
  if (p.type === "chrom" && ((!hasScan && p.kind === "bpc") || (!hasPda && p.kind === "pda") || (isAnalog(p.kind) && p.kind !== "reg" && !anKinds.some(([v]) => v === p.kind)) || (p.kind === "reg" && !(window.REGISTRO && REGISTRO.has(TF) !== false)))) p.kind = T === "trace" ? ESP.segnale(UF[0] || TF[0]) : "tic";  // options that make no sense for these files are switched off
  const precs = [...new Set(ms2s.flatMap((/** @type {MzFile} */ x) => x.precursors))].sort((a, b) => a - b);
  const precSel = precs.length && p.kind !== "pda" ? `<select data-o="prec" style="flex:none;min-width:7em" title="${I18N.t("ctl.prec.title")}" aria-label="${I18N.t("ctl.prec.title")}"><option value="">${I18N.t("ctl.prec.all")}</option>${precs.map(v => `<option value="${v}" ${String(p.prec) === String(v) ? "selected" : ""}>${v}</option>`).join("")}</select>` : "";
    const blanks = TF.filter((/** @type {MzFile} */ x) => x.kind !== "mrm" || p.type === "mrm"), bkOn = p.bk !== "" && p.bk != null && E.files[+p.bk];
  const bkList = blanks.concat(bkOn && !blanks.includes(E.files[+p.bk]) ? [E.files[+p.bk]] : []);  // an old notebook may point to a file that is not marked as blank: keep it
  const fo0 = p.fondo || { mode: "none", w: 1 }, fm = fo0.mode, fval = FONDOP.is(fo0) ? "flat" : FONDOPOLY.has(fm) ? fm : fm === "tract" || p._pickIbk ? "tract" : fm === "auto" ? "snip" : "";
  const corr = corrWidget(p, { grp: [{ files: bkList, cur: bkOn ? "f" + p.bk : "", parts: ["blank"], head: I18N.t("corr.from.file"), dis: mrmP ? NOMRM : "" },
    { files: [], cur: fval, snip: true, parts: ["tract", "flat", "poly", "arpls", "snip"], head: I18N.t("corr.from.bg") }], title: I18N.t("corr.sub.title"), idle: "msub", dis: ms2c ? NOMS2 : "" })
    + corrInfo(p)
    + `${fm === "auto" ? `<label class="muted" title="${I18N.t("corr.snipw.title")}">&le;<input data-o="snipw" data-num="0.2:" value="${fo0.w}" style="width:50px"> min</label>` : ""}`;
  const fc = { n: TF.filter((/** @type {MzFile} */ f) => f.vis).length, tot: TF.length }, fsel = `<button data-o="fpop" class="fcount"${ONEF ? " disabled" : ""} title="${I18N.t("ctl.files.title")}" aria-label="${I18N.t("ctl.files.aria", fc)}">${I18N.t("ctl.files", fc)}</button>`;
  // «Range»: m/z, RT (and an MS2 precursor) in a popover after its button; the button is accented when one is set, «×» clears them
  const rngOn = p._rngOn = rngIsOn(p);
  const parBox = (/** @type {string} */ inner) => `<span class="cpar"><button class="bt rngb${rngOn ? " on" : ""}" type="button" data-a="cpar" aria-expanded="${!!p._parOpen}" title="${I18N.t("ctl.range.title")}" aria-description="${I18N.t("ctl.range.note")}" aria-label="${I18N.t("ctl.range")}${rngOn ? " (" + I18N.t("ctl.range.set") + ")" : ""}">${IC_RANGE}<span>${I18N.t("ctl.range")}</span></button><span class="sp-pop cpop" ${p._parOpen ? "" : "hidden"}>${inner}${window.ZRESET?.btn(p) ?? ""}</span>${rngOn ? `<button class="bt rngx" type="button" data-a="rngx" title="${I18N.t("ctl.range.clear")}" aria-label="${I18N.t("ctl.range.clear")}">&times;</button>` : ""}</span>`;
  const uvCx = { hasScan: false, hasPda, an: anKinds, reg: false }, uvAny = hasPda || anKinds.length > 0;
  const kindSel = ms2c && uvAny ? CANALI.html(p, { ...uvCx, ms2: true }) : ms2c ? `<select disabled title="${NOMS2}"><option>${I18N.t("ctl.ms2scans")}</option></select>` : null;
  const trSel = ms2c && (p._trs || []).length ? `<select data-o="tr" title="${I18N.t("ctl.ms2tr.title")}" aria-label="${I18N.t("ctl.ms2tr.title")}"><option value="" ${!p.tr ? "selected" : ""}>${I18N.t("ctl.ms2tr.none")}</option><option value="__all" ${p.tr === "__all" ? "selected" : ""}>${I18N.t("ctl.ms2tr.all")}</option>${ms2trOptions(p)}</select>${SIMUI.ms2Key(p, MS2TR_MAX)}` : "";
  const canBtn = p.type === "chrom" ? "" : window.CANALI?.html(p, mrmP && uvAny ? uvCx : undefined) ?? "";
  if (p.type === "chrom") c.innerHTML = `${kindSel || `${CANALI.html(p, { hasScan, hasPda, an: anKinds, reg: !!(window.REGISTRO && REGISTRO.has(TF)), events: window.REGISTRO ? REGISTRO.eventCount(TF) : 0, regTemps: window.REGISTRO && REGISTRO.has(TF) ? REGISTRO.temps(TF) : [] })}${p.kind === "reg" && window.REGISTRO ? REGISTRO.picker(p, TF) : ""}`}${trSel}${view}${corr}<span class="ibkslot"></span>${parBox(`${p.kind === "pda" ? wl : isAnalog(p.kind) ? "" : precSel + (hasScan ? mzbar : "")}${rtbar}${p.type === "chrom" && p.tab === "full" && E.files.some((/** @type {MzFile} */ x) => x.ms2_events) ? chk("ms2tri", I18N.t("ctl.ms2tri"), false, "", I18N.t("ctl.ms2tri.title")) : ""}${lrExtra}`)}`;
  if (p.type === "xic") {
    p._xt = Math.min(p._xt || 0, Math.max(0, p.traces.length - 1));
    const xt = p.traces[p._xt], xw1 = xt ? (xt.w ?? p.tol) : 0;
    const xsel = p.traces.length > 1 ? `<select data-o="xt" title="${I18N.t("ctl.xt.title")}" aria-label="${I18N.t("ctl.xt.title")}">${p.traces.map((/** @type {Traccia} */ t, /** @type {number} */ i) => `<option value="${i}" ${i === p._xt ? "selected" : ""}>XIC ${i + 1}</option>`).join("")}</select>` : "";
    const hrX = !!(window.HR && HR.xicFiles(p.tab).some((/** @type {MzFile} */ x) => HR.isHr(x, x.lv)));  // high resolution: only the label, m/z and interval are in «Display options» of this chromatogram
    const xr = xt && hrX && p.traces.length > 1 ? `<b class="xlab" title="${EH(I18N.t("ctl.xlab.title"))}"><i>m/z</i> ${(+xt.mz).toFixed(HR.dec(HR.xicFiles(p.tab), 1))}</b>` : "", xe = (/** @type {string} */ o, /** @type {string} */ v, /** @type {string} */ a) => `<input data-o="${o}" class="mzf" inputmode="decimal" autocomplete="off" aria-label="${a}" value="${v}">`;
    const xin = xt && !hrX ? `<label class="muted" title="${I18N.t("ctl.xr.title")}"><i>m/z</i> ${I18N.t("ctl.range.from")} ${xe("xlo", fmz(xt.mz - xw1), I18N.t("ctl.xr.xlo"))} ${I18N.t("ctl.range.to")} ${xe("xhi", fmz(xt.mz + xw1), I18N.t("ctl.xr.xhi"))}</label>` : "";  // low resolution: the extracted window lives in «Range»
    c.innerHTML = `${xsel}${xr}${fsel}${view}${corr}${parBox(xin + rtbar + lrExtra)}${p.traces.length > 1 ? `<button data-o="split" title="${I18N.t("ctl.split.title")}">${I18N.t("ctl.split")}</button>` : ""}`;
  }
  if (p.type === "mrm") c.innerHTML = `${canBtn}${view}${corr}${parBox(rtbar + lrExtra)}`;      // the transitions list is the one control for what is shown (no second dropdown, no files counter)
  if (p.type === "map") {
    const sf = TF, opt = (/** @type {number | string} */ v, /** @type {number | string} */ cur, /** @type {number | string} */ lab) => `<option value="${v}" ${String(cur) === String(v) ? "selected" : ""}>${EH(lab)}</option>`;
    const G = (/** @type {string} */ lab, /** @type {string} */ inner) => `<span class="mzg" role="group" aria-label="${lab}">${inner}</span>`, fol = follow(p.tab || E.tab), lvf = (E.files[fol ? E.cur : p.k] || {}).lv || 1;
    const cur = E.files[fol ? E.cur : p.k] || {}, mc = MAPPA.corrState(p), others = sf.filter((/** @type {MzFile} */ x) => x.k !== cur.k), isF = mc.now[0] === "f";  // a file minus itself is not offered
    const mCorr = corrWidget(p, { files: others, min: 0, cur: mc.now === "auto" ? "snip" : mc.now, snip: true, dis: "", tractDesc: I18N.t("corr.tract.mapdesc"), snipDesc: I18N.t("corr.auto.mapdesc"), fileDesc: I18N.t("corr.file.mapdesc"), idle: "ssub" });
    const /** @type {string[]} */ mChips = [];  // next to «Options»: the correction and what is not at its default value
    if (isF) mChips.push(I18N.t("corr.file.short", { label: (E.files[+mc.now.slice(1)] || {}).label || "" })); else if (mc.now === "tract") mChips.push(I18N.t("corr.tract")); else if (mc.now === "auto") mChips.push(I18N.t("corr.snip"));
    mChips.push(...MAPPA.optChips(p));
    const mPar = (/** @type {string} */ inner) => `<span class="cpar"><button class="bt cparl" type="button" data-a="cpar" aria-expanded="${!!p._parOpen}" title="${I18N.t("ctl.cpar.titleMap")}" aria-label="${I18N.t("ctl.cpar.map")}">${I18N.t("ctl.cpar.map.lab")} &#9662;</button>${mChips.map(t => `<button class="chip" type="button" data-a="cparchip" title="${I18N.t("ctl.cpar.titleMap")}">${EH(t)}</button>`).join("")}<span class="sp-pop cpop" ${p._parOpen ? "" : "hidden"}>${inner}</span></span>`;
    const kindSel = cur.kind === "trace" ? `<span class="muted mzlv" title="${I18N.t("ctl.kind.pda.title")}">${I18N.t("ctl.kind.pda")}</span>` : cur.pda && pdaMapOk(cur) ? `<select data-o="mapKind" class="mzlv" title="${I18N.t("ctl.kind.pda.title")}" aria-label="${I18N.t("ctl.kind.pda.title")}"><option value="ms"${p.mapKind !== "pda" ? " selected" : ""}>MS</option><option value="pda"${p.mapKind === "pda" ? " selected" : ""}>${I18N.t("ctl.kind.pda")}</option></select>` : `<span class="muted mzlv" title="${I18N.t("ctl.map.level.title")}">MS<sup>${lvf}</sup></span>`;
    c.innerHTML = G(I18N.t("ctl.map.grp.file"), (sf.length < 2 ? "" : `<span class="mzfs">${mapNav(p, sf, fol, isF ? +mc.now.slice(1) : null, -1)}<select data-o="k" aria-label="${I18N.t("ctl.map.file")}" title="${fol ? I18N.t("ctl.map.follow") : I18N.t("ctl.map.file")}">${sf.map((/** @type {MzFile} */ x) => opt(x.k, fol ? E.cur : p.k, x.label)).join("")}</select>${mapNav(p, sf, fol, isF ? +mc.now.slice(1) : null, 1)}</span>`) + kindSel) + mCorr + corrInfo(p) +
      mPar(`<label class="muted" title="${isF ? "" : I18N.t("ctl.map.norm.need") + " "}${I18N.t("ctl.map.norm.title")}">${I18N.t("ctl.map.norm.lab")} <select data-o="norm"${isF ? "" : " disabled"}>${opt("abs", p.norm, I18N.t("ctl.map.norm.abs"))}${opt("max", p.norm, I18N.t("ctl.map.norm.max"))}${opt("tic", p.norm, I18N.t("ctl.map.norm.tic"))}${p.mapKind === "pda" ? opt("fit", p.norm, I18N.t("ctl.map.norm.fit")) : ""}</select></label>${p.mapKind === "pda" && window.MAPDAD ? MAPDAD.controls(p, num, opt, isF) : ""}<span data-mzslot="diff"></span>` +
        `<span data-mzslot="feat"></span><details class="mzcol"${p._colOpen ? " open" : ""}><summary>${I18N.t("ctl.map.colors")}</summary><label class="muted" title="${I18N.t("ctl.map.scale.title")}">${I18N.t("ctl.map.scale.lab")} <select data-o="scale">${opt("lin", p.scale, I18N.t("ctl.map.scale.lin"))}${opt("sqrt", p.scale, I18N.t("ctl.map.scale.sqrt"))}${opt("log", p.scale, I18N.t("ctl.map.scale.log"))}${opt("gamma", p.scale, I18N.t("ctl.map.scale.gamma"))}</select></label>` +
        `${p.scale === "gamma" ? `<label class="muted">${I18N.t("ctl.map.gamma")} <input data-o="gamma" class="mzf" data-num="0.1:3" value="${p.gamma || 0.6}" style="width:5em"></label>` : ""}<span data-mzslot="col"></span></details>`);
  }
  if (p.type === "spec" && !p.uv) {  // a UV spectrum (uv-spettro.js) has no file, level or background menus
    const f = TF, hasMs2 = f.some((/** @type {MzFile} */ x) => x.ms2), sref0 = window.SUBREF ? SUBREF.eff(p) : null;  // the «fondo» menu starts from the reference of the session
    const fol = follow(T0);
    const msn = lvN(p.k);
    // product ions: only the files that hold scans of the chosen precursor, and the precursors of the active file with their scan count
    const hasPrec = p.level > 1 && p.prec != null && /** @type {unknown} */ (p.prec) !== "", fl = prodTab ? f.filter((/** @type {MzFile} */ x) => hasPrec ? ms2Scans(x, Number(p.prec)) : (x.ms2_exps || []).length) : f;
    if (prodTab || p.level > 1) p.all = false;
    if (prodTab) { if (fl.length && !fl.some((/** @type {MzFile} */ x) => x.k === (fol ? E.cur : p.k))) p.k = fl[0].k; }
    const vf = f.filter((/** @type {MzFile} */ x) => x.vis);  // the menu lists the files ticked in the list (the same as the TIC)
    if (!prodTab && !fol && vf.length && !vf.some((/** @type {MzFile} */ x) => x.k === p.k)) { p.k = vf[0].k; p.kSet = false; }
    const act = E.files[fol ? E.cur : p.k] || {}, precN = prodTab ? (act.ms2_exps || []).filter((/** @type {Bag} */ e) => e.prec != null).sort((/** @type {Bag} */ a, /** @type {Bag} */ b) => a.prec - b.prec) : [];
    const idle = fol || ONEF;  // one file ticked: the spectrum follows it, so neither the file menu nor «Overlay files» can act and neither is shown
    c.innerHTML = (idle ? "" : `<select data-o="k" aria-label="${I18N.t("ctl.map.file")}">${(prodTab && fl.length ? fl : vf.length ? vf : f).map((/** @type {MzFile} */ x) => `<option value="${x.k}" ${x.k === p.k ? "selected" : ""}>${EH(x.label)}</option>`).join("")}</select>`) + (prodTab || idle ? "" : SPECBAR.overlay(p, p.level > 1, I18N.t("ctl.spec.overlayMs2"))) +
            (hasMs2 ? `<select data-o="level" aria-label="${I18N.t("ctl.spec.levelLab")}"${off(T0 === "ms2", I18N.t("ctl.spec.levelMs2"))}><option value="1" ${p.level === 1 ? "selected" : ""}>MS1</option><option value="${msn}" ${p.level > 1 ? "selected" : ""}>MS${msn}</option></select>` : "") +
      corrWidget(p, { files: f.filter((/** @type {MzFile} */ x) => ESP.scans(x) && !(idle && x.k === act.k)), min: 0, cur: p.bg === "w" ? "tract" : p.bg === "x" ? "" : p.bg !== "" && p.bg != null && !(idle && +p.bg === act.k) ? "f" + p.bg : sref0 && !(idle && sref0.k === act.k) ? "f" + sref0.k : "", snip: false, dis: "", tractDesc: I18N.t("corr.tract.spec"), idle: "ssub" }) + corrInfo(p) +
      (p.bg === "w" ? FONDOSP.box(p) : "") +
      (p.level > 1 ? `<select data-o="prec" aria-label="${I18N.t("ctl.prec.title")}" style="min-width:7em"><option value="">${I18N.t("ctl.prec.all")}</option>${(prodTab ? precN : [...new Set(f.flatMap((/** @type {MzFile} */ x) => x.precursors))].sort((a, b) => a - b).map(v => ({ prec: v }))).map((/** @type {Bag} */ e) => `<option value="${e.prec}" ${String(p.prec) === String(e.prec) ? "selected" : ""}>${e.prec}</option>`).join("")}</select>` : "");
  }
  if (p.type === "spec" && p.el) numberPanels();  // a new link or «none» changes the follow tag
  if (window.BANCO) BANCO.decorate(p, c); mapNavWire(p, c);
  if (window.MAPPA && p.type === "map") MAPPA.decorate(p, c);
  const cpB = c.querySelector('[data-a="cpar"]'), cpP = c.querySelector(".cpop");
  const parPlace = () => { if (!cpB || !cpP || cpP.hidden) return; const op = cpP.offsetParent || p.el, pr = op.getBoundingClientRect(), br = cpB.getBoundingClientRect(); const w = cpP.offsetWidth, wide = op.clientWidth >= w + 10, vw = document.documentElement.clientWidth;      // always inside the window
    cpP.style.left = Math.max(wide ? 4 : -Infinity, 4 - pr.left, Math.min(br.left - pr.left, wide ? op.clientWidth - w - 6 : Infinity, vw - 4 - w - pr.left)) + "px"; cpP.style.top = br.bottom - pr.top + 4 + "px"; };
  const parToggle = (/** @type {boolean} */ on) => { p._parOpen = on; if (cpB) cpB.setAttribute("aria-expanded", String(!!on)); if (cpP) { cpP.hidden = !on; if (on) { const q = cpP.querySelectorAll('[data-o="rt0"],[data-o="rt1"]'); if (q.length === 2) { q[0].value = p.zoom ? fmt2(p.zoom[0]) : ""; q[1].value = p.zoom ? fmt2(p.zoom[1]) : ""; } } parPlace(); } };
  // Esc from anywhere, a click outside and its X (closable.js) close it as the Esc inside does; again after every rebuild of the header
  const parReg = () => { if (cpB && cpP && p._parOpen) window.CLOSABLE?.add(/** @type {HTMLElement} */ (cpP), () => { cpP.querySelectorAll("input").forEach((/** @type {HTMLInputElement} */ i) => { i.value = i.defaultValue; }); parToggle(false); if (/** @type {HTMLElement} */ (cpB).isConnected) /** @type {HTMLElement} */ (cpB).focus(); }, cpB); };
  if (cpB) { cpB.onclick = () => { parToggle(!p._parOpen); parReg(); }; parPlace(); parReg();
    /** @type {HTMLElement} */ (cpB.parentElement).onkeydown = (/** @type {KeyboardEvent} */ e) => {  // Esc: popover closed, a half-written pair dropped, focus back to its button
      if (e.key !== "Escape" || !p._parOpen) return; e.stopPropagation();
      cpP?.querySelectorAll("input").forEach((/** @type {HTMLInputElement} */ i) => { i.value = i.defaultValue; }); parToggle(false); cpB.focus(); };
    window.ZRESET?.wire(p, c);
    const rx = c.querySelector('[data-a="rngx"]'); if (rx) rx.onclick = () => { COMMANDS.run("panel.source", p, () => { p.mz0 = p.mz1 = null; if (p.type === "chrom" && !ms2c) p.prec = null; p.zoom = null; p.zoomY = null; }); p._parOpen = false; ctl(p); draw(p); uiSave(); };
    if (!p._parAway) { p._parAway = (/** @type {Event} */ e) => { if (p._parOpen && p.el.isConnected && !/** @type {Element} */ (e.target).closest(".cpop") && !/** @type {Element} */ (e.target).closest('[data-a="cpar"]')) { p._parOpen = false; const q = p.el.querySelector(".cpop"); if (q) q.hidden = true; } }; document.addEventListener("pointerdown", p._parAway, { capture: true, signal: p._ac.signal }); } }
  c.querySelectorAll("[data-o]").forEach((/** @type {HTMLInputElement} */ x) => {
    const k = /** @type {string} */ (x.dataset.o);
    if (k === "fpop") x.onclick = (/** @type {MouseEvent} */ e) => { e.stopPropagation(); fileMenu(x); };
    else if (k === "xt") x.onchange = () => { p._xt = +x.value; ctl(p); };
    else if (k === "gdelay") x.onchange = () => { COMMANDS.run("spec.display", p, () => { p.gdelay = Math.max(0, Math.min(10, Math.round((numIt(x.value) || 0) * 10) / 10)); }); draw(p); uiSave(); };
    else if (k === "pdadelay") x.onchange = () => { const n = numIt(x.value); COMMANDS.run("spec.display", p, () => { p.pdaDelay = isFinite(n) ? Math.max(-2, Math.min(2, n)) : null; shareDelay(p); }); draw(p); uiSave(); };
    else if (k === "pdaAlign") x.onchange = () => { COMMANDS.run("spec.display", p, () => { p.pdaAlign = x.checked; shareDelay(p); }); draw(p); uiSave(); };
    else if (k === "xlo" || k === "xhi") window.XICBORDI?.wire(p, x);  // xic-bordi.js: absolute m/z edges
    else if (k === "view") x.onclick = () => MAPPA.open3d(p, x);  // mappa.js: the 3D viewer (mappa3d.js), a modal over the page
    else if (k === "cascade") x.onclick = async () => { try { (await import("./mappa-cascade.js")).open(p, x); } catch (e) { console.error(e); } };  // mappa-cascade.js: the chromatogram cascade of the map
    else if (k === "split") x.onclick = () => splitPanel(p);
    else if (k === "rt0" || k === "rt1" || k === "mz0" || k === "mz1") window.XICBORDI?.range(p, x);  // xic-bordi.js: the pairs of the «Range» popover
    else if (k === "corrf") { /* wired by the Correzione button just below */ }
    else if (k === "corr") corrWire(x, (/** @type {string} */ v, /** @type {string|undefined} */ g) => (p.type === "spec" || p.type === "map" ? setCorr(p, v) : g === "1" ? setFondo(p, v) : setSub(p, v)));
    else if (k === "cinfo") corrInfoWire(p, x);
    else if (k === "snipw") x.onchange = () => { pushFields(p, "history.background"); p.fondo.w = Math.max(0.2, numIt(x.value) || 1); draw(p); uiSave(); };
        else x.onchange = () => choosePanelOption(p, k, x);
  });
  if (p.type === "chrom") SIMUI.wireLit(p, c, ".trkey [data-lk], select[data-o=tr]");
  window.CANALI?.wire(p, c);
  if (window.REGISTRO && p.kind === "reg") REGISTRO.wire(p, c);  // registro-serie.js: the search box of the channels
  AZIONI.refresh({ view: p.type, p });
  back(); fitHdSoon(p);
}
function rngIsOn(/** @type {Pannello} */ p) {
  const ms2c = ms2Chrom(p);
  return (p.type !== "mrm" && !(p.type === "chrom" && p.kind === "pda") && (p.mz0 != null || p.mz1 != null)) || !!p.zoom || (p.type === "chrom" && p.prec != null && /** @type {unknown} */ (p.prec) !== "" && !ms2c);
}
/** @param {Pannello} p @param {number} mz @param {string} [label] @param {number | null} [w] */
function addTrace(p, mz, label, w) {
  mz = rh(mz, w != null ? 2 : 1);  // (a window centre is half of two 0.1 values: two decimals, the edges stay at one) unit-resolution instrument: one decimal is all that means anything
  COMMANDS.run("xic.traces", p, () => p.traces.push({ id: E.seq++, mz, w: w ?? null, label: label || "m/z " + mz.toFixed(mzd(p)) }));
  ctl(p); draw(p);
}
const numMz = (/** @type {string} */ t) => { const v = CAMPI.num(t); return v != null && isFinite(v) && v > 0 ? Math.round(v * 100) / 100 : null; };
// ONE rounding rule everywhere (half up on the decimal text, like mzlab.chem round_half_up): 364.15 gives 364.2 although 364.15*10 is 3641.4999... in binary
const rh = (/** @type {unknown} */ v, d = 1) => { const n = Number(v); if (!isFinite(n)) return n; const sg = n < 0 ? -1 : 1; return sg * Number(Math.round(Number(Number(Math.abs(n).toFixed(9)) + "e" + d)) + "e-" + d); };   // the 9-digit prefilter is the same as round_half_up in elements.py
window.rh = rh;
const numMz1 = (/** @type {string} */ t) => { const v = CAMPI.num(t); return v != null && isFinite(v) && v > 0 ? rh(v, 1) : null; };  // XIC fields: one decimal only
const mzd = (/** @type {Pannello | null | undefined} */ p, lv = 1) => window.HR ? HR.dec(scanFiles(tabFiles(p ? p.tab || E.tab : E.tab)), p && p.level ? p.level : lv) : 1;
const fmt2 = (/** @type {number | string} */ v) => String(+(+v).toFixed(2));
/** @param {number | string} v @param {Pannello | null} [p] @param {number} [lv] */
const fmz = (v, p, lv = 1) => String(rh(v, mzd(p, lv)));  // 363.8, 364 (no trailing zeros)
// THE tool that extracts an ion (XIC). The student gives ONE m/z value, or the NEUTRAL formula plus the adduct; at unit resolution the window is
// the unit cell [n - XIC_BELOW, n + 1 - XIC_BELOW] of the spectrum peaks (specpeaks.rs, peaks.py) that holds that m/z (HR: ppm, hr.js). Every way to create an XIC (XIC button, warning when integrating from a TIC,
// right click on a chromatogram, on a spectrum, on the RT-m/z map, Calcolatrice, Disegno) opens this window, possibly pre-filled:
//   pre = { mz, obs }   one m/z value (obs = an OBSERVED centroid)   pre = { formula, adduct }
const TIP_DELAY = 850;   // ms before the label of a button appears (one value for the whole program)
// 264 and 264.31 -> 263.8..264.8, clicked or typed alike (_obs is kept for the callers): the XIC of a peak sums every centroid the spectrum merged into it.
// A narrower window (n + 0.3, until Dec 2026) cut the centroids of an instrument about +0.3 Da off in every other scan: a comb with false zeros.
const XIC_BELOW = 0.2;
const xicWin = (/** @type {number} */ v, /** @type {any} */ _obs) => { const n = Math.floor(v + XIC_BELOW); return [rh(n - XIC_BELOW, 1), rh(n + 1 - XIC_BELOW, 1)]; };
// A signed ion excludes only known opposite scans. Mixed and unclassified entries still take every ion.
const xicMatches = (/** @type {MzFile} */ f, /** @type {Traccia} */ t) =>
  !t.polarity || (f.polarity !== "positive" && f.polarity !== "negative") || f.polarity === t.polarity;
/** @type {Bag | null} */
let XIC_LAST = null;  // the last ion the student asked for ({mz} or {formula, adduct}): the window opens with it, still editable
// Right click on a spectrum peak: the XIC appears at once (default unit window, no dialog); the window changes from the XIC header.
// a clicked centroid's default trace: the ion with its ppm window if a high-resolution file is among them, else the unit window (ref: a panel, for its tab)
const xicTraceFor = (/** @type {number} */ mz, /** @type {Pannello | null | undefined} */ ref) => {
  const [a, b] = xicWin(mz, true);
  return (window.HR && HR.ionTrace(mz, { obs: true, tab: ref && ref.tab })) || { id: E.seq++, mz: rh((a + b) / 2, 2), w: rh((b - a) / 2, 2), label: `m/z ${a}\u2013${b}` };
};
// over: a trace already made by the caller (button «XIC» of the spectrum, xic-spettro.js), else the default one
/** @param {number} mz @param {Pannello | null} [after] @param {Pannello | null} [panel] @param {Bag} [over] */
function xicDirect(mz, after, panel, over, view = {}) {
  if (!over && after && after.type === "spec" && after.level > 1 && window.XICBTN) {      // a fragment: its trace is in the scans of its precursor
    if (!panel && XICBTN.fragPeak(after, mz)) return null;
    if (panel) over = XICBTN.fragOne(after, mz) || undefined;
  }
  XIC_LAST = { mz };
  const tr = over || xicTraceFor(mz, panel);
  if (!(panel && E.panels.includes(panel))) window.XICBTN?.prefetch(tr);
  if (panel && E.panels.includes(panel)) { COMMANDS.run("xic.traces", panel, () => panel.traces.push(...[].concat(tr))); ctl(panel); draw(panel); reveal(panel); return panel; }
  const np = openWithUndo(addPanel("xic", { traces: [].concat(tr), ...view }));
  if (after && E.panels.includes(after)) {
    np.el.classList.add("drag"); np.y = after.y + after.h; np.el.style.top = np.y + "px"; void np.el.offsetHeight; np.el.classList.remove("drag");
    stackAfter(np, after); relayout(); fitHost();
  }
  reveal(np);
  return np;
}
const xicName = (/** @type {Pannello} */ q) => { const t = q.traces[0]; return t ? (t.label || "m/z " + t.mz.toFixed(mzd(q))) + (q.traces.length > 1 ? " +" + (q.traces.length - 1) : "") : I18N.t("xic.empty"); };
// Estrai ioni (XIC): 2-10 rows (m/z or neutral formula + adduct), ONE panel, one trace each; a removed row keeps the focus in the dialog.
const XIC_MAXROWS = 10, XIC_ADDUCTS = ["[M+H]+", "[M+NH4]+", "[M+Na]+", "[M+K]+", "[M-H]-", "[M+Cl]-", "[M+HCOO]-"];
/** @param {Pannello | null} [panel] */
function openXic(panel, /** @type {Bag} */ pre = {}) {
  if (!pre.formula && pre.mz == null && XIC_LAST) pre = { ...XIC_LAST, ...pre };
  const d = Q("#xicdlg"), host = Q("#xic-rows"), err = Q("#xic-err"), fsel = Q("#xic-file"), addB = Q("#xic-add");
  d.setAttribute("aria-description", I18N.t("xicdlg.desc"));
  const dAd = pre.adduct || defAdduct(panel && E.panels.includes(panel) ? scanFiles(shown()) : undefined);
  const /** @type {Bag[]} */ rows = [];
  const isNum = (/** @type {string} */ t) => /^[\d.,\s]+$/.test(t);
  const ns = (/** @type {string} */ t) => /^[\d.,\s]+[+-]/.test(t);
  const renumber = () => {
    rows.forEach((r, i) => { r.lab.textContent = i === 0 ? I18N.t("xic.ion1") : I18N.t("xic.ionN", { n: i + 1 }); r.inp.setAttribute("aria-label", r.lab.textContent); r.x.hidden = rows.length < 2; r.inp.placeholder = i === 0 ? I18N.t(r.ad.value === "none" ? "xic.placeholderIon" : "xic.placeholder") : I18N.t(r.ad.value === "none" ? "xic.optionalIon" : "xic.optional"); r.inp.id = i === 0 ? "xic-mz" : ""; r.ad.id = i === 0 ? "xic-ad" : ""; r.sum.id = i === 0 ? "xic-sum" : ""; });
    addB.disabled = rows.length >= XIC_MAXROWS;
  };
  const nt = panel && E.panels.includes(panel) ? panel.tab || E.tab : tabNuovo(true);
  const hrFile = () => window.HR ? HR.xicFiles(nt).find((/** @type {MzFile} */ f) => HR.isHr(f, f.lv)) : null;  // high resolution: the ion is a number with the decimals of the profile, ppm window
  const lowFiles = () => window.HR ? HR.xicFiles(nt).some((/** @type {MzFile} */ f) => !HR.isHr(f, f.lv)) : true;
  const sumText = (/** @type {Bag} */ r) => {  // one line under the row: the window(s) that will be used
    const hf = hrFile(), unit = r.win ? `<i>m/z</i> ${fmz(r.win[0])} - ${fmz(r.win[1])}` : "";
    return hf && r.ex != null ? HR.ionText(r.ex, hf).replace("m/z", "<i>m/z</i>") + (lowFiles() ? ` <span class="muted">${I18N.t("xic.lowRes", { unit })}</span>` : "") : unit;
  };
  const evalRow = (/** @type {Bag} */ r) => {
    const t = r.inp.value.trim(), ed = ++r.edits; err.textContent = ""; r.inp.removeAttribute("aria-invalid"); r.ex = null; r.range = false; r.polarity = undefined;
    r.ad.hidden = isNum(t) || ns(t);
    if (!t) { r.win = null; r.label = ""; r.sum.textContent = ""; r.pending = Promise.resolve(); return; }
    if (isNum(t)) {
      const v = numMz1(t), x = numIt(t);
      if (hrFile() && isFinite(x) && x > 0) r.ex = rh(x, 5);
      r.win = v != null ? xicWin(v, r.obs) : null; r.label = ""; r.sum.innerHTML = r.win ? sumText(r) : ""; r.pending = Promise.resolve(); return;
    }
    r.win = null; r.sum.textContent = "";
    r.pending = (async () => {
      try {
        const x = await loadScript("xic-nomi.js").then(() => XICNOMI.row(t, r.ad.value, hrFile()));
        if (ed !== r.edits) return;
        Object.assign(r, x);
        r.sum.innerHTML = x.note + sumText(r);
      } catch (e) {if (ed === r.edits) r.sum.innerHTML = `<span class="fail">${EH(/** @type {any} */ (e).message)}</span>`}
    })();
  };
  const addRow = (/** @type {Bag} */ init = {}) => {
    const el = document.createElement("div"); el.className = "xrw";
    el.innerHTML = `<label></label><div class="xin"><input class="mzf" autocomplete="off" inputmode="decimal" style="width:auto"><select title="${I18N.t("xic.adduct.title")}" aria-label="${I18N.t("xic.adduct.title")}">${XIC_ADDUCTS.map(a => `<option ${a === (init.adduct || dAd) ? "selected" : ""}>${a}</option>`).join("")}<option value="none" ${init.adduct === "none" ? "selected" : ""}>${I18N.t("xic.noAdduct")}</option></select><button class="xr-x" type="button" title="${I18N.t("xic.remove.title")}" aria-label="${I18N.t("xic.remove.title")}">&times;</button></div><div class="xr-sum"></div>`;
    const r = /** @type {Bag} */ ({ el, lab: el.querySelector("label"), inp: el.querySelector("input"), ad: el.querySelector("select"), x: el.querySelector(".xr-x"), sum: el.querySelector(".xr-sum"), win: null, label: "", obs: !!init.obs, edits: 0, pending: Promise.resolve(), tq: 0 });
    r.inp.value = init.text || ""; r.inp.onfocus = () => loadScript("xic-nomi.js").then(() => XICNOMI.wire(r.inp), Object);
    r.inp.oninput = () => { r.obs = false; clearTimeout(r.tq); r.tq = 0; const t = r.inp.value.trim(); if (!t || isNum(t)) evalRow(r); else { r.ad.hidden = false; r.tq = setTimeout(() => { r.tq = 0; evalRow(r); }, 500); } };
    r.ad.onchange = () => { renumber(); evalRow(r); };
    r.inp.onkeydown = (/** @type {KeyboardEvent} */ e) => {  // Enter extracts at once (empty field: only the message); Shift+Enter moves to the next field
      if (e.key !== "Enter") return; e.preventDefault();
      if (e.shiftKey) { const i = rows.indexOf(r); if (i < rows.length - 1) rows[i + 1].inp.focus(); return; }
      if (!r.inp.value.trim()) { err.textContent = I18N.t("xic.err.empty"); return; }
      Q("#xic-go").click();
    };
    r.x.onclick = () => { const i = rows.indexOf(r); if (!rows[1]) return; rows.splice(i, 1); el.remove(); renumber(); (rows[i] || rows[i - 1]).inp.focus(); };
    rows.push(r); host.appendChild(el); renumber(); evalRow(r);
    return r;
  };
  host.innerHTML = ""; err.textContent = "";
  const first = pre.formula ? { text: pre.formula, adduct: pre.adduct } : pre.mz != null ? { text: fmz(pre.mz), obs: !!pre.obs } : {};
  addRow(first);
  if (pre.formula && pre.adducts && pre.adducts.length > 1) pre.adducts.slice(1, XIC_MAXROWS).forEach((/** @type {string} */ a) => addRow({ text: pre.formula, adduct: a })); else if (pre.mzs && pre.mzs.length > 1) pre.mzs.slice(1, XIC_MAXROWS).forEach((/** @type {number} */ m) => addRow({ text: fmz(m) })); else addRow();      // pre.adducts: one row per adduct of the same formula (Search)
  addB.onclick = () => { if (rows.length < XIC_MAXROWS) addRow().inp.focus(); };
  const ff = scanFiles(tabFiles(nt));
  fsel.innerHTML = `<option value="">${I18N.t("xic.shownFiles")}</option>` + ff.map((/** @type {MzFile} */ f) => h`<option value="${f.k}">${f.label}</option>`).join(""); if (pre.file != null) fsel.value = String(pre.file);      // pre.file: the chosen file (Search: where is this m/z)
  Q("#xic-no").onclick = () => d.close();
  Q("#xic-go").onclick = async () => {
    rows.forEach(r => { if (r.tq) { clearTimeout(r.tq); r.tq = 0; evalRow(r); } });      // a formula just typed is read now: Enter or a quick click does not answer «not valid» while it waits for the pause in the typing
    await Promise.all(rows.map(r => r.pending));
    const used = rows.filter(r => r.inp.value.trim());
    if (!used.length) { err.textContent = I18N.t("xic.err.empty"); return; }
    const bad = used.find(r => !r.win); if (bad) { err.textContent = I18N.t("xic.err.row"); bad.inp.setAttribute("aria-invalid", "true"); bad.inp.focus(); return; }
    const /** @type {Bag[]} */ traces = [], seen = new Set();
    used.forEach(r => {
      if (r.ex != null && hrFile()) {  // high resolution: the ion (exact m/z), each file reads it with its own tolerance
        const ht = HR.ionTrace(r.ex, { obs: r.obs, prefix: r.label, tab: nt }), key = "ion|" + ht.mz + "|" + r.polarity; if (seen.has(key)) return; seen.add(key); traces.push({ ...ht, polarity: r.polarity }); return;
      }
      const [a, b] = r.win, d = r.range ? 5 : 2, mz = rh((a + b) / 2, d), w = rh((b - a) / 2, d), key = mz + "|" + w + "|" + r.polarity; if (seen.has(key)) return; seen.add(key);
      traces.push({ id: E.seq++, mz, w, polarity: r.polarity, label: (r.label && !r.range ? r.label + " · " : "") + `m/z ${fmz(a, panel)}\u2013${fmz(b, panel)}` });
    });
    d.close();
    const r0 = used[0]; XIC_LAST = isNum(r0.inp.value.trim()) ? { mz: r0.ex ?? numMz1(r0.inp.value) ?? (r0.win[0] + r0.win[1]) / 2 } : { formula: r0.inp.value.trim(), adduct: r0.ad.value };
    let np;
    if (panel && E.panels.includes(panel)) { COMMANDS.run("xic.traces", panel, () => traces.forEach(t => panel.traces.push(t))); np = panel; ctl(np); }
    else {
      np = openWithUndo(addPanel("xic", { traces, tab: suTab(nt) }));
      if (pre.after && E.panels.includes(pre.after)) {
        np.el.classList.add("drag"); np.y = pre.after.y + pre.after.h; np.el.style.top = np.y + "px"; void np.el.offsetHeight; np.el.classList.remove("drag");
        stackAfter(np, pre.after); relayout(); fitHost();
      }
    }
    // the file: the one chosen in the window; ticked if it was not (else the panel is empty); with more than 3 ions and several files the panel starts on the selected file only (otherwise it is a tangle of lines)
    const keep = fsel.value !== "" ? E.files[+fsel.value] : traces.length > 3 && ff.length > 1 && ff.includes(E.files[E.cur]) ? E.files[E.cur] : null;
    if (keep && !keep.vis) setVisOf([keep], true); if (keep) ff.forEach((/** @type {MzFile} */ f) => { if (f !== keep) traces.forEach(t => { np.hid["x|" + f.k + "|" + t.mz] = true; }); });
    if (np === panel) draw(np); else if (!(pre.after && E.panels.includes(pre.after))) reveal(np);
  };
  if (pre.diretto) return Q("#xic-go").onclick(null);  // no dialog, same rows and panel (pre.diretto: the caller knows the ion, e.g. the method inclusion list)
  d.showModal();
  rows[0].inp.focus(); rows[0].inp.select();      // the last ion is only a start: typing replaces it
}
function splitPanel(/** @type {Pannello} */ p) {
  const rest = p.traces.slice(1); p.traces = p.traces.slice(0, 1); ctl(p); draw(p);
  let prev = p;  // the new panels go right under this one, in the order of the traces
  rest.forEach((/** @type {Traccia} */ t) => { const q = addPanel("xic", { traces: [t], tol: p.tol, smooth: p.smooth, mode: p.mode, log: p.log }); stackAfter(q, prev); prev = q; });
  relayout(); fitHost(); reveal(prev);
}

/** ‹ › next to the file menu of the 2D map: the neighbouring file of the menu, disabled (not hidden) when there is none; the reference of the difference is jumped. */
function mapNav(/** @type {Pannello} */ p, /** @type {any[]} */ files, /** @type {boolean} */ fol, /** @type {number | null} */ ref, /** @type {number} */ d) {
  const t = I18N.t(d < 0 ? "ctl.map.prev" : "ctl.map.next");
  return `<button class="bt mzstep" type="button" data-a="mapnav" data-d="${d}"${MAPVICINO.vicino(files.map(x => x.k), fol ? E.cur : p.k, d, ref) == null ? " disabled" : ""} title="${t}" aria-label="${t}">${chevron(d)}</button>`;
}
function mapNavWire(/** @type {Pannello} */ p, /** @type {HTMLElement} */ c) {  // same reference and same window: the zoom belongs to the panel
  c.querySelectorAll('[data-a="mapnav"]').forEach(b => { /** @type {HTMLElement} */ (b).onclick = () => {
    const fol = follow(p.tab || E.tab), mc = MAPPA.corrState(p), k = MAPVICINO.vicino(tabFiles(p.tab || E.tab).map((/** @type {MzFile} */ x) => x.k), fol ? E.cur : p.k, +(/** @type {HTMLElement} */ (b).dataset.d || 0), mc.now[0] === "f" ? +mc.now.slice(1) : null);
    if (k == null) return; p.k = k; if (fol) { activeFile(k); return; } ctl(p); draw(p);
  }; });
}
// the choice made in a control of the panel menu, with what it resets
function choosePanelOption(/** @type {Pannello} */ p, /** @type {string} */ k, /** @type {any} */ x) {
      if (p.type === "map" && k === "k" && follow(p.tab || E.tab)) {  // the map follows the file chosen in the bar: the menu chooses that file, like the bar does
        p.k = +x.value; activeFile(+x.value); return;
      }
      COMMANDS.run("panel.source", p, () => {  // one undo step: the choice with what it resets (measures, zoom, background)
      if (k === "bk" || k === "bg") pushFields(p, "history.blank"); else if (k === "mode") fondoOnStack(p, x.value);
      p[k] = (k === "mz0" || k === "mz1") ? numMz(x.value) : x.hasAttribute("data-num") ? CAMPI.num(x.value) : x.type === "checkbox" ? x.checked : x.type === "number" ? +x.value : (k === "k" || k === "level") ? +x.value : x.value === "" ? (k === "fk" || k === "tr" ? "" : null) : x.value;
      if (k === "bk" || k === "bg") p[k] = x.value === "" ? "" : x.value === "w" || x.value === "x" ? x.value : +x.value;
      if (p.type === "spec" && k === "k") p.kSet = true;  // the file chosen in the menu stays until another choice or a click on a trace of the TIC
      if (p.type === "spec" && ["k", "level", "prec", "all"].includes(k)) p.meas = null;  // the measures belong to the spectrum they were made on
      if (["level", "all", "snip", "bg", "kind", "reg", "mapKind", "stripMs", "msTrace", "mz0", "mz1", "scale", "mode"].includes(k) || (k === "k" && p.type === "map")) { if (k === "mapKind") { p.zoom = null; p.zoomY = null; } ctl(p); }
      });
      draw(p);
}

// the choices of the panel menu (file, level, precursor, kind, mode, m/z limits, scale…) with what they reset are one undoable action (commands.js)
const SORGENTE = ["k", "kSet", "level", "prec", "all", "kind", "reg", "channels", "mode", "mz0", "mz1", "tr", "mapKind", "norm", "scale", "gamma", "log", "meas", "zoom", "zoomY", "bw0", "bw1", "bw2", "bw3", "bwi", "xw"];
COMMANDS.handler("panel.source", {
  read: (/** @type {Pannello} */ p) => JSON.stringify([SORGENTE.filter(k => p[k] !== undefined).map(k => [k, p[k]]), p.fondo]),  // the background setting is reset by a mode choice
  apply: (/** @type {Pannello} */ p, /** @type {string} */ snap) => { const [campi, bg] = JSON.parse(snap), o = new Map(campi); if (bg == null) delete p.fondo; else p.fondo = bg; SORGENTE.forEach(k => { if (o.has(k)) p[k] = o.get(k); else delete p[k]; }); ctl(p); },
});
