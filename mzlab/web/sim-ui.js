// @ts-check
"use strict";
// SIM files in the interface (engine side: data-channels.md). A SIM file opens as an MRM-kind file whose transitions have a Q1 and no Q3; this module tells the two apart
// (f.sim = number of ions, 0 for MRM), colours overlaid traces by sample and builds the entries of the ion menu of the chromatogram. Only glue: every number comes from the engine.
// Classic helpers used by name: trKey, E, J, I18N, PAL, fwidth, getMrm, shownFor, ctl, draw, uiSave, COMMANDS, addPanel, reveal, openWithUndo, renderFiles, renderFileList, toolbar.
(() => {
  /** @typedef {{ key: string, name: string, sim: boolean }} Ione */
  /** transitions of a file, read once, by the file object itself (never by its position k: moving a file in the list renumbers k) @type {WeakMap<object, Ione[]>} */
  const LIST = new WeakMap();
  /** a file of an experiment made of transitions (no spectra), the engine's «empty» kind (no experiment) and a panel of transitions: read from ESP, never by name */
  const isTr = (/** @type {any} */ f) => ESP.voce(f.kind)?.spettri === false, isNone = (/** @type {any} */ f) => !ESP.voce(f.kind), panelTr = (/** @type {any} */ p) => ESP.mrm(p), tabTr = (/** @type {any} */ p) => ESP.voce(p.tab)?.spettri === false;
  /** the transitions of one file as api/mrm lists them, each with its place (idx) and, from the second one of a pair of masses on, its number (dup) */
  const numbered = (/** @type {any[]} */ list) => { const n = new Map(); return list.map((t, idx) => { const k = `${t.q1}>${t.q3}`, c = (n.get(k) || 0) + 1; n.set(k, c); return t.q3 != null && c > 1 ? { ...t, idx, dup: c } : { ...t, idx }; }); };
  /** the key of a SIM channel from its id: the Q1 m/z, or «i<N>» (its place in the experiment) when the reader gave no Q1 @param {string} id */
  const chKey = id => { const q = /Q1=([\d.]+)/.exec(id), t = /transition=(\d+)/.exec(id); return q ? String(+q[1]) : t ? `i${t[1]}` : ""; };
  /** what a key is called to the user: the m/z, or «ione N» for a channel without Q1 @param {string} key */
  const label = key => /^i\d+$/.test(key) ? I18N.t("canali.sim.ion", { n: +key.slice(1) + 1 }) : key;

  /** the number of SIM ions of a file of the session or of a row of the file table (0: not a SIM file) @param {any} f */
  const n = f => {
    if (!f) return 0;
    if (f.sim != null && f.k != null) return f.sim;
    const e = typeof E !== "undefined" && E.files.find((/** @type {any} */ x) => x.file === (f.file || f.name));
    return e && e.sim || 0;
  };

  /** reads the ions of the MRM-kind and empty files and sets f.sim; the file table and the lists are painted again when something changed @param {any[]} files */
  async function mark(files) {
    let changed = false;
    if (files.some(f => f.pda)) import("./dad-mrm.js");      // the DAD on the MRM panel and as a right axis on the chromatograms
    await Promise.all(files.filter(f => isTr(f) || isNone(f)).map(async f => {
      let ions = /** @type {Ione[]} */ ([]);
      try {
        const tr = isTr(f) ? await getMrm(f.k) : [];
        ions = tr.map((/** @type {any} */ t) => ({ key: trKey(t), name: t.name || "", sim: t.q3 == null }));
        if (!ions.length) {
          const c = await CANALI.canali(f.k);
          ions = c.channels.filter((/** @type {any} */ x) => x.family === "sim").map((/** @type {any} */ x) => ({ key: chKey(x.id), name: "", sim: true }));
        }
      } catch (e) { return; }
      LIST.set(E.files[f.k] || f, ions);
      const s = ions.length && ions.every(x => x.sim) ? ions.length : 0;
      if (f.sim !== s) { f.sim = s; changed = true; }
    }));
    // @ts-ignore toolbar() is also window.toolbar (a BarProp) for lib.dom
    if (changed) { try { if (UPBUSY > 0 || OPENNOW.busy() > 0) FILETAB.soon(); else renderFiles(); renderFileList(); toolbar(); E.panels.forEach((/** @type {any} */ p) => { if (panelTr(p) && p.el) ctl(p); }); } catch (e) { /* a screen that is not up yet */ } }      // an MRM panel opened before the ions were counted names itself again
  }

  /** the SIM files a panel draws (the MRM-kind ones among the files it shows) @param {any} p */
  const filesOf = p => shownFor(p).filter((/** @type {any} */ f) => isTr(f));
  /** true when every file the panel draws is a SIM file @param {any} p */
  const panelSim = p => { const l = filesOf(p); return l.length > 0 && l.every((/** @type {any} */ f) => f.sim > 0); };
  /** true when the files of the session that are of the MRM kind are all SIM (the toolbar button says «ions» then) */
  const allSim = () => { const l = E.files.filter((/** @type {any} */ f) => isTr(f) && !f.gone); return l.length > 0 && l.every((/** @type {any} */ f) => f.sim > 0); };

  /** the transitions (or ions) of the MRM-kind files in view, merged by key, in the order of the files: [{ key, name, sim }] @param {any} p */
  function ions(p) {
    /** @type {Map<string, Ione>} */ const m = new Map();
    (panelTr(p) ? filesOf(p) : !tabTr(p) ? [] : E.files.filter((/** @type {any} */ f) => isTr(f) && f.vis && !f.gone)).forEach((/** @type {any} */ f) => (LIST.get(f) || []).forEach(x => { if (!m.has(x.key)) m.set(x.key, x); }));
    return sortIons([...m.values()]);
  }
  /** transitions of one precursor keep the order they come in but the quantifier comes first (its name, from the method, says «quant»: `role_rank` of compound.rs); the order of the list AND the place of an ion in the palette @param {Ione[]} l */
  function sortIons(l) {
    const rank = (/** @type {Ione} */ x) => /(^|[ ._\-/@#:(])quant/i.test(x.name) ? 0 : 1, q1 = (/** @type {Ione} */ x) => x.key.split(">")[0], first = new Map(/** @type {[string, number][]} */ (l.map((x, i) => [q1(x), i])).reverse());
    return l.map((x, i) => ({ x, i })).sort((a, b) => (first.get(q1(a.x)) ?? 0) - (first.get(q1(b.x)) ?? 0) || rank(a.x) - rank(b.x) || a.i - b.i).map(o => o.x);
  }
  /** the place of a file among the files of transitions of the session, by its key (never by the order of the file list, so moving a file does not change its line) @param {any} f */
  const rankOf = f => Math.max(0, E.files.filter((/** @type {any} */ x) => isTr(x) && !x.gone).map((/** @type {any} */ x) => x.k).sort((a, b) => a - b).indexOf(f.k));
  /** line-width factors that tell series apart when colour is not enough (never dashes): the first four are the sample ranks, all six the rounds of an MRM panel of more ions than the palette */
  const WIDTHS = [1, 1.7, 2.4, 0.65, 3.1, 1.35];
  /** several samples drawn: the colour is the sample's, as in the file list, and the line width tells its ions apart. More ions than widths: the ion keeps the colour (style) @param {number} nCh @param {number} nFiles */
  const byFile = (nCh, nFiles) => nCh <= 1 || (nFiles > 1 && nCh <= WIDTHS.length);
  /** the ions style() counts: all those of the panel, but ONE when a single one is drawn for several samples of a method of more ions than widths. The colour of that ion on every sample would tell nothing: it is the sample's
   * @param {number} nCh @param {number} nFiles @param {number} nOn ions drawn */
  const inPlay = (nCh, nFiles, nOn) => nOn === 1 && nFiles > 1 && !byFile(nCh, nFiles) ? 1 : nCh;
  /** colour and line style of a trace of an MRM / SIM overlay (owner, 23 Dec). Several samples drawn: colour = sample, width = ion (byFile). One sample: every ion has ITS OWN colour, PAL[place % PAL.length],
   * where the place is that of the ion among ALL ions of the panel (sortIons order), never among the ticked ones; the first takes the file colour. With more than WIDTHS.length ions the colour is always the ion's (the file colour only when no
   * other sample is open: showing a second one recolours nothing) and the width the sample's; each round of the palette (ion 9, 10... take the colours again) shifts the factor by one, so (colour, width) stays distinct for 48 ions. Never a dash.
   * @param {any} f the file @param {number} ci place of the ion among all of the panel @param {number} nCh ions of the panel @param {number} [rank] sample rank (0 = the plain line) @param {number} [nFiles] samples drawn in the panel */
  function style(f, ci, nCh, rank = rankOf(f), nFiles = 1) {
    if (nCh <= 1) return { color: f.color, dash: [], w: fwidth(f) };
    if (byFile(nCh, nFiles)) return { color: f.color, dash: [], w: WIDTHS[ci % WIDTHS.length] };
    const col = PAL[ci % PAL.length], alone = nFiles <= 1 && (nCh <= WIDTHS.length || E.files.filter((/** @type {any} */ x) => isTr(x) && !x.gone).length === 1);
    // a single sample: its first ion takes the colour of the file; the ion whose palette slot is the file's colour takes the first slot instead
    return { color: alone ? (ci === 0 ? f.color : col === f.color ? PAL[0] : col) : col, dash: [], w: WIDTHS[((nFiles <= 1 ? 0 : rank % 4) + Math.floor(ci / PAL.length)) % WIDTHS.length] };
  }

  /** the line of every channel of a panel as the drawing used it, key -> { c: colour or null (a lone ion of several samples), d: [], w: width factor }. The drawing writes it from the
   * same style() call as the traces and the lists read it, so a row and its trace cannot differ. True when it changed (the lists must be written again) @param {any} p @param {Record<string, any>} look */
  const keep = (p, look) => { const a = JSON.stringify(look); if (a === p._lookS) return false; p._look = look; p._lookS = a; return true; };
  /** the line of an ion, in the form keep() stores it: its colour (null when several samples are drawn and the colour is theirs, byFile) and the width factor @param {{ color: string, dash: number[], w?: number }} st @param {number} nCh @param {number} nFiles */
  const lookOf = (st, nCh, nFiles) => ({ c: nFiles === 1 || !byFile(nCh, nFiles) ? st.color : null, d: st.dash, w: st.w || 1 });
  /** the line of an ion for the lists: its style on the first sample @param {any} f @param {number} i place of the ion @param {number} nCh @param {number} nFiles */
  const lineOf = (f, i, nCh, nFiles) => lookOf(style(f, i, nCh, 0, nFiles), nCh, nFiles);
  /** the swatch of a row of a list: the line of its trace, dimmed while the row is unticked; the text stays beside it (colour is never the only mark). Nothing known (a channel never drawn): an empty box of the same width
   * @param {any} p @param {string} key @param {boolean} on */
  function swatch(p, key, on) { return swatchOf(p._look && p._look[key], on); }
  /** the same swatch from a line {c, d, w} (c null: the colour of the text); a list whose line is not an ion's (the DAD curve of a file) builds it with this too @param {{ c: string | null, d: number[], w?: number } | undefined} l @param {boolean} on */
  function swatchOf(l, on) {
    if (!l) return `<span class="trsw none" aria-hidden="true"></span>`;
    const c = l.c || "currentColor";
    return `<span class="trsw${on ? "" : " off"}" aria-hidden="true" data-tc="${EH(l.c || "")}" data-td="${l.d.join(",")}" data-tw="${l.w || 1}" style="color:${EH(c)};background:${EH(c)};height:${Math.round(3 + 2.2 * (l.w || 1))}px"></span>`;
  }
  /** a row of a list or a trace under the mouse or the focus: the others fade, no line changes width (cleared with null); one redraw per frame @param {any} p @param {string | null} key */
  function lit(p, key) {
    if ((p._hl ?? null) === key) return;
    p._hl = key; if (p._hlQ) return; p._hlQ = 1;
    FRAME.next(() => { p._hlQ = 0; if (p.el && p.el.isConnected) draw(p); });
  }

  /** WCAG relative luminance and contrast of [r,g,b] triples (0-255) @param {number[]} a */
  const lumOf = a => a.map((v, k) => { v /= 255; return (v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4) * [0.2126, 0.7152, 0.0722][k]; }).reduce((x, y) => x + y);
  /** @param {number[]} a @param {number[]} b */
  const crOf = (a, b) => { const x = lumOf(a), y = lumOf(b); return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05); };
  /** @param {string} s */
  const hexOf = s => { const m = /^#([0-9a-f]{6})$/i.exec((s || "").trim()); return m ? [0, 2, 4].map(i => parseInt(m[1].slice(i, i + 2), 16)) : null; };
  /** the border of a key box is the key colour itself; only a colour under 3:1 against the popup (a pale yellow in light mode) is moved toward the text colour in 5% steps, as little as it takes
   * @param {string} c a #rrggbb key colour @returns {string} */
  function keyBorder(c) {
    const k = hexOf(c), cs = getComputedStyle(document.documentElement), pn = hexOf(cs.getPropertyValue("--panel")), ink = hexOf(cs.getPropertyValue("--ink"));
    if (!k || !pn || !ink) return c;
    for (let t = 0; t <= 100; t += 5) { const m = k.map((v, i) => Math.round(v + (ink[i] - v) * t / 100)); if (t === 100 || crOf(m, pn) >= 3) return t ? "#" + m.map(v => v.toString(16).padStart(2, "0")).join("") : c; }
    return c;
  }
  /** the checkbox of a picker row carries the line of its trace: the box border (unticked) or fill (ticked) is the colour, a light colour is flagged (data-lt) so the tick is dark; "" for a channel never drawn
   * @param {any} p @param {string} key */
  function ckLook(p, key) {
    const l = p._look && p._look[key]; if (!l) return "";
    const k = hexOf(l.c || ""), lum = k ? lumOf(k) : 0;
    return ` data-tc="${EH(l.c || "")}" data-td="${l.d.join(",")}"${lum > 0.179 ? " data-lt" : ""} style="--tk:${EH(l.c || "currentColor")};--tkb:${EH(k ? keyBorder(l.c) : l.c || "currentColor")}"`;      // a light fill (WCAG luminance above 0.179) takes a dark tick
  }
  /** the keys of an XIC panel (traces t<id>, files f<k>) and of the MS2 transitions, written by the drawing from the same style() call as the traces; the legend and the select read them.
   * XIC: a lone trace keeps the colour of its file, several take the palette (one file) or the colour of their file (several files, byFile) @param {any} p @param {any[]} ts the traces @param {any[]} sf the files drawn */
  function xicLook(p, ts, sf) {
    const n = ts.length; if (!sf.length) return;
    keep(p, { ...Object.fromEntries(ts.map((t, ti) => ["t" + t.id, lineOf(sf[0], ti, n, sf.length)])), ...Object.fromEntries(sf.map((f, fi) => ["f" + f.k, { c: byFile(n, sf.length) ? f.color : "var(--muted)", d: [], w: style(f, 0, n, fi, sf.length).w || 1 }])) });
  }
  /** the line of every MS2 transition (place among ALL listed, never among the drawn); true when it or the set drawn changed (the select and its key must be written again)
   * @param {any} p @param {string[]} keys @param {any[]} mf the files @param {number} max cap of «every transition» @returns {boolean} */
  function ms2Look(p, keys, mf, max) {
    const sh = ms2Shown(p, max).join("|"), moved = sh !== p._shS; p._shS = sh;
    return (!!mf.length && keep(p, Object.fromEntries(keys.map((k, i) => [k, lineOf(mf[0], i, ms2One(p, max, mf[0], k) ? 1 : keys.length, mf.length)])))) || moved;
  }
  /** a lone drawn transition takes the colour of its file, like every other trace (several drawn ones are told apart by colour) @param {any} p @param {number} max @param {any} f @param {string} k */
  const ms2One = (p, max, f, k) => { const sh = ms2Shown(p, max); return sh.length === 1 && sh[0] === k && !!f; };
  /** the transitions the MS2 select draws now: one, every one up to max, or none @param {any} p @param {number} max @returns {string[]} */
  const ms2Shown = (p, max) => !p.tr ? [] : p.tr === "__all" ? (p._trs || []).slice(0, max).map((/** @type {any} */ t) => t.key) : [p.tr];
  /** the square before the text of an option of the select, filled while its trace is drawn @param {any} p @param {string} key @param {number} max */
  const ms2Mark = (p, key, max) => I18N.t(ms2Shown(p, max).includes(key) ? "ctl.ms2tr.mark.on" : "ctl.ms2tr.mark.off");
  /** the colour of that square (the trace's, dimmed while it is not drawn) as a style attribute; nothing while no colour is known @param {any} p @param {string} key @param {number} max */
  const ms2Tone = (p, key, max) => { const c = p._look && p._look[key] && p._look[key].c; return c ? ` style="color:${ms2Shown(p, max).includes(key) ? EH(c) : `color-mix(in srgb, ${EH(c)} 55%, transparent)`}"` : ""; };
  /** the key beside the MS2 select: one swatch per transition drawn, from the same p._look @param {any} p @param {number} max */
  const ms2Key = (p, max) => { const k = ms2Shown(p, max).filter(x => p._look && p._look[x]); return k.length ? `<span class="trkey">${k.map(x => `<span class="trk" tabindex="0" data-lk="${EH(x)}" title="${EH(x)}" aria-label="${EH(x)}">${swatch(p, x, true)}</span>`).join("")}</span>` : ""; };
  /** hover or focus of an entry with data-lk draws its trace on, the others fade (the select: the one it has chosen) @param {any} p @param {Element} box @param {string} sel */
  function wireLit(p, box, sel) {
    box.querySelectorAll(sel).forEach((/** @type {HTMLElement} */ e) => {
      const key = () => e.dataset.lk || (e.tagName === "SELECT" && p.tr && p.tr !== "__all" ? p.tr : null), set = (/** @type {boolean} */ on) => () => lit(p, on ? key() : null);
      for (const [a, b] of [["pointerenter", "pointerleave"], ["focus", "blur"]]) { e.addEventListener(a, set(true)); e.addEventListener(b, set(false)); }
      if (e.tabIndex >= 0 && e.tagName !== "SELECT") e.addEventListener("keydown", ev => { if (ev.key === "Enter" || ev.key === " ") { ev.preventDefault(); e.click(); } });
    });
  }

  /** the keys the panel plots now (all when it names none) @param {any} p @param {Ione[]} all */
  const picked = (p, all) => { if (!panelTr(p)) return []; const tr = mrmSel(p.tr, all.map(x => x.key)); return !tr ? all.map(x => x.key) : (Array.isArray(tr) ? tr : [tr]); };

  /** the swatch of a row of the «Extract ion ›» submenu, as a CSS background: the line the panel drew for that ion (p._look); a panel that does not draw it yet (a chromatogram that would open an MRM panel) gets the line the panel will draw, from the same style() call with the place of the ion in this list
   * @param {any} p @param {string} key @param {number} i place of the ion @param {number} n ions of the list */
  function lookFor(p, key, i, n) {
    let l = panelTr(p) && p._look && p._look[key];
    if (!l) { const fs = E.files.filter((/** @type {any} */ f) => isTr(f) && f.vis && !f.gone); if (!fs.length) return undefined; l = lineOf(fs[0], i, n, fs.length); }
    return l;
  }
  const swatchCss = (/** @type {any} */ p, /** @type {string} */ key, /** @type {number} */ i, /** @type {number} */ n) => { const l = lookFor(p, key, i, n); return l ? l.c || "currentColor" : undefined; };

  /** the entries of the «Extract ion ›» submenu: «All», then one per ion; click = only this one, Ctrl/⌘+click adds or removes it, Shift+click takes the range
   * from the last one clicked @param {any} c the context of the menu @returns {any[]} */
  function rows(c) {
    const p = c.p, all = ions(p), cur = new Set(picked(p, all)), T = (/** @type {string} */ k) => I18N.t(k);
    const set = (/** @type {string[]} */ keys) => {
      if (panelTr(p)) { COMMANDS.run("panel.source", p, () => { p.tr = keys.length === all.length || !keys.length ? "" : keys; }); ctl(p); draw(p); uiSave(); }
      else { reveal(openWithUndo(addPanel("mrm", { imode: "man", intf: "all", intfFixed: true, tr: keys.length === all.length ? "" : keys, title: all.every(x => x.sim) ? "@sim" : undefined }))); }
    };
    const out = [{ name: T("canali.sim.all"), check: cur.size === all.length && all.length > 0, run: () => set(all.map(x => x.key)), aria: T("canali.sim.all") }];
    all.forEach((x, i) => out.push({
      color: swatchCss(p, x.key, i, all.length), tone: (lookFor(p, x.key, i, all.length) || {}).c || "", hover: (/** @type {boolean} */ on) => lit(p, on ? x.key : null),
      name: x.name ? `${label(x.key)} ${x.name}` : label(x.key), check: cur.has(x.key), aria: label(x.key) + (x.name ? " " + x.name : ""),
      // @ts-ignore the event comes from the menu
      run: (/** @type {MouseEvent | undefined} */ ev) => {
        const multi = panelTr(p) && ev && (ev.ctrlKey || ev.metaKey), range = panelTr(p) && ev && ev.shiftKey;
        if (range && p._ionAnc != null) {
          const a = Math.min(p._ionAnc, i), b = Math.max(p._ionAnc, i); set(all.slice(a, b + 1).map(y => y.key)); return;
        }
        p._ionAnc = i;
        if (multi) { const s = new Set(cur); if (s.has(x.key)) s.delete(x.key); else s.add(x.key); set(all.filter(y => s.has(y.key)).map(y => y.key)); return; }
        set([x.key]);
      },
      keep: (/** @type {MouseEvent | undefined} */ ev) => !!(ev && panelTr(p) && (ev.ctrlKey || ev.metaKey || ev.shiftKey)),
    }));
    return out;
  }

  /** the transition table of the «Method» panel of a SIM sample: name, Q1 and dwell only (a SIM ion has no Q3 or collision energy), «—» for a value the file does not give; null for an MRM table @param {any[]} tr */
  function methodTable(tr) {
    if (!tr.length || !tr.every(t => t.q3 == null)) return null;
    const v = (/** @type {any} */ x) => x == null || x === "" ? "—" : METODO_DOC.shown(x);     // the display rule of the Method window: two decimals
    return h`<table><tr><th>${I18N.t("method.tr.name")}</th><th class="num">Q1 (m/z)</th><th class="num">Dwell (ms)</th></tr>${raw(tr.map(t => h`<tr><td>${t.name || "—"}</td><td class="num">${v(t.q1)}</td><td class="num">${t.dwell != null ? Math.round(t.dwell * 1000) : "—"}</td></tr>`).join(""))}</table>`;
  }

  /** the panel draws the area under the traces (a tint of the line colour): MRM and SIM overlays, on by default @param {any} p */
  const area = p => panelTr(p) && p.area !== false;

  /** the text of the «Experiment» cell for a SIM file, «SIM · N ions» (also for a file the engine called empty); null for any other file @param {any} f @param {string} kind */
  const cell = (f, kind) => { const c = f ? n(f) : 0; return c > 0 && ESP.voce(kind)?.spettri !== true && kind !== "infusion" ? I18N.t(c === 1 ? "canali.sim.cell1" : "canali.sim.cell", { n: c }) : null; };

  /** the toolbar button of the MRM panel says «+ SIM ions» when the files are SIM */
  function button() {
    const b = document.getElementById("np-mrm"); if (!b) return;
    const k = allSim() ? "canali.sim.add" : "bar.addMrm";
    if (b.dataset.i18n !== k) { b.dataset.i18n = k; b.textContent = I18N.t(k); }
  }

  /** the tint under each trace of the MRM / SIM panels: the line colour at low opacity (paler in the exported figure, never opaque: the area of one transition would hide the trace of another) @param {CanvasRenderingContext2D} g @param {any} p @param {any} s @param {number[]} v @param {(y: number) => number} V @param {boolean} exporting */
  function fill(g, p, s, v, V, exporting) {
    if (!area(p) || v.length < 4) return;
    const b = V(0); g.save(); g.beginPath(); g.moveTo(v[0], b);
    for (let k = 0; k < v.length; k += 2) g.lineTo(v[k], v[k + 1]);
    g.lineTo(v[v.length - 2], b); g.closePath();
    g.fillStyle = s.color; g.globalAlpha = exporting ? 0.15 : 0.22;
    g.fill(); g.restore();
  }
  /** the saved value of the «Area» toggle of a panel (undefined for the other types) @param {any} p */
  const areaOf = p => panelTr(p) ? p.area !== false : undefined;
  // the «Area» toggle of the header of an MRM / SIM panel (drawn by AZIONI.bar, azioni-barra.js)
  AZIONI.register({ id: "panel.area", group: "tools", views: ["chrom", "xic", "mrm"], menu: false, barra: true, scope: "panel", bar: "t", bid: "area", ti: "ctl.area.title", al: "=", tx: () => EH(I18N.t("ctl.area")), cl: "bt tgl", toggle: 1, at: ' type="button"',
    visible: (/** @type {any} */ c) => !!ESP.mrm({ type: c.view }), checked: (/** @type {any} */ c) => c.p.area !== false, name: () => I18N.t("ctl.area.title"), svg: () => "",
    run: (/** @type {any} */ c) => { c.p.area = c.p.area === false; AZIONI.refresh(c); draw(c.p); uiSave(); } });

  // a file of transitions or SIM ions has no XIC: the same place of the menu holds the ions to extract (a submenu, a check mark each)
  AZIONI.register({ id: "mrm.estrai", group: "xic", views: ["chrom", "mrm"], visible: (/** @type {any} */ c) => c.p.kind !== "pda" && ions(c.p).length > 0,
    name: (/** @type {any} */ c) => I18N.t(ions(c.p).every(x => x.sim) ? "canali.sim.extract" : "canali.tr.extract"), submenu: (/** @type {any} */ c) => rows(c) });

  window.SIMUI = { WIDTHS, chKey, label, methodTable, cell, button, fill, areaOf, n, mark, filesOf, panelSim, allSim, ions, sortIons, rankOf, style, inPlay, ms2One, rows, area, trKey: (/** @type {any} */ t) => trKey(t), numbered, keep, lookOf, lineOf, swatch, swatchOf, lit, ckLook, xicLook, ms2Look, ms2Mark, ms2Tone, ms2Key, wireLit };
})();
