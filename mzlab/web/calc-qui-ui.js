// @ts-check
// @ts-strict
"use strict";
// The page side of «What can this number be?»: ONE view component (choices row + groups of candidates) mounted in the three places that show it
// (under the m/z calculator, the Adducts panel, the Neutral losses panel), all fed by calc-qui.js and drawn by calc-qui-html.js.
// Public: CALCQUI.open(n) opens the calculator on a number (the spectrum ruler uses it). Classic script, after calc-addotti.js and liste.js.

(() => {
  const Q1 = (/** @type {string} */ s) => /** @type {HTMLElement | null} */ (document.querySelector(s));
  const H = CALCQUIHTML, DEBOUNCE = 90;
  // controls: only the choices row (tolerance, unit, optionally no polarity), no groups: `change` runs at every change of the shared choices (the Known contaminants panel looks its own table up);
  // ctl: the choices row (null: the view follows a row drawn by another view of the same page); flat: no fold around the groups (a tab already names them); combos: only the pairs and repetitions of losses (the single ones light up in the list); pick: the view keeps only these groups/items
  /** @typedef {{ ctl: HTMLElement | null, out: HTMLElement, idp: string, controls?: boolean, noPol?: boolean, change?: () => void, quiet?: boolean, catalogue?: boolean, numOnly?: boolean, flat?: boolean, combos?: boolean, arg: () => { text: string, ans: number }, groups?: string[], pick?: (gs: CqGroup[]) => CqGroup[], after?: (a: any, gs: CqGroup[]) => void }} CqCfg */
  /** @typedef {{ cfg: CqCfg, open: Set<string>, all: Set<string>, more: boolean, diffs: boolean, delta: string, seq: number, timer: number, tab: any, formula: string }} CqView */
  const views = /** @type {CqView[]} */ ([]);
  const prune = () => { for (let i = views.length - 1; i >= 0; i--) if (!(views[i].cfg.controls ? views[i].cfg.ctl : views[i].cfg.out)?.isConnected) views.splice(i, 1); };      // a panel redrawn leaves its old view behind
  const memo = /** @type {Map<string, number>} */ (new Map());
  const mass = (/** @type {string} */ f) => { const c = memo.get(f); if (c != null) return c; const m = QQQRef.massOf(f); if (!Number.isNaN(m)) memo.set(f, m); return m; };

  // resolution and polarity follow the files shown (negative only = ESI-, both kinds = both); a file is high resolution when its profile says so, and the instrument names the reason
  const files = () => (typeof E !== "undefined" ? E.files.filter((/** @type {any} */ f) => !f.gone) : []);
  const filesMode = () => {
    const fs = files();
    if (!fs.length) return null;
    const hf = window.HR ? fs.find((/** @type {any} */ f) => HR.isHr(f, 1) || HR.isHr(f, 2)) : null, f = hf || fs[0], p = f.prof1 || {};
    return { hr: !!hf, name: String(f.instrument || (p.an && p.an !== "?" ? p.an : "") || f.label || f.file || "") };
  };
  CALCQUI.follow(filesMode, () => { const n = files().some((/** @type {any} */ f) => f.polarity === "negative"), p = files().some((/** @type {any} */ f) => f.polarity === "positive"); return n && p ? 0 : n ? -1 : 1; });
  CALCQUI.load();

  /** @param {boolean} lists only a typed m/z looks in the lists (CALCQUI.lists): the empty panel at boot must not fetch the 700 KB contaminant lists */
  async function deps(lists) {
    const L = lists && window.LISTE;
    if (L) await LISTE.ready();                                                               // each numeric render asks again: a failed read is retried (liste.js)
    return { idx: L ? LISTE.ensure() : null, find: LISTE.find, findNominal: LISTE.findNominal, table: CALCADD.table, mass, losses: LOSSES, lossCombos };
  }
  /** @param {CqView} v */
  function options(v) {
    const t = v.cfg.arg();
    return CALCQUI.opts(CALCQUI.arg(t.text, t.ans));
  }

  /** Draws the groups of the view for its argument (the newest call wins). @param {CqView} v */
  async function render(v) {
    const my = ++v.seq, t = v.cfg.arg();
    await CALCQUI.read(t.text, t.ans);                                                        // the reader says what the field holds (calcola.js, read/1); the lines below take it from there
    if (my !== v.seq) return;
    if (v.cfg.controls) { sync(v); return; }
    const o = { ...options(v), delta: v.delta }, a = { ...CALCQUI.arg(t.text, t.ans), catalogue: !!v.cfg.catalogue };
    if (v.cfg.idp === "calc" && docked()) {                                                   // docked in the Adducts & losses page: the lists under it answer; only the line on how a formula was read stays
      v.cfg.out.innerHTML = "";
      if (a.kind === "formula") {
        // Only the sidebar needs the difference catalogue. Do not delay the interpretation until that request completes.
        const tab = await CALCADD.table(a.text, "", "", "");
        if (my === v.seq && v.cfg.arg().text.trim() === a.text) interpreted(a.text, tab.formula);
      }
      return;
    }
    sync(v);                                                                                  // the detected resolution (text and tolerance) follows what is typed
    if (v.cfg.numOnly && a.kind !== "num" || v.cfg.quiet && !v.cfg.catalogue && a.kind === "none") {      // a panel with its own field and no default table stays empty until something is typed
      v.cfg.out.innerHTML = "";
      if (v.cfg.after) v.cfg.after(a, []);
      return;
    }
    const dp = await deps(a.kind === "num");
    let gs = await CALCQUI.groups(a, o, dp);
    if (my !== v.seq) return;
    if (o.delta !== v.delta) { later(v); return; }  // the catalogue field changed while its table was being read
    if (v.cfg.groups) gs = gs.filter(g => /** @type {string[]} */ (v.cfg.groups).includes(g.id));
    if (v.cfg.pick) gs = v.cfg.pick(gs);
    if (v.cfg.combos) gs = gs.filter(g => g.id === "losses").map(g => { const items = g.items.filter((/** @type {Bag} */ x) => x.kind !== "single"); return { ...g, items, n: items.length }; }).filter(g => g.n > 0);
    const ad = gs.find(g => g.id === "adducts");
    v.tab = ad ? ad.tab : null; v.formula = ad && /** @type {Bag} */ (ad).formula ? ad.tab.formula || "" : "";
    v.diffs = v.open.has("diff");
    // Tab can reach the table while a polarity change is pending. Check focus only at replacement time.
    const out = v.cfg.out, active = document.activeElement;
    const restore = active && out.contains(active) && [".cadd-wrap", ".cadd-more:not(.cq-all)"].find(sel => active.matches(sel));
    out.innerHTML = H.groupsHtml(gs, o, v, { formula: a.kind === "formula", flat: !!v.cfg.flat });
    if (restore) {
      const next = out.querySelector(restore);
      if (next instanceof HTMLElement) next.focus();
    }
    if (v.cfg.catalogue && v.cfg.quiet && !v.cfg.out.innerHTML.trim()) v.cfg.out.innerHTML = /** @type {any} */ (window).EMPTYLEAF("empty.adducts");     // a panel with nothing to list shows the quiet leaf
    if (v.cfg.after) v.cfg.after(a, gs);
  }
  const later = (/** @type {CqView} */ v) => { clearTimeout(v.timer); v.timer = window.setTimeout(() => render(v).catch(e => { v.cfg.out.innerHTML = h`<p class="muted">${e && e.message || ""}</p>`; }), DEBOUNCE); };

  /** The choices row of a view follows the shared choices. @param {CqView} v */
  function sync(v) {
    const o = options(v), c = v.cfg.ctl;
    if (!c) return;
    const put = (/** @type {string} */ id, /** @type {string} */ val) => { const i = /** @type {HTMLInputElement | null} */ (c.querySelector("#" + v.cfg.idp + id)); if (i && document.activeElement !== i) i.value = val; };
    c.querySelectorAll(".cq-ctl [data-p]").forEach(b => { const on = +(b.getAttribute("data-p") || 0) > 0 ? o.pol !== -1 : o.pol !== 1; b.classList.toggle("on", on); b.setAttribute("aria-pressed", String(on)); });
    c.querySelectorAll(".cq-ctl [data-u]").forEach(b => { const on = b.getAttribute("data-u") === o.unit; b.classList.toggle("on", on); b.setAttribute("aria-pressed", String(on)); });
    const cc = c.querySelector(".cq-ctl"); if (cc) { cc.setAttribute("data-mode", o.hr ? "hr" : "lr"); cc.setAttribute("data-src", o.mode.src); cc.setAttribute("data-name", o.mode.name || ""); }
    put("tol", String(o.tol));
  }

  /** @param {CqCfg} cfg */
  function mount(cfg) {
    prune();
    const v = /** @type {CqView} */ ({ cfg, open: new Set(), all: new Set(), more: false, diffs: false, delta: "", seq: 0, timer: 0, tab: null, formula: "" });
    views.push(v);
    if (cfg.ctl) bindCtl(v, cfg.ctl);
    if (!cfg.controls) bindOut(v);
    sync(v); if (!cfg.controls) later(v);
    return v;
  }
  /** The choices row of a view. @param {CqView} v @param {HTMLElement} ctl */
  function bindCtl(v, ctl) {
    const cfg = v.cfg;
    ctl.innerHTML = H.ctrlHtml(cfg.idp, { ...options(v), noPol: !!cfg.noPol });
    const set = (/** @type {Partial<CqState>} */ p) => CALCQUI.set(p), tolKey = () => options(v).unit;
    ctl.addEventListener("click", ev => {
      const b = /** @type {HTMLElement} */ (ev.target).closest("button");
      if (!b) return;
      if (b.dataset.p) set({ pol: CALCQUI.polToggle(options(v).pol, +b.dataset.p > 0 ? 1 : -1) });
      else if (b.dataset.u === "da" || b.dataset.u === "ppm") set({ unit: { ...CALCQUI.st.unit, [options(v).hr ? "hr" : "lr"]: b.dataset.u } });         // remembered for this resolution mode only
    });
    ctl.addEventListener("focusin", ev => { const i = /** @type {HTMLInputElement} */ (ev.target); if (i.id === cfg.idp + "tol") i.value = "" + options(v).tol; });   // sync skips a focused field
    ctl.addEventListener("input", ev => {
      const i = /** @type {HTMLInputElement} */ (ev.target);
      if (i.id === cfg.idp + "tol") set({ [tolKey()]: i.value });
    });
  }

  /** Clicks inside the groups: folds, details of a loss, XIC of an adduct, the difference typed by hand. @param {CqView} v */
  function bindOut(v) {
    const out = v.cfg.out;
    out.addEventListener("click", ev => {
      const el = /** @type {HTMLElement} */ (ev.target), more = el.closest(".cadd-more"), x = /** @type {HTMLElement | null} */ (el.closest(".cxic")), lb = el.closest(".cq-lb");
      if (more && more.classList.contains("cq-all")) {
        const g = more.getAttribute("data-g") || ""; if (v.all.has(g)) v.all.delete(g); else v.all.add(g);
        render(v).then(() => { const nb = out.querySelector(`.cq-all[data-g="${g}"]`); if (nb instanceof HTMLElement) nb.focus(); });
      } else if (more) {
        v.more = more.getAttribute("aria-expanded") !== "true";
        render(v).then(() => { const nb = out.querySelector(".cadd-more:not(.cq-all)"); if (nb instanceof HTMLElement) nb.focus(); });
      } else if (lb) {
        const d = /** @type {HTMLElement} */ (document.getElementById(lb.getAttribute("aria-controls") || ""));
        if (d) { d.hidden = !d.hidden; lb.setAttribute("aria-expanded", String(!d.hidden)); }
      } else if (x && v.tab) openXicOf(v, +(x.dataset.i || 0));
    });
    out.addEventListener("toggle", ev => {
      // the catalogue of differences of a formula has its own key: the «diff» group of a number opens by itself and must not open this one
      const d = /** @type {HTMLDetailsElement} */ (ev.target), g = d.dataset.g || (d.id === "cadd-diffs" ? "catdiff" : "");
      if (!g) return;
      if (d.open) { v.open.add(g); v.open.delete("-" + g); } else { v.open.delete(g); v.open.add("-" + g); }
    }, true);
    out.addEventListener("input", ev => {
      const i = /** @type {HTMLInputElement} */ (ev.target);
      if (i.id !== "cadd-delta") return;
      const delta = v.delta = i.value.trim();
      const o = options(v);
      CALCADD.table("", "", String(CALCQUI.ppmFor(o, 400, true)), delta).then(r => { const d = out.querySelector("#cadd-dres"); if (d && i.isConnected && delta === v.delta) d.innerHTML = CALCADDHTML.deltaHtml(r); }).catch(() => { /* the field is the student's: keep what is shown */ });
    });
  }
  /** @param {CqView} v @param {number} i */
  function openXicOf(v, i) {
    const r = v.tab.rows[i], f = v.formula;
    if (v.cfg.idp === "calc") Q1("#calcdlg") && /** @type {any} */ (Q1("#calcdlg")).close();
    const panel = [...tabPanels()].reverse().find((/** @type {any} */ q) => q.type === "xic") || null;
    // the adducts the XIC window knows travel with the formula; the others as the m/z of the table
    openXic(panel, XIC_ADDUCTS.includes(r.n) && f ? { formula: f, adduct: r.n } : { mz: r.mz5 });
  }

  CALCQUI.onChange(() => { prune(); views.slice().forEach(v => { sync(v); if (v.cfg.controls) { if (v.cfg.change) v.cfg.change(); } else later(v); }); });

  const docked = () => { const d = Q1("#calcdlg"); return !!d && d.classList.contains("sb-docked"); };
  /** Opens «what can this number be?» on a number: in the drawer the Adducts & losses page (group «diff»: the Adducts tab with the differences open, otherwise
   * the Neutral losses), elsewhere the floating calculator. @param {number | string} n @param {{ group?: string }} [opt] */
  function open(n, opt = {}) {
    const dlg = Q1("#calcdlg");
    if (window.BARRA && CALCQUI.search) { CALCQUI.search(n, opt.group === "diff" ? "adducts" : "losses", { open: opt.group }); return; }
    if (window.BARRA && BARRA.isDataView()) BARRA.setTab("calc"); else if (dlg && dlg.hidden && window.calcToggleFloat) window.calcToggleFloat();
    const inp = /** @type {HTMLInputElement | null} */ (Q1("#calcin"));
    if (!inp) return;
    inp.value = String(n); CALC.fresh = true;
    const v = views.find(x => x.cfg.idp === "calc");
    if (v && opt.group) { v.open.add(opt.group); v.open.delete("-" + opt.group); }
    calcRun();
  }

  function interpreted(/** @type {string} */ input, /** @type {string | null} */ f) {
    const sum = Q1("#calcsum");
    if (sum) sum.innerHTML = f && input.replace(/\s+/g, "") !== f ? I18N.t("calc.interpreted", { formula: fmtFormula(f) }) : "";
  }

  // the calculator's own: the argument is its field (or the RESULT of the operation in it), the line under it says how a formula was read
  const calc = mount({
    ctl: /** @type {HTMLElement} */ (Q1("#calcctl")), out: /** @type {HTMLElement} */ (Q1("#calcout")), idp: "calc",
    arg: () => ({ text: /** @type {HTMLInputElement} */ (Q1("#calcin")).value, ans: CALC.ans }),
    after: (a, gs) => {
      if (a.kind !== "formula") return;
      const ad = gs.find(g => g.id === "adducts");
      interpreted(a.text, ad ? ad.tab.formula : null);
    },
  });
  /** `sync` for a caller outside: the reader has read the field first. @param {CqView} v */
  async function syncRead(v) { const t = v.cfg.arg(); await CALCQUI.read(t.text, t.ans); sync(v); }
  Object.assign(CALCQUI, { mount, open, views, sync: syncRead, render, later, calc });
})();
