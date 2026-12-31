// @ts-strict
"use strict";
// Shared panel bar #pbar, lazy, always on (settings.js loads it at start).
// One row under the header: a chip with the number, kind and (with several files loaded) file of the selected panel (E.active) and the tools of that panel, drawn by AZIONI.bar (azioni-barra.js) in the groups View, Analyse, Extract, Output.
// A group shows only when the kind has an action in it, and an action that is not available for the panel is hidden, never greyed (the rule of AZIONI.clean for the menus).
// The bar holds the only tool buttons; AZIONI.refresh writes the state of the selected panel (kept in `p`) into them.
// Reading (read, .pbread, right of the chip): time and intensity under the pointer, else at the cursor line (hov in grafici.js, cursorLine in scroll.js); with one file and one trace the hover box stays hidden, with several files or traces or on a panel that is not selected it stays and the bar still gives the time.
// Expand is in the bar (Output) and in the header, close only in the header. A panel whose smoothing or log scale is not the default shows a small dot chip in its header (the state of the others stays visible).
// Phone (under 600 px, PHONE_W of barra.js): one scrollable row with up to 4 priority tools (PRI, in that order, 44 px targets) and a «More» button; the rest of the tools are the same buttons shown in a bottom sheet (CSS, data-more), so state and handlers are never copied.
// Keyboard: Shift+P (registry action pbar.focus) moves the focus into the bar, arrows move, Esc closes the sheet or gives the focus back to the chart of the selected panel (ESC priority 25). The panel is announced in #sb-live when the selection changes.
// Classic script, uses by name: E, Q, setActive, tabPanels, plotFiles, ptitleP, fitHdSoon, fitHdNow, LAYOUT, AZIONI, I18N, FRAME, kbdMenu.
(() => {
  /** @typedef {any} Pannello */
  const T = (/** @type {string} */ k, /** @type {any} */ a = {}) => I18N.t(k, a);
  /** group of the bar for each header group («s», the spectrum tools, splits by action: peak picking is Analyse); more, the XIC lens switch, enlarge and close stay in the header. The DDA buttons (dd) and the TIC background (tb) extract a trace or a list from the data, like the XIC: Extract */
  const PB = /** @type {Record<string, string>} */ ({ xb: "x", v: "v", l: "v", s: "v", i: "a", t: "v", x: "x", o: "o", e: "o", dd: "x", tb: "x", tp: "a" });
  /** the groups of the bar: View, Analyse, Extract, Output, each labelled (Output only when it has two buttons), drawn only when the kind has an action in it */
  const GRP = { of: (/** @type {any} */ a) => a.bar === "e" || a.nodata ? "" : a.bid === "par" ? "a" : PB[a.bar] || "", groups: [["v", "pbar.g.view"], ["a", "pbar.g.analyse"], ["x", "pbar.g.extract"], ["o", "pbar.g.output"]],
    wrap: (/** @type {string} */ k, /** @type {string} */ t, /** @type {string} */ s, /** @type {number} */ n) => h`<span class="tbg" role="group" data-pg="${k}" aria-label="${T(t)}">${raw(s)}</span>` };   // enlarge is in the panel header only, so «Output» can hold one button: a label over a single icon says nothing
  /** the tools of the row at phone width, by kind, in order (the first ROW that are shown win); every other tool is in the sheet */
  const PRI = /** @type {Record<string, string[]>} */ ({ chrom: ["fit", "iauto", "xic", "dl", "smooth"], xic: ["fit", "iauto", "dl", "smooth"], mrm: ["fit", "iauto", "dl", "smooth"], spec: ["fit", "xicb", "rul", "dl"], map: ["fit", "mapzin", "mapzout", "dl"] }), ROW = 4;
  const PHONE = matchMedia("(max-width:599px)"), SEL = ".pbmenu, .pbtools button, .pbtools select, .pbmore";
  /** @type {Pannello | null} */ let shown = null;
  let raf = 0, said = "", more = false, hintXic = false, hov = false;
  /** Top of a popup of panel `p`, in panel coordinates: 4 px under `bottom` (a viewport y), never behind the bar when the panel header is scrolled under it (the four bar popups). */
  AZIONI.popTop = (/** @type {any} */ p, /** @type {number} */ bottom) => { const bar = host()?.getBoundingClientRect(); return Math.round(Math.max(bottom, bar && bar.height ? bar.bottom : bottom) - p.el.getBoundingClientRect().top + 4); };
  const scanOk = () => !!(window.hasScanData?.());   // the hint offers the XIC with scan data
  const host = () => /** @type {HTMLElement | null} */ (document.getElementById("pbar"));
  const first = () => /** @type {Pannello | undefined} */ (tabPanels().filter((/** @type {Pannello} */ q) => q.el).sort(LAYOUT.ordine)[0]);
  /** panel number, kind and (with several files loaded) file: «2 · TIC · sample A» @param {Pannello} p */
  const label = p => {
    const fs = plotFiles(p), file = fs.length > 1 ? T("pbar.files", { n: fs.length }) : fs[0] ? fs[0].label : "";
    // With one file loaded the chip leaves the name out (the panel has no other file to be told from); the accessible name keeps it.
    return { n: String(p.num || ""), kind: ptitleP(p), file, shown: fs.length > 1 || E.files.filter((/** @type {{ gone?: boolean }} */ f) => !f.gone).length > 1 ? file : "" };
  };
  const live = (/** @type {string} */ m) => { if (window.BARRA) BARRA.announce(m); };
  /** a group with no visible tool is not drawn; the phone row and sheet follow @param {Pannello} p */
  function paint(p) {
    const b = host(); if (!b) return;
    for (const g of /** @type {NodeListOf<HTMLElement>} */ (b.querySelectorAll(".pbtools .tbg"))) { const e = ![...g.querySelectorAll("[data-a]")].some(x => !(/** @type {HTMLElement} */ (x)).hidden); if (g.hidden !== e) g.hidden = e; }
    phone(p); rove(/** @type {HTMLElement | null} */ (document.activeElement));
  }
  /** the states that differ from the default, as [id, text key]: smoothing is off by default on every chromatogram panel, so the chip says when it is on @param {Pannello} p */
  const odd = p => {
    const l = /** @type {[string, string, string][]} */ ([]); if (!["chrom", "xic", "mrm"].includes(p.type)) return l;
    if (p.smooth) l.push(["smooth", p.smooth === 5 ? "pbar.dot.smooth5" : "pbar.dot.smoothon", "pbar.dot.smoothon.title"]);
    if (p.log) l.push(["log", "pbar.dot.log", "pbar.dot.log.title"]);
    return l;
  };
  /** the dot chips of the header of p (none when the bar is off or the panel has the defaults); written only when they changed @param {Pannello} p */
  function dots(p) {
    if (p === shown) paintChip(p);   // runs after every draw: the panel may show another file now
    const hd = p.el?.querySelector(".hd"); if (!hd) return;
    let d = /** @type {HTMLElement | null} */ (hd.querySelector(".pdots")); const l = odd(p), sig = l.map(x => x[1]).join();
    if (!l.length) { d?.remove(); return; }
    if (!d) { d = document.createElement("span"); d.className = "pdots"; d.setAttribute("role", "group"); d.setAttribute("aria-label", T("pbar.dot.group")); hd.insertBefore(d, hd.querySelector(".tbs")); }
    if (d.dataset.sig !== sig) { d.dataset.sig = sig; d.innerHTML = l.map(([id, k, t]) => h`<span class="pdot" data-d="${id}" title="${T(t)}">${T(k)}</span>`).join(""); fitHdSoon(p); }
  }
  /** Chip text in two parts: «2 · Spectrum» never shrinks; the file name takes the room left and, only when it does not fit, is cut in the MIDDLE (start … last TAIL characters: the end of a name tells files apart). CSS does the cut (.pbf-a ellipsis), so it follows the width of the bar with no measuring. textContent stays «head · name». @param {HTMLElement} c @param {string} head @param {string} file */
  const TAIL = 10;
  function chipText(c, head, file) {
    const mk = (/** @type {string} */ cls, /** @type {string} */ t) => { const e = document.createElement("span"); e.className = cls; e.textContent = t; return e; };
    const kids = [mk("pbk", head + (file ? " · " : ""))];
    if (file) {
      const cut = file.length > TAIL + 6 ? file.length - TAIL : 0;   // a short name is one piece
      kids.push(cut ? mk("pbf-a", file.slice(0, cut)) : mk("pbf-a", file), ...(cut ? [mk("pbf-b", file.slice(cut))] : []));
    }
    c.replaceChildren(...kids);
  }
  /** the chip: number, kind, file; the text is rewritten only when it changed @param {Pannello} p */
  function paintChip(p) {
    const b = host(), c = b && b.querySelector(".pbchip"); if (!b || !c) return;
    const l = label(p), txt = [l.n, l.kind, l.shown].filter(Boolean).join(" · "), name = [l.kind, l.file].filter(Boolean).join(" · ");
    if (c.textContent !== txt || !c.firstElementChild) chipText(/** @type {HTMLElement} */ (c), [l.n, l.kind].filter(Boolean).join(" · "), l.shown);
    /** @type {HTMLElement} */ (c).title = (l.file ? [l.n, l.kind, l.file].filter(Boolean).join(" · ") + "\n" : "") + T("pbar.chip.title");   // the whole name stays readable in the tooltip when the chip cuts it
    b.setAttribute("aria-label", T("pbar.aria", { n: l.n, name }));
    const pair = p.el.dataset.pair; if (pair) b.dataset.pair = pair; else delete b.dataset.pair;
    if (said !== txt) { if (said) live(T("pbar.say", { n: l.n, name })); said = txt; }
  }
  /** one tab stop: the first enabled tool takes it, the arrows move it (APG toolbar) */
  const tools = () => /** @type {HTMLElement[]} */ ([...(host()?.querySelectorAll(SEL) || [])].filter(t => !t.hidden && !(/** @type {HTMLButtonElement} */ (t)).disabled && (more || !t.hasAttribute("data-pm"))));
  const rove = (/** @type {HTMLElement | null} */ cur) => { const l = tools(), c = cur && l.includes(cur) ? cur : l[0]; host()?.querySelectorAll(SEL).forEach(t => { /** @type {HTMLElement} */ (t).tabIndex = t === c ? 0 : -1; }); };
  /** the bottom sheet with every tool (phone only) opens or closes; the focus goes to its first tool, or back to «More» @param {boolean} v @param {boolean} [back] */
  function setMore(v, back) {
    const b = host(); if (!b) return; more = v && PHONE.matches;
    if (more) b.dataset.more = "1"; else delete b.dataset.more;
    const mb = /** @type {HTMLElement | null} */ (b.querySelector(".pbmore")), sc = /** @type {HTMLElement | null} */ (b.querySelector(".pbscrim"));
    mb?.setAttribute("aria-expanded", String(more)); if (sc) sc.hidden = !more;
    if (more) { const t = tools().find(x => x !== mb); if (t) { rove(t); t.focus(); } } else if (back && mb) { rove(mb); mb.focus(); }
  }
  /** phone: the first ROW tools of the kind (PRI) stay in the row in that order (CSS order from --po), the others get data-pm and live in the sheet; wide: nothing is marked @param {Pannello} p */
  function phone(p) {
    const b = host(); if (!b) return;
    const ph = PHONE.matches, all = /** @type {HTMLElement[]} */ ([...b.querySelectorAll(".pbtools [data-a]")]), mb = /** @type {HTMLElement | null} */ (b.querySelector(".pbmore"));
    b.classList.toggle("phone", ph);
    // Keep the chart menu outside the scrolling tools. Phones reserve the right edge for Tools.
    const trigger = b.querySelector(".pbmenu"), strip = b.querySelector(".pbrow");
    if (trigger && strip) {
      if (ph && strip.previousElementSibling !== trigger) strip.before(trigger);
      if (!ph && strip.nextElementSibling !== trigger) strip.after(trigger);
    }
    // The spectrum readout takes extra space. Keep fit and XIC beside the menu, with the ruler in Tools.
    const slots = p.type === "spec" ? 2 : ROW;
    const row = ph ? (PRI[p.type] || ["fit", "dl"]).map(i => all.find(t => t.dataset.a === i && !t.hidden)).filter(Boolean).slice(0, slots) : [];
    for (const t of all) { const i = row.indexOf(t); t.toggleAttribute("data-pm", ph && i < 0); if (ph && i >= 0) t.style.setProperty("--po", String(i)); else t.style.removeProperty("--po"); }
    if (mb) mb.hidden = !(ph && all.some(t => t.hasAttribute("data-pm") && !t.hidden));
    if (more && (!ph || (mb && mb.hidden))) setMore(false);
    end();
  }
  /** Wide: when the tools do not fit, the row (.pbrow) scrolls on its own and a button after it moves it to the hidden tools, and back once the last one shows. With room for everything .pbrow has no box.
   *  The button is no toolbar stop: the arrow keys already bring every tool into view. The button goes only when the row, laid out without it, really fits (`fits`): the chip takes a share of the width that grows without it, and with a large text
   *  an estimate said «fits» at widths where it did not, so the button came and went at every frame. */
  function end() {
    const b = host(), w = b?.querySelector(".pbrow"), x = /** @type {HTMLElement | null | undefined} */ (b?.querySelector(".pbend")); if (!b || !w || !x) return;
    const pinned = b.querySelector(".pbmenu")?.getBoundingClientRect().width || 0;
    const show = (/** @type {boolean} */ on) => { x.hidden = !on; b.classList.toggle("over", on); }, long = () => b.scrollWidth > b.clientWidth + 1;
    const fits = () => { const at = w.scrollLeft; show(false); if (!long()) return true; show(true); w.scrollLeft = at; return false; };
    const over = !PHONE.matches && (x.hidden ? long() : w.scrollWidth + pinned + 28 > b.clientWidth || !fits());
    if (x.hidden === over) show(over);
    if (!over) return;
    const d = w.scrollLeft + w.clientWidth >= w.scrollWidth - 2 ? "-1" : "1", t = T(d === "1" ? "pbar.end" : "pbar.start");
    if (x.dataset.d !== d) { x.dataset.d = d; x.innerHTML = chevron(+d); x.title = t; x.setAttribute("aria-label", t); }
  }
  /** the bar for the panel p (null: the hint) */
  function render(/** @type {Pannello | null} */ p) {
    const b = host(); if (!b) return;
    shown = p; said = p ? said : ""; more = false; delete b.dataset.more;
    if (!p) { hintXic = scanOk(); b.innerHTML = h`<span class="pbhint">${T("pbar.hint")}</span>${raw(hintXic ? `<button type="button" class="bt pbxic" data-a="xic">${T("ctx.chrom.xic")}</button>` : "")}`; const x = b.querySelector(".pbxic"); if (x) x.onclick = () => AZIONI.run("data.xic", { view: "data", p: null }); b.setAttribute("aria-label", T("pbar.aria.none")); delete b.dataset.pair; return; }
    b.innerHTML = h`<span class="pbrow"><span class="pbchip" title="${T("pbar.chip.title")}"></span><span class="pbtools" id="pbtools"></span></span><button type="button" class="bt pbmore" hidden aria-expanded="false" aria-controls="pbtools" title="${T("pbar.more.title")}">${T("pbar.more")}</button><button type="button" class="bt pbend" hidden tabindex="-1"></button><div class="pbscrim" hidden></div>`;
    if (["chrom", "xic", "mrm", "spec"].includes(p.type)) {
      const open = document.createElement("button");
      open.type = "button"; open.className = "bt pbmenu"; open.textContent = "⋯";
      open.title = T("ctx.more"); open.setAttribute("aria-label", open.title);
      open.setAttribute("aria-haspopup", "menu"); open.setAttribute("aria-controls", "ctx");
      open.onkeydown = e => {
        if (e.key !== " " && e.key !== "Enter") return;
        e.preventDefault(); e.stopPropagation();
        if (!e.repeat) open.click();
      };
      open.onclick = e => { e.stopPropagation(); open.focus({ preventScroll: true }); kbdMenu(p); };
      b.querySelector(".pbrow")?.after(open);
    }
    AZIONI.bar({ view: p.type, p }, /** @type {HTMLElement} */ (b.querySelector(".pbtools")), GRP);
    paintChip(p); AZIONI.refresh({ view: p.type, p }); paint(p); rove(null);
    read(p, undefined);
  }
  /** the reading at the right of the chip: the pointer over the chart of the shown panel (r = {t, v}), else the cursor line (undefined: the cursor; null: the pointer left). True when the bar shows it @param {Pannello} p @param {{ t: string, v: string } | null | undefined} r */
  function read(p, r) {
    const b = host(); if (!b || p !== shown) return false;
    if (r) hov = true; else if (r === null) hov = false;
    let e = /** @type {HTMLElement | null} */ (b.querySelector(".pbread"));
    if (r === undefined && hov) return true;
    let txt = "", cur = false;
    if (r) txt = T("pbar.read", { t: T("hov.time", { v: r.t }), v: r.v }).replace(/ · $/, "");
    else if (p.cur != null && p._a?.hov && p._a.X && p.cur >= p._a.x0 && p.cur <= p._a.x1) {
      // the cursor reading has no «Cursor» word: the line on the chart says it
      const q = p._a.hov(p._a.X(p.cur), 0); if (q?.bar) { cur = true; txt = T("pbar.read", { t: T("hov.time", { v: q.bar.t }), v: q.bar.v }).replace(/ · $/, ""); }
    }
    if (!txt) { e?.remove(); return false; }
    if (!e) { e = document.createElement("span"); e.className = "pbread"; e.setAttribute("role", "status"); e.setAttribute("aria-live", "off"); b.querySelector(".pbchip")?.after(e); }
    if (e.textContent !== txt) e.textContent = txt;
    e.classList.toggle("cur", cur); e.title = cur ? T("pbar.read.cur.title") : T("pbar.read.title");
    return true;
  }
  /** follows E.active: the first panel when none is; the bar is rebuilt only when the selected panel changes */
  function sync() {
    for (const q of E.panels) dots(q);
    let p = E.active && E.panels.includes(E.active) && E.active.el ? E.active : null;
    if (!p) { const q = first(); if (q) { setActive(q); return; } }
    if (p !== shown || !host()?.firstElementChild || (!p && hintXic !== scanOk())) render(p); else if (p) { paintChip(p); rove(/** @type {HTMLElement | null} */ (document.activeElement)); }
  }
  const later = () => { if (!raf) raf = FRAME.next(() => { raf = 0; sync(); }); };
  /** first paint: the bar is shown and follows E.active */
  function start() {
    const b = host(); if (!b) return;
    b.hidden = false; sync();
    // --pbh: the sticky bar's height, so a control scrolled into view stops below it (app.css scroll-padding)
    // --tbh: the height of the sticky tools row above it (back, file, + panels, Method), so the panel bar sticks right under it and scrolled controls stop below both
    const t = document.getElementById("tools"), root = document.documentElement.style;
    const size = () => { const th = t && t.offsetParent ? Math.ceil(t.getBoundingClientRect().height) + 4 : 0; root.setProperty("--tbh", th + "px"); root.setProperty("--pbh", (b.offsetParent ? b.offsetHeight + 6 + th : 0) + "px"); };
    FRAME.ro(b, () => { size(); end(); }); b.addEventListener("scroll", end, { passive: true, capture: true }); if (t) FRAME.ro(t, size);
  }
  const key = (/** @type {KeyboardEvent} */ e) => {   // arrows, Home and End move inside the bar (one Tab stop)
    const l = tools(), i = l.indexOf(/** @type {HTMLElement} */ (document.activeElement)); if (i < 0 || /SELECT/.test(document.activeElement?.tagName || "")) return;
    const j = e.key === "ArrowRight" ? (i + 1) % l.length : e.key === "ArrowLeft" ? (i + l.length - 1) % l.length : e.key === "Home" ? 0 : e.key === "End" ? l.length - 1 : -1;
    if (j < 0) return; e.preventDefault(); rove(l[j]); l[j].focus(); l[j].scrollIntoView({ block: "nearest", inline: "nearest" });      // the focus alone leaves a half hidden tool where it is
  };
  host()?.addEventListener("keydown", key);
  host()?.addEventListener("click", e => {   // «More» opens the sheet, a tool used in it closes it, a tap outside closes it
    const t = /** @type {Element} */ (e.target);
    const x = /** @type {HTMLElement | null} */ (t.closest(".pbend")), w = host()?.querySelector(".pbrow");
    if (x && w) w.scrollTo({ left: x.dataset.d === "1" ? w.scrollLeft + w.clientWidth * .7 : 0, behavior: matchMedia("(prefers-reduced-motion:reduce)").matches ? "auto" : "smooth" });
    else if (t.closest(".pbmore")) setMore(!more, true); else if (t.closest(".pbscrim")) setMore(false, true); else if (more && t.closest(".pbtools [data-a]") && !t.closest("select")) setMore(false);
  });
  PHONE.addEventListener("change", () => { if (shown) phone(shown); });
  /** the focus into the bar (key Shift+P): the tool that holds the tab stop, or the bar itself when it has none */
  function focusBar() {
    const b = host(); if (!b || !b.offsetParent) return;
    const l = tools(), t = l.find(x => x.tabIndex === 0) || l[0];
    if (t) { rove(t); t.focus(); } else { b.tabIndex = -1; b.focus(); }
  }
  AZIONI.register({ id: "pbar.focus", group: "view", views: ["*"], menu: false, iconKey: "side", shortcut: { key: "p", shift: true, where: "view", label: "scorc.pbar" }, name: () => T("scorc.pbar"), tip: () => T("scorc.pbar.tip"), available: () => !!host()?.offsetParent, run: focusBar });
  // Esc in the bar (not while a panel is expanded: Esc then collapses it): the sheet closes first, then the focus goes back to the chart of the selected panel
  ESC.registra({ id: "pbar", prio: 25, aperto: () => !document.querySelector(".pnl.max") && (more || !!host()?.contains(document.activeElement)), chiudi: () => { if (more) setMore(false, true); else { const c = E.active?.cv; if (c) c.focus(); } } });
  // a new panel joins as a child of #dpanels: its dot chips and the selection follow
  { const st = document.getElementById("dpanels"); if (st) new MutationObserver(() => later()).observe(st, { childList: true }); }
  document.addEventListener("focusin", e => {   // focus inside a panel selects it
    const el = /** @type {Element} */ (e.target).closest?.(".pnl"); if (!el) return;
    const q = E.panels.find((/** @type {Pannello} */ x) => x.el === el); if (q && q !== E.active) setActive(q);
  });
  /** the row of tools while the bar shows p (null: it shows another panel or none) @param {Pannello} p */
  const tools_ = p => p === shown ? host()?.querySelector(".pbtools") || null : null;
  window.PBAR = { read, sync, focus: focusBar, dots, paint, tools: tools_, btn: (/** @type {Pannello} */ p, /** @type {string} */ id) => /** @type {HTMLElement | null} */ (tools_(p)?.querySelector(`[data-a="${id}"]`) || null), height: () => (host() && !host()?.hidden ? host()?.offsetHeight || 0 : 0) };
  start();
})();
