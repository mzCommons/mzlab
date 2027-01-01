// @ts-strict
"use strict";
// Button «XIC» of the mass spectrum (Full Scan, MS2, DDA, map, several files): extracts at once the XIC of the ion chosen in the spectrum and shows it in the
// panel right under it. State per spectrum panel: the chosen peak (ring on the spectrum), its tolerance, the XIC panel it owns. The XIC follows the scan of the
// spectrum (cursor line, band for an averaged spectrum) and says the apex of the peak that holds that scan. Every number comes from the engine through the
// existing XIC panel and the existing peak detectors (autoEdges / autoInt); nothing is computed here.
// Classic helpers used by name: getXic, scanFiles, shownFor, TOL0, xicDirect, xicTraceFor, xicWin, rh, mzd, fmz, numIt, ctl, draw, cursorLine, autoEdges, autoInt, PK, HR, E, ESC, AZIONI.
(() => {
  /** @param {string} k @param {any} [v] */
  const T = (k, v) => I18N.t(k, v);
  /** @typedef {{ m: number, obs: boolean, tol: number | null }} Sel  tol: null = the tolerance of the files; ppm (high resolution) or Da (unit resolution) */
  /** @type {WeakMap<any, { sel: Sel | null, pend: boolean, xp: any, pop: HTMLElement | null, tok: number, xtok: number, raf: number, ch: { key: string, c: any } | null }>} */
  const ST = new WeakMap();
  /** @param {any} p */
  const st = p => { let s = ST.get(p); if (!s) { s = { sel: null, pend: false, xp: null, pop: null, tok: 0, xtok: 0, raf: 0, ch: null }; ST.set(p, s); } return s; };
  /** @param {any} p */
  const live = p => { const s = ST.get(p); return s && s.xp && E.panels.includes(s.xp) ? s.xp : null; };
  /** the file of the spectrum @param {any} p */
  const specFile = p => p._a && p._a.data && p._a.data[0] ? p._a.data[0].f : null;
  /** an infusion has no real chromatogram: the XIC button and the lens of its spectrum are off (the kind of the engine, infusion.rs) @param {any} p */
  const infusion = p => { const f = specFile(p); return !!f && (f.kind === "infusion" || (!!window.CANALI && ESP.predefinito(CANALI.tipo(f)).lente === false)); };      // the table of the types of experiment (esperimenti.js) says whether the lens is proposed
  /** the XIC lens (the preview on peak hover and its switch) exists on the MS1 spectrum of a file, at any resolution (unit resolution reads the same window as the XIC button: n-0.2 to n+0.8): not on MS2, not on infusion @param {any} p */
  /** an MSn spectrum: its ions are read in the MS2 scans of its precursor (frag), not in the survey @param {any} p */
  const ms2 = p => p.level >= 2;
  /** the precursor of an MS2 spectrum as the file writes it, the ion isolated, and the window when it is a DIA one (its centre is no ion); null: MS3, or scans of several precursors @param {any} p */
  function prec(p) {
    const d = p._a && p._a.data && p._a.data.length === 1 ? p._a.data[0].d : null, j = p._win || d && d.scan || {}; if (!d || p.level !== 2) return null;
    const m = +(j.prec ?? d.prec ?? p._prec ?? prSplit(p.prec)[0]); if (!(m > 0)) return null;
    return { m, ion: +(j.ion ?? m), wide: j.lo != null && j.hi - j.lo >= 5 - 1e-3 ? [j.lo, j.hi] : null };      // 5 m/z: DIA_WIDTH of acquisition.rs
  }
  /** the MS2 channels of a file whose scans have no precursor (MSe, all-ion: the group names no ion), and whether every MS2 scan of the file is in them @param {any} f */
  function openChannels(f) {
    const c = f && window.CANALI ? CANALI.cached(f.k) : null, v = c ? c.channels.filter((/** @type {any} */ x) => x.ms_level === 2 && x.has_spectra) : [];
    const free = v.filter((/** @type {any} */ x) => x.family === "ms" && x.group.split("|")[2] === "");
    return { free, all: free.length === v.length };
  }
  /** the scan an MS2 spectrum shows, as a key: its channel is looked up once @param {any} p */
  const scanKey = p => `${FILEMEM.id(specFile(p))}|${scanRt(p)}|${specScans(p)}`;
  /** the channel without precursor that holds the scans of this spectrum; null: the scans have a precursor, or belong to several channels @param {any} p */
  function openChannel(p) {
    if (p.level !== 2 || !specFile(p) || p._a.data.length !== 1 || prec(p)) return null;
    const o = openChannels(specFile(p)), s = st(p);
    return o.all && o.free.length === 1 ? o.free[0] : s.ch && s.ch.key === scanKey(p) ? s.ch.c : null;
  }
  /** reads the channels of the file, then, when several could hold the scan (one for each activation), finds its time in their traces; the button follows @param {any} p */
  async function findChannel(p) {
    const f = specFile(p); if (p.level !== 2 || !f || !window.CANALI || prec(p) || openChannel(p)) return;
    const key = scanKey(p), s = st(p), rt = scanRt(p); if (s.ch && s.ch.key === key) return;
    s.ch = { key, c: null };
    if (!await CANALI.canali(f.k).catch(() => null)) { s.ch = null; return; }
    const { free } = openChannels(f);
    if (!openChannel(p) && free.length && rt != null && specScans(p) === 1) {
      const far = await Promise.all(free.map((/** @type {any} */ c) => CANALI.traccia(f.k, c).then((/** @type {any} */ t) => t ? t.rt.reduce((/** @type {number} */ m, /** @type {number} */ v) => Math.min(m, Math.abs(v - rt)), Infinity) : Infinity)));
      const i = far.reduce((b, d, j) => d < far[b] ? j : b, 0);
      if (s.ch && s.ch.key === key && far[i] < 1e-3) s.ch.c = free[i];      // min: under the time of one scan
    }
    if (p.el && p.el.isConnected) refresh(p);
  }
  /** the scans the trace of a fragment is read in: those of the precursor, or of the channel when the scans have none @param {any} p */
  function scope(p) {
    const q = prec(p), c = q ? null : openChannel(p);
    return q ? { ...q, id: "ms2:" + q.m } : c ? { id: "ms2:" + c.group, name: c.label, wide: null, ion: null, m: null } : null;
  }
  /** no XIC can be made from this spectrum: the key of the reason, or "" @param {any} p */
  const whyNot = p => infusion(p) ? "xicbtn.infusion" : ms2(p) && !scope(p) ? "xicbtn.mixed" : "";
  const lens = { ok: (/** @type {any} */ p) => { const f = specFile(p); return !!f && !infusion(p) && p.level === 1; } };       // an object so that a test can lift the condition
  /** the high-resolution file among those the XIC reads, if any @param {any} p */
  const hrFile = p => ms2(p) ? (window.HR && HR.isHr(specFile(p), 2) ? specFile(p) : null) : (window.HR ? HR.xicFiles(p.tab).find((/** @type {any} */ f) => HR.isHr(f, f.lv)) : null) || null;
  const num = (/** @type {number} */ v) => String(+v.toFixed(5));
  const ref = (/** @type {any} */ p) => ({ tab: p.tab });

  // ---------------------------------------------------------------- ion, window and trace
  /** the tolerance of the files: ppm of the profile (high resolution) or half of the unit window (Da) @param {any} p */
  function defTol(p) {
    const hf = hrFile(p);
    return hf ? { hr: true, v: HR.prof(hf, ms2(p) ? 2 : hf.lv).xic } : { hr: false, v: 0.5 };
  }
  /** the window [lo, hi] in Da the low-resolution files read for this ion @param {any} p @param {Sel} sel */
  function lowWin(p, sel) { if (ms2(p)) { const t = sel.tol ?? 0.5; return [sel.m - t, sel.m + t]; } return sel.tol != null ? [sel.m - sel.tol, sel.m + sel.tol] : xicWin(sel.m, sel.obs); }
  /** the trace of the XIC for the chosen ion: the default one of xicDirect, or with the tolerance written by the student @param {any} p @param {Sel} sel */
  function traceFor(p, sel) {
    const t = traceFor0(p, sel), o = window.CANALI ? CANALI.xicGroup(p, specFile(p)) : null;      // the channel of the chromatogram the spectrum follows (canali.js)
    if (o) t.channel = o;
    return t;
  }
  /** @param {any} p @param {Sel} sel */
  function traceFor0(p, sel) {
    const hf = hrFile(p);
    if (hf) {
      const t = HR.ionTrace(sel.m, { obs: sel.obs, tab: p.tab });
      if (sel.tol != null) { t.ppm = sel.tol; t.label = HR.ionText(sel.m, hf, t); }
      return t;
    }
    if (sel.tol == null) return xicTraceFor(sel.m, ref(p));
    const c = rh(sel.m, 3), w = rh(sel.tol, 3);
    return { id: E.seq++, mz: c, w, label: `m/z ${c.toFixed(mzd(p))} ± ${num(w)} Da` };
  }
  /** «m/z 301.1410 ± 5 ppm» (high resolution) or «m/z 300.8–301.8» (unit window) @param {any} p @param {Sel} sel */
  function ionText(p, sel) {
    const hf = hrFile(p);
    if (hf && ms2(p)) return `m/z ${sel.m.toFixed(HR.prof(hf, 2).dec)} \u00b1 ${num(sel.tol ?? HR.prof(hf, 2).xic)} ppm`;
    if (hf) return HR.ionText(sel.m, hf, sel.tol != null ? { ppm: sel.tol } : null);
    const [a, b] = lowWin(p, sel);
    return `m/z ${num(rh(a, 3))}–${num(rh(b, 3))}`;
  }

  // ---------------------------------------------------------------- fragments of an MS2 spectrum
  /** the trace of a fragment: its window in Da (0.5 at unit resolution, as `raw ms2 xic`) inside the scans of the precursor or of the channel, which the trace keeps as its channel @param {any} p @param {Sel} sel @param {any} q */
  function fragTrace(p, sel, q) {
    const f = specFile(p), hf = hrFile(p), d = hf ? HR.prof(f, 2).dec : 1, w = hf ? sel.m * (sel.tol ?? HR.prof(f, 2).xic) * 1e-6 : sel.tol ?? 0.5;
    const from = q.name ? null : q.wide ? q.wide.map((/** @type {number} */ v) => num(rh(v, 1))).join("\u2013") : q.m.toFixed(d);
    return { id: E.seq++, mz: rh(sel.m, 5), w: rh(w, 5), label: from ? `${from} > ${sel.m.toFixed(d)}` : `${q.name} m/z ${sel.m.toFixed(d)}`, channel: q.id };
  }
  /** the traces of a new panel: the precursor (when it is an ion and the file has survey scans), then the fragment @param {any} p @param {Sel} sel @param {any} q */
  function fragPair(p, sel, q) {
    const f = specFile(p), one = fragTrace(p, sel, q);
    return q.ion && !q.wide && f.lv === 1 ? [xicTraceFor(q.ion, ref(p)), one] : [one];
  }
  /** the points of a fragment in the scans of a channel (`trace xic --id`), which each file has under its own id; a file without the channel has none @param {any} k @param {number} mz @param {number} da @param {string} group */
  async function inChannel(k, mz, da, group) {
    const c = (await CANALI.canali(k)).channels.find((/** @type {any} */ x) => x.group === group); if (!c) return { k, rt: [], y: [] };
    const j = await J(`api/xic?k=${k}&mz=${mz}&tol=${da}&channel=${encodeURIComponent(c.id)}`);
    return j.traces ? j.traces[0] : j;
  }
  /** the points of a fragment in file k, from the engine (`raw ms2 xic --points`); a file without that precursor has none @param {number | string} k @param {number} mz @param {number} da @param {string} channel */
  const frag = (k, mz, da, channel) => channel.startsWith("ms2:ms|") ? inChannel(k, mz, da, channel.slice(4)) : fetch(`api/rawms2?k=${k}&op=xic&points=1&rt=0,100000&precursor=${channel.slice(4)}&product=${mz}&da=${da}`).then(r => r.json()).then(j => {
    if (j && j.points) return { k, rt: j.points.rt, y: j.points.y[0] };
    if (j && j.error === "err.raw.ms2.precursor") return { k, rt: [], y: [] };
    throw I18N.err(j);
  });

  // ---------------------------------------------------------------- toolbar
  /** @param {any} p */
  /** tooltip of the XIC button: the infusion note, «XIC of N files» in overlay, else the how-to @param {any} p @param {boolean} off */
  const tipOf = (p, off) => { const n = window.SPECBAR ? SPECBAR.nFiles(p) : 1; return off ? T(whyNot(p)) : ms2(p) ? T(prec(p) ? "xicbtn.frag" : "xicbtn.fragAll") : n > 1 ? T("xicbtn.n", { n }) : T("xicbtn.title"); };
  /** what the buttons xicb / xicl show: visible, off (infusion), pressed, tip, ion @param {any} p */
  function ui(p) {
    const s = st(p), vis = !p.uv && p.level <= 2, off = vis && !!whyNot(p);
    return { vis, off, pend: vis && s.pend, tip: tipOf(p, off), ion: vis && s.sel ? ionText(p, s.sel) : null };
  }
  /** the state that depends on the file (an infusion has no XIC, nor an MS2 spectrum of several precursors) is cleared, then the bar draws it @param {any} p */
  function refresh(p) {
    const s = st(p);
    if (!p.uv && (s.pend || s.sel) && whyNot(p) && (p.level !== 2 || p._a)) { s.pend = false; s.sel = null; }
    AZIONI.refresh({ view: "spec", p });                    // the XIC button, the arrow with the ion and the lens switch (xicp)
  }
  /** @param {any} p @param {string} msg */
  function say(p, msg) {
    let r = p.el.querySelector(".xb-live");
    if (!r) { r = document.createElement("div"); r.className = "xb-live sr-only"; r.setAttribute("role", "status"); r.setAttribute("aria-live", "polite"); p.el.appendChild(r); }
    r.textContent = msg;
  }
  const loadLens = () => /** @type {Promise<unknown>} */ (loadScript("m:xic-lente.js"));
  /** @param {any} p @param {number} m @param {boolean} obs */
  function choose(p, m, obs) {
    const s = st(p);
    s.sel = { m, obs, tol: null };
    refresh(p); draw(p);
    say(p, T("xicbtn.picked", { ion: ionText(p, s.sel) }));
    if (window.XICLENS) XICLENS.show(p, m); else loadLens().then(() => XICLENS.show(p, m));      // at once when loaded: a click extracts right after and closes it
  }
  /** the labelled peaks of the spectrum in order of m/z @param {any} p */
  const labelled = p => [...new Set((p._a && p._a.lbls || []).filter((/** @type {any} */ l) => l.m != null).map((/** @type {any} */ l) => l.m))].sort((u, v) => u - v);
  /** the peak chosen with the keys: d = -1 / +1, the most intense one when nothing is chosen yet @param {any} p @param {number} d */
  function step(p, d) {
    const ls = labelled(p); if (!ls.length) return;
    const s = st(p);
    let m;
    if (!s.sel) {
      const d0 = p._a.data[0].d; let b = -1;
      for (let i = 0; i < d0.mz.length; i++) if (ls.includes(d0.mz[i]) && (b < 0 || d0.y[i] > d0.y[b])) b = i;
      m = b >= 0 ? d0.mz[b] : ls[0];
    } else {
      const cur = s.sel.m;
      m = d > 0 ? ls.find(v => v > cur + 1e-9) : [...ls].reverse().find(v => v < cur - 1e-9);
      if (m == null) m = d > 0 ? ls[0] : ls[ls.length - 1];
    }
    choose(p, m, true);
  }

  // ---------------------------------------------------------------- extraction
  /** the RT of the scan the spectrum shows (centre of its window) @param {any} p */
  const scanRt = p => p.r0 != null && p.r1 != null ? (p.r0 + p.r1) / 2 : null;
  /** number of scans the spectrum averages @param {any} p */
  const specScans = p => (p._a && p._a.data && p._a.data[0] && p._a.data[0].d.scans) || 1;
  /** @param {any} p @param {boolean} add true: one more trace in the panel (Shift), false: the trace of the panel is replaced */
  async function extract(p, add) {
    const s = st(p), sel = s.sel; if (!sel) return;
    s.pend = false; refresh(p);
    if (window.XICLENS) XICLENS.close(p);
    const q = ms2(p) ? scope(p) : null; if (ms2(p) && !q) return;
    const tok = ++s.xtok, old = live(p);
    /** @type {any} */ let tr = q ? fragPair(p, sel, q) : traceFor(p, sel), xp = old;
    // another fragment of the same precursor or channel joins the panel; another one starts it again
    if (q && old && old.traces.some((/** @type {any} */ t) => t.channel === q.id)) {
      tr = tr[tr.length - 1]; add = true;
      if (old.traces.some((/** @type {any} */ t) => t.channel === tr.channel && t.mz === tr.mz && t.w === tr.w)) { reveal(old); return; }
    }
    // the precursor is often 10-100 times higher than its fragments: one row each, each to its own maximum, or the fragments lie flat on the axis
    if (!xp) { xp = s.xp = xicDirect(sel.m, p, null, tr, q && tr.length > 1 ? { mode: "stk", norm100: true } : {}); await xp.ready; }
    else {
      COMMANDS.run("xic.traces", xp, () => { if (!add) { xp.ints = []; xp.traces = []; } xp.traces.push(...[].concat(tr)); });
      ctl(xp); reveal(xp); await draw(xp);
    }
    if (tok !== s.xtok) return;
    if (!add && !q && hrFile(p)) await integrate(p, xp);
    follow(p);
  }
  /** high resolution: the area comes with the XIC, from the same automatic integration the student has (same table); unit resolution: the student integrates @param {any} p @param {any} xp */
  async function integrate(p, xp) {
    const rt = scanRt(p), f = specFile(p), a = xp._a;
    if (rt == null || !f || !a || !a.sr) return;
    const sr = a.sr.find((/** @type {any} */ q) => q.k === f.k);
    if (sr && typeof autoInt === "function") await autoInt(xp, sr, rt);
  }

  // ---------------------------------------------------------------- the XIC follows the scan of the spectrum
  /** called after every drawing of the spectrum @param {any} p */
  function sync(p) {
    if (window.XICLENS) XICLENS.sync(p); else loadLens();      // the lens (hover, keys) comes with the first spectrum drawn, not with the page
    findChannel(p);
    refresh(p);   // the buttons follow the level, the infusion and the lens switch
    const s = ST.get(p);
    if (!s || !live(p)) return;
    FRAME.cancel(s.raf); s.raf = FRAME.next(() => follow(p));
  }
  /** @param {any} p */
  async function follow(p) {
    const s = ST.get(p), xp = live(p), rt = scanRt(p); if (!s || !xp || rt == null) return;
    xp.cur = rt;
    xp.band = specScans(p) > 1 ? [p.r0, p.r1] : null;
    if (typeof cursorLine === "function") cursorLine(xp);
    if (xp.band) draw(xp);
    const tok = ++s.tok;
    if (xp.traces.some((/** @type {any} */ t) => String(t.channel || "").startsWith("ms2:"))) { xp.el.querySelector(".xb-info")?.remove(); return; }      // fragments: the box would cover their rows; the mouse box gives the values
    const lines = await apexLines(p, xp, rt);
    if (tok !== s.tok) return;
    info(xp).innerHTML = lines.join("<br>");
  }
  /** @param {any} xp */
  function info(xp) {
    let d = xp.el.querySelector(".xb-info");
    if (!d) { d = document.createElement("div"); d.className = "xb-info"; d.setAttribute("aria-live", "off"); xp.el.appendChild(d); }
    return d;
  }
  /** the limits of the peak that holds RT x on a series, with the detector of the student (Settings «Rilevamento dei picchi») @param {any} s @param {number} x */
  async function edges(s, x) { return autoEdges(s, x); }
  /** «apex RT … min · intensity …» for each trace of the file of the spectrum @param {any} p @param {any} xp @param {number} rt */
  async function apexLines(p, xp, rt) {
    const f = specFile(p), a = xp._a; if (!f || !a || !a.sr) return [];
    const sr = a.sr.filter((/** @type {any} */ q) => q.k === f.k && !(typeof isHid === "function" && isHid(xp, q))).slice(0, 4), out = [];
    for (const q of sr) {
      const ed = await edges(q, rt), nm = sr.length > 1 ? `${EH(q.name)} · ` : "";
      if (!ed) { out.push(nm + T("xicbtn.nopeak")); continue; }
      let b = -1; q.x.forEach((/** @type {number} */ r, /** @type {number} */ i) => { if (r >= ed[0] - 1e-9 && r <= ed[1] + 1e-9 && (b < 0 || q.y[i] > q.y[b])) b = i; });
      out.push(b < 0 ? nm + T("xicbtn.nopeak") : nm + T("xicbtn.apex", { rt: q.x[b].toFixed(2), y: fmt(q.y[b]) }));
    }
    return out;
  }

  // ---------------------------------------------------------------- the button, the label, the pop-up
  /** the button was pressed @param {any} p @param {boolean} add */
  function press(p, add) {
    if (whyNot(p)) return;
    const s = st(p);
    if (s.sel) { extract(p, add); return; }
    s.pend = !s.pend; refresh(p);
    if (s.pend) say(p, T("xicbtn.pend"));
  }
  /** @param {any} p */
  function closePop(p) {
    const s = st(p); if (!s.pop) return;
    s.pop.remove(); s.pop = null;
    AZIONI.expanded(p, "xicl", false); AZIONI.btn(p, "xicl")?.focus({ preventScroll: true });   // the bar's arrow takes the focus back
  }
  /** the ion and its tolerance as two fields; Enter extracts (Shift+Enter: as one more trace), Esc closes @param {any} p */
  function openPop(p) {
    const s = st(p); if (!s.sel) return;
    if (s.pop) { closePop(p); return; }
    const d = defTol(p), unit = d.hr ? "ppm" : "Da", sel = s.sel;
    const pop = document.createElement("div"); pop.className = "sp-pop xb-pop"; pop.setAttribute("role", "dialog"); pop.setAttribute("aria-label", T("xicbtn.pop.aria"));
    /** @param {string} f @param {string} v @param {string} txt */
    const field = (f, v, txt) => {
      const l = document.createElement("label"), i = document.createElement("input");
      i.dataset.f = f; i.setAttribute("inputmode", "decimal"); i.autocomplete = "off"; i.value = v;
      l.append(txt + " ", i); return l;
    };
    /** @param {string} f @param {string} txt */
    const btn = (f, txt) => { const b = document.createElement("button"); b.type = "button"; b.className = "bt"; b.dataset.f = f; b.textContent = txt; return b; };
    const msg = document.createElement("div"), row = document.createElement("div");
    msg.className = "xb-err"; msg.setAttribute("role", "alert"); row.className = "xb-row";
    row.append(btn("go", T("xicbtn.pop.go")), btn("no", T("xicbtn.pop.close")));
    pop.append(field("mz", num(sel.m), T("xicbtn.pop.mz")), field("tol", num(sel.tol != null ? sel.tol : d.v), T("xicbtn.pop.tol", { unit })), msg, row);
    const pr = p.el.getBoundingClientRect(), hd = p.el.querySelector(".hd"), br = (AZIONI.btn(p, "xicl") || hd || p.el).getBoundingClientRect(), hb = hd?.getBoundingClientRect().bottom || br.bottom;
    p.el.appendChild(pop); s.pop = pop; AZIONI.expanded(p, "xicl", true); window.CLOSABLE?.add(pop, () => closePop(p), AZIONI.btn(p, "xicl"));
    pop.style.left = Math.max(4, Math.min(br.left - pr.left, p.el.clientWidth - pop.offsetWidth - 6)) + "px"; pop.style.top = AZIONI.popTop(p, Math.max(br.bottom, hb)) + "px";   // under the panel header, also when the opener is the bar's button
    const fm = /** @type {HTMLInputElement} */ (pop.querySelector('[data-f="mz"]')), ft = /** @type {HTMLInputElement} */ (pop.querySelector('[data-f="tol"]')), err = /** @type {HTMLElement} */ (pop.querySelector(".xb-err"));
    /** @param {boolean} add */
    const apply = add => {
      const m = numIt(fm.value), t = numIt(ft.value), okM = isFinite(m) && m > 0, okT = isFinite(t) && t > 0;
      fm.setAttribute("aria-invalid", String(!okM)); ft.setAttribute("aria-invalid", String(!okT));
      err.textContent = okM && okT ? "" : T("xicbtn.pop.bad");
      if (!okM || !okT) { (okM ? ft : fm).focus(); return; }
      const same = Math.abs(m - sel.m) < 1e-9;
      s.sel = { m, obs: same ? sel.obs : false, tol: Math.abs(t - d.v) < 1e-9 ? null : t };
      closePop(p); refresh(p); draw(p); extract(p, add);
    };
    pop.addEventListener("keydown", e => { if (e.key === "Enter" && e.target instanceof HTMLInputElement) { e.preventDefault(); apply(e.shiftKey); } });
    /** @type {HTMLElement} */ (pop.querySelector('[data-f="go"]')).onclick = e => apply(e.shiftKey);
    /** @type {HTMLElement} */ (pop.querySelector('[data-f="no"]')).onclick = () => closePop(p);
    fm.focus(); fm.select();
  }

  // ---------------------------------------------------------------- hooks used by the classic scripts
  /** the first state of a spectrum panel; the clicks and the Space key of the buttons are the actions xicb / xicl (azioni-barra.js) @param {any} p */
  function wire(p) { refresh(p); }
  /** every spectrum panel shows the current lens state again */
  function syncFull() { E.panels.forEach((/** @type {any} */ q) => { if (q.type === "spec" && q.el) refresh(q); }); }
  /** a preference change from the panel buttons is one undoable step, like the Settings switches were @param {() => void} f */
  const pref = f => { if (typeof uipDo === "function") uipDo(f); else f(); uipSave(); };
  /** the lens preference from the button of any spectrum panel @param {boolean} on */
  function setLens(on) {
    pref(() => { UIP.xicLens = on; });
    if (!on && window.XICLENS) XICLENS.closeAll();
    syncFull();
  }
  /** the chromatogram lens of the UV spectra, from the button of any spectrum panel @param {boolean} on */
  function setUvLens(on) {
    pref(() => { UIP.uvLens = on; });
    if (!on && window.XICLENS) XICLENS.closeAll();
    syncFull();
  }
  /** the scope of the XIC lens, whole run or window on the peak, from the button of any spectrum panel @param {boolean} on */
  function setFull(on) {
    pref(() => { UIP.xicFull = on; });
    if (window.XICLENS) XICLENS.resetFull();
    syncFull();
  }
  /** the m/z of the peak a pixel means: the nearest peak label within 34 px, otherwise the peak the mouse box highlights (null: none) @param {any} p @param {number} px @returns {number | null} */
  function target(p, px) {
    if (!p._a || !p._a.snap) return null;
    /** @type {any} */ let lb = null, bd = 34;
    (p._a.lbls || []).forEach((/** @type {any} */ l) => { if (l.m == null) return; const dd = Math.abs(l.x + l.w / 2 - px); if (dd < bd) { bd = dd; lb = l; } });
    const m = lb ? lb.m : (p._a.snap(px) || {}).m;
    return m == null ? null : m;
  }
  /** what the lens asks the engine for the ion m of this spectrum: the file of the spectrum, the (m/z, tolerance) of the XIC button, the label @param {any} p @param {number} m */
  function lensArgs(p, m) {
    const f = specFile(p); if (!f || !lens.ok(p)) return null;
    const sel = { m, obs: true, tol: null }, tr = traceFor(p, sel);
    return { f, args: tr.ion && window.HR ? HR.xicArgs(f, tr, { tab: p.tab, tol: TOL0 }) : [tr.mz, tr.w ?? TOL0], text: ionText(p, sel), channel: window.CANALI ? CANALI.idOf(f, tr.channel) : null };
  }
  /** the lens was committed: the same path as a click on the peak with the button waiting @param {any} p @param {number} m */
  function commit(p, m) { choose(p, m, true); extract(p, false); }
  /** the trace of the MS2 peak m from the menu or the X key: true when its scans have a known precursor or channel @param {any} p @param {number} m */
  function fragPeak(p, m) { if (!ms2(p) || whyNot(p)) return false; choose(p, m, true); extract(p, false); return true; }
  /** the same trace alone, for a panel already open (null: not a fragment of a known precursor or channel) @param {any} p @param {number} m */
  const fragOne = (p, m) => { const q = ms2(p) && !whyNot(p) ? scope(p) : null; return q ? fragTrace(p, { m, obs: true, tol: null }, q) : null; };
  /** a click on the spectrum, no drag: with the ruler on (or a measure open) it stays the ruler's; otherwise the nearest peak is chosen, and extracted when the button is waiting @param {any} p @param {number} px @param {number} py */
  function click(p, px, py) {
    if (whyNot(p) || p.rul || (p.meas && p.meas.ref != null) || !p._a || !p._a.snap) return false;
    const m = target(p, px);
    if (m == null) return false;
    const s = st(p);
    choose(p, m, true);
    if (s.pend) extract(p, false);
    return false;                                           // the ruler code of specClick follows and does nothing: the ruler is off here
  }
  /** small dot on the apex of the chosen peak, high resolution only (a ring would cover the m/z label above it); the halo keeps it readable on any background @param {any} p @param {CanvasRenderingContext2D} g @param {(v: number) => number} X @param {(v: number) => number} Y @param {number} W @param {any} d0 */
  function mark(p, g, X, Y, W, d0) {
    const s = ST.get(p); if (!s || !s.sel || p._exp) return;
    const sel = s.sel;
    const px = X(sel.m); if (px < M.l || px > W - M.r) return;
    let j = -1; d0.mz.forEach((/** @type {number} */ v, /** @type {number} */ i) => { if (Math.abs(v - sel.m) < 0.3 && (j < 0 || Math.abs(v - sel.m) < Math.abs(d0.mz[j] - sel.m))) j = i; });
    if (j < 0) return;                                     // no peak in this scan: nothing is drawn (a dashed line at the ion looked like a stray cursor while the scan changed)
    g.save(); g.strokeStyle = ecss("--accent"); g.lineWidth = 2;
    if (p._a && p._a.hrp) {                           // low resolution (unit mass): no dot on the apex, the choice stays in the XIC button label
      const py = Math.max(M.t + 6, Y(d0.y[j]));
      g.beginPath(); g.arc(px, py, 3, 0, 7); g.lineWidth = 2; g.strokeStyle = ecss("--panel"); g.stroke(); g.fillStyle = ecss("--accent"); g.fill();
    }
    g.restore();
  }
  /** the Esc of the choice: the pop-up first, then the waiting button @returns {any} */
  const open = () => E.panels.find((/** @type {any} */ q) => q.type === "spec" && ST.get(q) && (ST.get(q)?.pend || ST.get(q)?.pop));
  ESC.registra({ id: "xic-scelta", prio: 29, aperto: () => !!open(), chiudi: () => {
    const p = open(); if (!p) return;
    const s = st(p);
    if (s.pop) closePop(p); else { s.pend = false; refresh(p); }
  } });
  // keys on the focused spectrum (not in a text field): the labelled peaks in order of m/z
  /** @param {string} id @param {string} key @param {string} label @param {() => string} name @param {number} d */
  const keyAction = (id, key, label, name, d) => AZIONI.register({ id, views: ["spec"], group: "xic", menu: false, shortcut: { key, where: "chart", label },
    name, available: (/** @type {any} */ c) => !whyNot(c.p) && !!c.p._a && labelled(c.p).length > 0, run: (/** @type {any} */ c) => step(c.p, d) });
  keyAction("spec.xicPrev", ",", "scorc.xicPrev", () => T("scorc.xicPrev"), -1); keyAction("spec.xicNext", ".", "scorc.xicNext", () => T("scorc.xicNext"), 1);

  /** Starts the requests of the XIC panel about to be created in the current tab (getXic memoises them): they run while addPanel builds the DOM, and draw() finds them done or under way. @param {any} tr */
  function prefetch(tr) {
    if (Array.isArray(tr) || tr.channel) return;      // read through the engine's lazy module: draw() asks
    try {
      const p = { tab: E.tab, tol: TOL0 };
      scanFiles(shownFor(p)).forEach((/** @type {any} */ f) => { getXic(f.k, ...(tr.ion && window.HR ? HR.xicArgs(f, tr, p) : [tr.mz, tr.w ?? p.tol]), f.lv).catch(() => {}); });
    } catch (e) { /* draw() asks again */ }
  }

  /** @type {any} */ (window).XICBTN = { frag, fragPeak, fragOne, ui, wire, press, openPop, prefetch, setLens, setUvLens, setFull, syncFull, lens, click, target, lensArgs, commit, mark, sync, chosen: (/** @type {any} */ p) => { const s = ST.get(p); return s && s.sel ? s.sel.m : null; }, pending: (/** @type {any} */ p) => { const s = ST.get(p); return !!(s && s.pend); } };
  E.panels.forEach((/** @type {any} */ p) => { if (p.type === "spec" && p.el) wire(p); });
})();
