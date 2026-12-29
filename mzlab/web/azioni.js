// @ts-strict
"use strict";
// Registry of the actions of the panels (format actions/1): every entry of the right-click menu, of the bar of a panel and of the command palette is one action.
// A panel composes its menu with AZIONI.forContext(c): the actions of its view, in the order of the groups; one the open files cannot do (`needs`) is grey with the reason.
// c = the context of the request: { view: "map" | "map3d" | ..., p: the panel, ... } plus what the module that registered the action needs (the map passes its adapter).
// Classic script, loaded after esperimenti.js; the modules register their actions in their own files (mappa.js for the RT x m/z map).
/**
 * @typedef {{ view: string, [k: string]: any }} Context
 * @typedef {{ id: string, group: string, views: string[], iconKey?: string, menu?: boolean, barra?: boolean,
 *   visible?: (c: Context) => boolean, available?: (c: Context) => boolean, checked?: (c: Context) => boolean,
 *   name?: (c: Context) => string, aria?: (c: Context) => string, menuLabel?: (c: Context) => string, tip?: (c: Context) => string, svg?: (c: Context) => string,
 *   needs?: string | ((c: Context) => string), asks?: "delete" | "send", shortcut?: Shortcut, run?: (c: Context) => any, order?: number, doubleClick?: (c: Context) => boolean, doubleClickOrder?: number, rows?: (c: Context) => Row[], [k: string]: any }} Action
 * @typedef {{ key?: string, code?: string, mod?: boolean, alt?: boolean, shift?: boolean, where: "chart" | "view", label?: string }} Shortcut
 *   key = `e.key` (lower case); code = `e.code` (Alt+1-3); mod = Ctrl, ⌘ on the Mac; where = "chart": focus on a chart, "view": anywhere; label = i18n key
 * @typedef {{ name: string, aria?: string, tip?: string, check?: boolean | null, dim?: boolean, info?: boolean, icon?: string, run: () => any }} Row
 * @typedef {{ id: string, label: string, aria: string, tip?: string, icon?: string, check: boolean | null, dim: boolean, off: boolean, fn: () => any, fila?: string, soloIcona?: boolean, sub?: () => any[] }} MenuEntry
 */
// an entry not available now (`off`, set by AZIONI.forContext) is not shown at all; a separator left first, last or doubled by that goes too
/** @param {any[]} items */
const cleanMenu = items => {
  const out = /** @type {any[]} */ ([]);
  for (let it of items) {
    if (it !== "-" && it.fila) { const f = it.fila.filter((x) => !x.off); if (!f.length) continue; it = { ...it, fila: f }; }
    else if (it !== "-" && it.off) continue;
    if (it === "-" && (!out.length || out[out.length - 1] === "-")) continue;
    out.push(it);
  }
  if (out[out.length - 1] === "-") out.pop();
  return out;
};
/** @param {string} state */
const pendingTools = state => ({ trace: state, scans: state, hr: state, transitions: state, uv: state, uvMap: state, level: null });
// The trace decides whether the panel can use mass scans, transitions or a UV spectrum.
/** @param {MzFile} f @param {any} p @param {number} defaultLevel
 * @param {any} row @param {any[]} [rows] */
function traceTools(f, p, defaultLevel, row, rows) {
  const family = row?.family;
  const uv = row ? family === "uv" : !!(p?.uv || p?.kind === "pda" || p?.mapKind === "pda" || p?._a?.pda || (ESP.traces(f) && f.pda && !p?.kind));
  const aux = row ? family === "an" : !!p?.kind && isAnalog(p.kind);
  if (!row && aux && p.kind !== "reg" && !analogOf(f, p.kind)) return pendingTools("unavailable");
  if (!row && uv && !f.pda) return pendingTools("unavailable");
  const transitions = row ? family === "sim" || family === "srm" : !uv && !aux && (ESP.mrm(p || {}) || (!ESP.scans(f) && !ESP.traces(f)));
  // channels/1 marks even a scan-backed TIC and BPC as having no spectra. Match CANALI.albero.
  const scanFile = rows ? rows.some((/** @type {{family: string}} */ x) => ["ms", "dd", "bpc"].includes(x.family)) : ESP.voce(f.kind)?.spettri;
  const scans = !uv && !aux && !transitions && (row && family !== "tic" && family !== "bpc" ? row.has_spectra : scanFile);
  const level = scans ? row?.ms_level || defaultLevel : null;
  /** @param {boolean} ok */
  const state = ok => ok ? "available" : "unsupported";
  const matrix = uv && f.pda;
  return { trace: "available", level, scans: state(scans), hr: state(scans && HR.isHr(f, level)),
    transitions: state(transitions), uv: state(uv && (row ? row.has_spectra : f.pda)),
    uvMap: matrix && f._pdaMap === undefined ? "unavailable" : matrix && f._pdaMap === null ? "loading" : state(matrix && f._pdaMap) };
}
// What the open files allow, ONE table for every button and entry that needs it (the bar and its menus, Search, the panel bar, the right-click menu, the work-area bar):
// need -> [i18n key of the reason, test]. A command the files cannot do stays in its place, grey (aria-disabled), with the reason as its tooltip; it never hides or fails.
const NEEDS = (() => {
  const G = /** @type {any} */ (globalThis);
  const files = (/** @type {string} */ t) => (typeof tabFiles === "function" ? tabFiles(t).length > 0 : true);
  // Spectrum contexts use k = 0 for the cursor. Only the spectrum itself names its file.
  // A trace under the pointer wins over the selection. For the bar prefer the selection if drawn.
  /** @param {Context} [c] @returns {MzFile | undefined} */
  function panelFile(c) {
    if (!c || typeof E === "undefined") return;
    const p = c.p;
    if (c.view === "spec") return E.files[p?.k];
    const k = c.k ?? p?.k;
    if (k != null) return E.files[k];
    if (!p?._a?.sr) return E.files[E.cur];
    const drawn = plotFiles(p).filter(f => !f.gone);
    return drawn.find(f => f.k === E.cur) ?? drawn[0];
  }
  /** @param {Context | undefined} c @param {MzFile} f */
  const scanLevel = (c, f) => (c?.view === "spec" ? c.p?.level : c?.p?.flv) ?? f.lv ?? 1;
  // Resolve on demand so changing a filter, removing a sibling or undoing removal needs no invalidation.
  /** @param {Context} [c] @param {MzFile} [f] */
  function capabilities(c, f = panelFile(c)) {
    if (!f || f.gone) return null;
    const level = scanLevel(c, f);
    const hr = !!G.HR?.isHr(f, level), hrProduct = level > 1 ? hr : !!G.HR?.isHr(f, 2);
    const product = f.file && G.DDA?.ms2Item?.(f);
    return { file: f, level, hr, hrProduct, ms2: !!product && !product.gone };
  }
  // Read-only preview for the bench, sidebar and panel-kind menu. No channel loads or PDA probes here.
  // Pass the pointed channel group for a multi-trace panel. A missing selection cannot borrow a sibling's scans.
  /** @param {Context} c @param {string} [group] */
  function sourceTools(c, group) {
    const p = c.p, ks = p?.ks;
    const pinned = c.view !== "spec" && c.k == null && p?.k == null && !p?._a?.sr && ks?.length;
    const f = pinned ? E.files[ks.includes(E.cur) ? E.cur : ks[0]] : panelFile(c);
    if (!f || f.gone) return pendingTools("unavailable");
    if (f._pre) return pendingTools("loading");
    const groups = G.CANALI?.on(p || {}) ? p.channels : null;
    if (group == null && groups?.length > 1) return pendingTools("unavailable");
    const key = group ?? groups?.[0], rows = G.CANALI?.cached(f.k)?.channels;
    if (key != null && !rows) return pendingTools("loading");
    const row = key == null ? null : G.CANALI.find(f.k, key);
    if (key != null && !row) return pendingTools("unavailable");

    return traceTools(f, p, scanLevel(c, f), row, rows);
  }
  /** @type {Record<string, [string, (f?: MzFile, c?: Context, action?: Action) => boolean]>} */
  const T = {
    scans: ["why.scans", () => typeof G.hasScanData !== "function" || G.hasScanData()],      // full scan, MS2 or infusion: XIC, chromatogram, spectrum
    chrom: ["why.scans", () => typeof G.hasScanData !== "function" || G.hasScanData() || files("trace")],      // a chromatogram: also of a detector alone (UV, FID)
    full: ["why.full", () => files("full") || typeof tabFiles === "function" && tabFiles("trace").some(f => f.pda && pdaMapOk(f))],                                                 // RT x m/z map
    mrm: ["why.mrm", () => files("mrm")],                                                    // MRM / SIM transitions
    ms2lr: ["why.ms2", () => typeof G.ms2Exps !== "function" || G.ms2Exps().length > 0],     // product-ion spectra of a low-resolution file
    ims: ["why.ims", (f, c) => !!(f || panelFile(c))?.ims],                                  // a mobility for the scans or their points: the ion mobility map
    pixels: ["why.pixels", (f, c) => typeof tabFiles !== "function" || tabFiles(c?.p?.tab).some((/** @type {any} */ x) => x.vis && x.pixels)],      // the scans say their place on the sample: the image of an ion
    msn: ["why.msn", () => !G.INF || !G.INF.hasTree || G.INF.hasTree(typeof E !== "undefined" ? E.files[E.cur] : null)],     // precursor tree of the file shown
    infOne: ["why.infOne", () => !G.INF || !G.INF.single || G.INF.single()],                 // fragmentation graph: one MSn infusion open alone
    grad: ["why.grad", () => typeof lineHere !== "function" || !G.GRADIENTE || !!lineHere((/** @type {any} */ p) => G.GRADIENTE.have(p))],     // gradient over a trace
    press: ["why.press", () => typeof lineHere !== "function" || !G.GRADIENTE || !!lineHere((/** @type {any} */ p) => G.GRADIENTE.pressHave(p) && !isAnalog(p.kind))],      // pressure over a trace
    noEi: ["why.noEi", () => false],                // the integrated peaks are not of an EI (GC-MS) file: «Export for AMDIS» is grey
    peaksNone: ["why.peaksNone", () => false],      // no integrated peak in the chart: «Copy peak list» is grey
    gradHere: ["why.gradHere", () => false], pressHere: ["why.pressHere", () => false],      // the chart's own files (gradiente.js tests the panel, these carry the reason)
    // Identification needs the matching product even with a low-resolution survey and HR products.
    // LR extraction uses the session's ms2Exps.
    lib: ["why.lib", () => !G.LIB || !G.LIB.hasLib || G.LIB.hasLib()],             // a spectral library loaded (as far as the engine said)
    ms2f: ["why.ms2f", (f, c, action) => {
      if (!G.HR) return true;
      const data = capabilities(c, f);
      return !!data && (data.ms2 || (action?.id !== "chrom.identAll" && !data.hr && !data.hrProduct));
    }]
  };
  /** @param {string | undefined | null} need @param {MzFile} [f] @param {Context} [c] @param {Action} [action] */
  const lacks = (need, f, c, action) => { const n = need ? T[need] : null; return !n || n[1](f, c, action) ? "" : I18N.t(n[0]); };
  return { T, lacks, capabilities, sourceTools };
})();
const AZIONI = (() => {
  // the order of the groups in every menu: one table for all the panels
  const GROUPS = ["reset", "value", "ms2", "gen", "extract", "xic", "cont", "tools", "dda", "lib", "link", "lock", "view", "zoom", "disp", "learn", "copy", "help", "ann"];
  /** @type {Action[]} */
  const actions = [];
  /** @param {Action} a */
  function register(a) {
    if (actions.some(v => v.id === a.id)) throw new Error("AZIONI: id already registered: " + a.id);
    if (!GROUPS.includes(a.group)) throw new Error("AZIONI: unknown group " + a.group + " of " + a.id);
    // the icon of the action: its own key, else the table of azioni-icone.js
    if (!a.iconKey && typeof AZIONI_ICONE !== "undefined") a.iconKey = AZIONI_ICONE.POR_ID[a.id];
    actions.push(a);
    return a;
  }
  // the decorative SVG of an action: its own `svg` (the map), else the icon `iconKey` of the table
  /** @param {Action} a @param {Context} c @returns {string} */
  const iconOf = (a, c) => (a.svg ? a.svg(c) : "") || (a.iconKey && typeof AZIONI_ICONE !== "undefined" ? AZIONI_ICONE.svg(a.iconKey) : "");
  /** @param {string} id */
  const get = id => actions.find(v => v.id === id);
  /** @param {Action} a @param {Context} c */
  const shown = (a, c) => (a.views.includes(c.view) || a.views.includes("*")) && (!a.visible || a.visible(c));
  const avail = (/** @type {Action} */ a, /** @type {Context} */ c) => !a.available || a.available(c);
  const why = (/** @type {Action} */ a, /** @type {Context} */ c) => NEEDS.lacks(typeof a.needs === "function" ? a.needs(c) : a.needs, undefined, c, a);
  const ready = (/** @type {Action} */ a, /** @type {Context} */ c) => avail(a, c) && !why(a, c);
  // the actions of the view in the order of the groups (inside a group: `order`, then the order of registration)
  /** @param {Context} c @param {"menu" | "barra" | "all"} [where] */
  function list(c, where = "menu") {
    const l = actions.filter(a => shown(a, c) && (where === "all" || (where === "menu" ? a.menu !== false : a.barra === true)));
    return l.sort((a, b) => GROUPS.indexOf(a.group) - GROUPS.indexOf(b.group) || (a.order || 0) - (b.order || 0) || actions.indexOf(a) - actions.indexOf(b));
  }
  // the entries of the right-click menu (menu() of explore.js), a separator between two groups; an action with `rows` gives several rows, all with its id
  /** @param {Context} c @returns {(MenuEntry | "-")[]} */
  function forContext(c) {
    /** @type {(MenuEntry | "-")[]} */
    const items = [];
    let last = null;
    for (const a of list(c)) {
      if (a.rows) {
        const ok = ready(a, c), rs = a.rows(c);
        if (rs.length && last && a.group !== last) items.push("-");
        if (rs.length) last = a.group;
        rs.forEach(r => items.push({ id: a.id, label: r.name, aria: r.aria || r.name, tip: r.tip, icon: r.icon || iconOf(a, c), check: r.check ?? null, dim: !ok || !!r.dim, off: !ok || (!!r.dim && !r.info), fn: r.run }));
        continue;
      }
      if (last && a.group !== last) items.push("-");
      last = a.group;
      const name = a.name ? a.name(c) : a.id;
      if (a.submenu) { items.push({ id: a.id, label: name, aria: name, icon: iconOf(a, c), check: null, dim: !ready(a, c), off: !ready(a, c), fn: () => {}, sub: () => a.submenu(c) }); continue; }
      const w = why(a, c);      // what the files cannot do stays, grey, the reason as its tooltip; what is missing only now (no peak, no selection) is not shown
      items.push({ id: a.id, label: a.menuLabel ? a.menuLabel(c) : name, aria: a.aria ? a.aria(c) : name, tip: w || (a.tip && a.tip(c)), icon: iconOf(a, c),
        check: a.checked ? a.checked(c) : null, dim: !ready(a, c), off: !w && !avail(a, c), fn: () => run(a.id, c), fila: a.fila, soloIcona: !!a.fila });
    }
    // consecutive entries of the same `fila` share one row of the menu
    return items.reduce((/** @type {any[]} */ out, it) => {
      const prev = out[out.length - 1];
      if (it !== "-" && it.fila) {
        if (prev && prev.fila && prev.fila[0].fila === it.fila) prev.fila.push(it); else out.push({ fila: [it] });
      } else out.push(it);
      return out;
    }, []);
  }
  // the downloads of a view (`download: true`, never in the right-click menu): rows of the download button of the panel, only the available ones
  /** @param {Context} c */
  const downloads = c => list(c, "all").filter(a => a.download && ready(a, c)).map(a => ({ label: a.name ? a.name(c) : a.id, icon: iconOf(a, c), fn: () => run(a.id, c) }));
  /** @param {string} id @param {Context} c */
  function run(id, c) {
    const a = get(id);
    if (a && a.run && shown(a, c) && ready(a, c)) return a.run(c);
  }
  // the double click on a graph: the first available action that claims it (`doubleClick(c)` true), by `doubleClickOrder` (default 5); false when none does
  /** @param {Context} c */
  function doubleClick(c) {
    const l = list(c, "all").filter(a => a.doubleClick && ready(a, c) && a.doubleClick(c)).sort((a, b) => (a.doubleClickOrder ?? 5) - (b.doubleClickOrder ?? 5));
    if (!l.length) return false;
    run(l[0].id, c);
    return true;
  }
  return { format: "actions/1", GROUPS, actions, register, get, list, forContext, downloads, clean: cleanMenu, run, shown, ready, why, lacks: NEEDS.lacks, doubleClick, iconOf };
})();
/** After an entry ran: the press put the focus on the entry, now hidden. It goes back to where the menu was opened, unless the action took it. @param {any} m */
function menuBack(m) {
  const a = document.activeElement, f = m._from;
  if ((!a || a === document.body || m.contains(a)) && f && f !== document.body && f.isConnected && !m.contains(f)) f.focus({ preventScroll: true });
}
// ---- shortcuts: the field `shortcut` of an action, ONE keydown for all of them (the functions are also added to AZIONI)
const KEYS = (() => {
  const { actions, shown, ready, run } = AZIONI;
  const mac = () => /Mac|iPhone|iPad/.test(navigator.platform || navigator.userAgent || "");
  /** The text of a shortcut as the user's system writes it: ⌘O / ⌥1 on the Mac, Ctrl+O / Alt+1 elsewhere. @param {Shortcut} s */
  function keyText(s) {
    const n = String(s.key || "").replace("Arrow", "").replace("Left", "←").replace("Right", "→"), t = s.code ? s.code.replace(/^(Digit|Key)/, "") : n.length > 1 ? n : n.toUpperCase();
    if (mac()) return (s.mod ? "⌘" : "") + (s.alt ? "⌥" : "") + (s.shift ? "⇧" : "") + t;
    return [s.mod ? "Ctrl" : "", s.alt ? "Alt" : "", s.shift ? "Shift" : "", t].filter(Boolean).join("+");
  }
  /** Does this key event press that shortcut? @param {Shortcut} s @param {KeyboardEvent} e */
  function pressed(s, e) {
    if (!!s.mod !== (e.ctrlKey || e.metaKey) || !!s.alt !== e.altKey) return false;
    if (s.code) return e.code === s.code && !!s.shift === e.shiftKey;
    const k = String(s.key || "");
    if (k === "?") return e.key === "?";
    return !e.shiftKey === !s.shift && (e.key || "").toLowerCase() === k.toLowerCase();
  }
  /** The actions with a shortcut for this view, in the order of registration. @param {string} view */
  const withKey = view => actions.filter(a => a.shortcut && (a.views.includes(view) || a.views.includes("*")));
  // the text field or dialog that keeps its own keys
  /** @param {EventTarget | null} t */
  const inTextField = t => !!document.querySelector("dialog[open]:not([data-page])") || !!(t instanceof Element && t.closest("input,textarea,select,[contenteditable='true'],[contenteditable='']"));
  /** The panel whose chart has the focus. @param {EventTarget | null} t */
  const panelOf = t => (typeof E === "undefined" || !(t instanceof Element)) ? null : E.panels.find((/** @type {any} */ q) => q.el && (q.cv === t || q.el === t)) || null;
  /** The context of a key on a chart, Shift+F10 too: the cursor point, or on a spectrum the peak chosen with the arrows, then the one of the XIC button, then the highest visible one. @param {any} p @param {KeyboardEvent} e */
  function chartContext(p, e) {
    const a = p._a, c = /** @type {any} */ ({ view: p.type, p, e, near: null, a, has: false, m: null, lab: "…" });
    if (!a || !a.X) return c;
    let x = p.cur != null && p.cur >= a.x0 && p.cur <= a.x1 ? p.cur : (a.x0 + a.x1) / 2;
    if (p.type === "spec" && a.data && a.data[0]) {
      const d = a.data[0].d; let b = -1; const at = p._pk ? d.mz.indexOf(p._pk.m) : -1;
      for (let i = 0; i < d.mz.length; i++) if (d.mz[i] >= a.x0 && d.mz[i] <= a.x1 && (b < 0 || d.y[i] > d.y[b])) b = i;
      if (b >= 0) { x = d.mz[b]; c.has = true; c.m = x; c.lab = x.toFixed(typeof mzd === "function" ? mzd(p, p.level) : 2); }
      const ch = at >= 0 && d.mz[at] >= a.x0 && d.mz[at] <= a.x1 ? d.mz[at] : window.XICBTN ? XICBTN.chosen(p) : null;
      if (ch != null) { x = ch; c.has = true; c.m = x; c.lab = x.toFixed(typeof mzd === "function" ? mzd(p, p.level) : 2); }
    }
    c.x = x; c.px = a.X(x); c.py = p.cv.getBoundingClientRect().height / 2; c.k = p.type === "spec" ? 0 : typeof nearestFile === "function" ? nearestFile(p, x) : 0;
    return c;
  }
  /** @param {KeyboardEvent} e */
  function onKey(e) {
    if (e.defaultPrevented || e.isComposing || e.repeat || typeof E === "undefined") return;
    if (e.key === "Shift" || e.key === "Control" || e.key === "Alt" || e.key === "Meta") return;
    const combo = e.ctrlKey || e.metaKey || e.altKey;
    if (document.querySelector("dialog[open]:not([data-page])")) return;      // data-page: a part of the Flow page, which stays open behind the other views
    if (!combo && inTextField(e.target)) return;
    // the letters of a chart: only with the focus on it
    const p = combo ? null : panelOf(e.target);
    const view = p ? p.type : (typeof S !== "undefined" && S.view) || "data";
    const c = p ? chartContext(p, e) : { view, p: E.active, e };
    for (const a of withKey(view)) {
      const s = /** @type {Shortcut} */ (a.shortcut);
      if ((s.where === "chart" && !p) || !pressed(s, e) || !shown(a, c) || !ready(a, c)) continue;
      e.preventDefault(); e.stopPropagation(); run(a.id, c); return;
    }
  }
  if (typeof document !== "undefined") document.addEventListener("keydown", onKey);
  return { keyText, pressed, withKey, inTextField, panelOf, chartContext };
})();
Object.assign(AZIONI, KEYS, { menuBack });
