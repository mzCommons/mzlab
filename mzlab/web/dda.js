// @ts-strict
// @ts-noany
"use strict";
// Data-dependent acquisition (DDA / IDA): the Full Scan (MS1) and the MS2 scans it triggered, one under the other (classic script, loaded after hr.js).
//
// The "trio" is three ordinary panels treated as one block:
//   c  = chromatogram (TIC, or the XIC of an ion the student follows), full width
//   s1 = Full Scan (the linked spectrum of c)            \  both full width, one under the other:
//   s2 = MS2 scan (p.dda = s1.id, p.dock = s1.id)        /  MS1 above, MS2 below
// A flag (▼) above every peak of the Full Scan that started an MS2; a click shows that MS2 in s2. The MS2 scans of the file come from /api/dda
// (one answer per file, kept here), a single scan from /api/scan (never merged into bins). Every entry point is inside try/catch: if something
// is wrong here the other panels keep working.
/** @param {(id: string) => Bag | null} byId @param {(f: Bag | undefined) => string} phys */
function ddaEdges(byId, phys) {
  // The stack asks about consecutive rows. A shared row keeps its own spacing,
  // even when a narrow host wraps its panels. Extra MS2s share the primary's slot.
  const shared = (/** @type {Bag} */ p) => p.riga != null && E.panels.some((/** @type {Bag} */ q) =>
    q !== p && q.el && !q.extra && q.full && q.tab === p.tab && q.riga === p.riga);
  function joined(/** @type {Bag} */ a, /** @type {Bag} */ b) {
    if (!a || !b || a.tab !== b.tab || b.type !== "spec" || b.extra) return false;
    if (a.type === "chrom" || a.type === "xic") {
      return b.link === a.id && b.duo != null && !!byId(b.duo) && (!a.ks || a.ks.includes(b.k)) && !shared(a) && !shared(b);
    }
    if (a.type !== "spec" || a.duo !== b.id || b.dda !== a.id || b.dock !== a.id || shared(a) || shared(b)) return false;
    const f = E.files[a.k], g = E.files[b.k];
    return !!phys(f) && phys(f) === phys(g) && (!f.polarity || !g.polarity ||
      f.polarity === "unknown" || g.polarity === "unknown" || f.polarity === g.polarity);
  }
  // Apply the matching corners only where the actual edges touch (including during a drag).
  function seam(/** @type {Bag} */ a, /** @type {Bag} */ b, /** @type {Bag[]} */ row) {
    if (!a || Math.abs(a.y + a.h - b.y) > 0.5 || !joined(a, b)) return;
    a.el.classList.add("jt");
    row.forEach(q => q.el.classList.add("jb"));
  }
  return { joined, seam, shared };
}

function ddaIndex(/** @type {Bag} */ j) {
  const idx = new Map(j.sid.map((/** @type {string | number} */ s, /** @type {number} */ i) => [s, i])), byParent = new Map();
  j.parent.forEach((/** @type {number} */ p, /** @type {number} */ i) => { if (p != null) { let l = byParent.get(p); if (!l) byParent.set(p, l = []); l.push(i); } });
  return { ...j, idx, byParent, ms1pos: new Map(j.ms1.sid.map((/** @type {string | number} */ s, /** @type {number} */ i) => [s, i])) };
}

/** Scan numbers belong to one file: before a scan of the file of item `k` is asked, the Full Scan `s1` goes to that file (shown, if it was not). @param {Pannello} s1 @param {number} k */
function ddaFile(s1, k) {
  const id = (/** @type {Bag | undefined} */ f) => f ? `${String(f.file).split("#")[0]}|${f.polarity || ""}` : "", want = id(E.files[k]);
  if (!want || id(E.files[s1.k ?? -1]) === want) return;
  const full = E.files.find((/** @type {FileAperto} */ f) => !f.gone && f.kind === ESP.full && id(f) === want); if (!full) return;
  if (!full.vis) setVisOf([full], true);
  COMMANDS.run("panel.source", s1, () => { s1.k = full.k; }); ctl(s1);
}

const DDA = (() => {
  const NEAR_MIN = 1.0, NEAR_MAX = 5; // Nearby Precursors (Thermo FreeStyle): MS2 scans of the same ion within +-1.0 min, at most 5 (the closest in time)
  const OFF = I18N.t("dda.off");
  const byId = (/** @type {string} */ id) => E.panels.find((/** @type {Bag} */ q) => q.id === id && q.el) || null;
  const phys = (/** @type {Bag | null | undefined} */ f) => (f && f.file ? f.file.split("#")[0] : "");
  const fail = (/** @type {string} */ where, /** @type {unknown} */ e) => { console.info("DDA", where, e); try { nearMsg(OFF); } catch (_) { /* no message possible */ } return false; };

  // ---------------------------------------------------------------- the MS2 scans of a file (one request per file, memo + sync copy)
  const DATA = {}, store = () => FILEMEM.map(DATA), asked = new Set();            // physical file name + polarity -> prepared data; asked: the names read once
  const keyOf = (/** @type {number} */ k) => phys(E.files[k]) + "|" + (E.files[k]?.polarity || "");
  function get(/** @type {number} */ k) {
    const key = keyOf(k), kept = store(); asked.add(key);
    return memo(`dda|${key}`, () => J(`api/dda?k=${k}` + HR.q()).then((/** @type {Bag} */ j) => { const d = ddaIndex(j); kept.set(key, d); return d; }));
  }
  const again = (/** @type {number} */ k) => { if (asked.has(keyOf(k)) && !CACHE.has(`dda|${keyOf(k)}`)) get(k).then(redrawSoon, () => {}); return null; };      // the places changed: read again, then drawn
  const ready = (/** @type {number} */ k) => store().get(keyOf(k)) || again(k);          // already loaded? (drawing code cannot wait)
  const preload = (/** @type {number} */ k) => get(k).catch(() => null);
  function ms2Item(/** @type {FileAperto} */ f) {
    const missing = (/** @type {Bag} */ x) => !x.polarity || x.polarity === "unknown";
    const candidates = E.files.filter((/** @type {FileAperto} */ x) => x.kind === "ms2" && phys(x) === phys(f));
    if (!missing(f)) {
      const exact = candidates.find((/** @type {FileAperto} */ x) => x.polarity === f.polarity);
      if (exact) return exact;
    }
    // Without a declared polarity never let file order choose between possible spectra.
    const fallback = missing(f) ? candidates : candidates.filter(missing);
    return fallback.length === 1 ? fallback[0] : undefined;
  }
  const tolOf = (/** @type {FileAperto} */ f, /** @type {number} */ mz) => { const t = HR.tolDa(f, mz, 2); return t != null ? t : 0.5; };

  const scanCache = (/** @type {number} */ k, /** @type {string | number} */ sid) => memo(`dsc|${keyOf(k)}|${sid}`, () => J(`api/scan?k=${k}&sid=${sid}` + HR.q()));
  const avgCache = (/** @type {number} */ k, /** @type {(string | number)[]} */ sids) => memo(`dav|${keyOf(k)}|${sids.join(",")}`, () => J(`api/scanavg?k=${k}&sids=${sids.join(",")}` + HR.q()));

  // ---------------------------------------------------------------- layout: the MS2 panel docked to the right of its Full Scan
  const docked = (/** @type {Bag} */ p) => !!(p && p.extra);                                // only the extra MS2 panels sit beside the first one, under the Full Scan (which keeps the whole width)
  const extras = (/** @type {Bag} */ s1) => E.panels.filter((/** @type {Bag} */ q) => q.extra && q.dda === s1.id && q.el);
  // a file whose MS2 are tied to its Full Scans: DDA, or DIA windows fragmented every cycle (the engine's `dda` leaves DIA and PRM out since #4544, the trio keeps DIA)
  const dia = (/** @type {Bag} */ f) => Array.isArray(f.acq) && f.acq.includes("DIA");
  const trio = (/** @type {Bag} */ f) => !!f && (f.dda || dia(f));
  // an MS2 with neither a precursor nor an isolation window (MSe, all-ion) fragments every ion of its cycle
  const allIons = (/** @type {Bag} */ D, /** @type {number} */ i) => D.lo[i] == null && D.hi[i] == null && D.prec[i] == null && D.tgt[i] == null;
  const holds = (/** @type {Bag} */ D, /** @type {number} */ i, /** @type {number} */ m) => allIons(D, i) || (D.lo[i] != null && D.lo[i] <= m && D.hi[i] >= m);
  const target = (/** @type {Bag} */ s1) => { const a = E.active; return a && a.dda === s1.id && a.el ? a : byId(s1.duo); };   // the MS2 panel that receives the next choice: the active one of this Full Scan, else the first
  const { joined, seam, shared } = ddaEdges(byId, phys);
  const set = (/** @type {Pannello} */ q, /** @type {Bag} */ o) => { let ch = false; for (const k in o) if (Math.abs((q[k] || 0) - o[k]) > 0.5) { q[k] = o[k]; ch = true; } if (ch) apply(q); return ch; };
  function sync() {
    try {
      let W = 0;                                     // read only when a trio exists: the width forces a layout, and sync runs on every panel change
      E.panels.forEach((/** @type {Bag} */ q) => { if (q.el) { q.el.classList.toggle("jb", false); q.el.classList.toggle("jt", false); q.el.classList.toggle("dk", false); } });
      E.panels.forEach((/** @type {Bag} */ s2) => {
        if (s2.dock == null || !s2.el) return;
        const s1 = byId(s2.dock); if (!s1) return;
        if (s2.extra) return;
        const c = s1.link != null ? byId(s1.link) : null;
        seam(c, s1, [s1]);
        if (shared(s2)) return;
        W ||= hostWidth();
        if (!shared(s1)) set(s1, { x: 0, w: W });
        const row = [s2, ...extras(s1)], g = LAYOUT.geometria([{ voci: row.map(q => ({ id: q.id, h: s2.h })) }], W, 0, 0);
        row.forEach(q => { const r = g.rett.find((/** @type {Bag} */ t) => t.id === q.id); set(q, { x: r.x, w: r.w, y: s2.y, h: s2.h }); q.el.classList.add("dk"); });
        seam(s1, s2, row);
      });
    } catch (e) { console.info("DDA sync", e); }
  }

  // ---------------------------------------------------------------- creation
  function make(/** @type {Pannello} */ c, /** @type {Bag} */ s1) {
    try {
      const f = E.files[s1.k]; if (!trio(f) || f.kind !== "full") return null;
      const f2 = ms2Item(f); if (!f2) return null;
      if (byId(s1.duo)) return byId(s1.duo);
      const s2 = addPanel("spec", { tab: s1.tab, level: 2, k: f2.k, dda: s1.id, dock: s1.id, sid: null, ion: null, title: "MS2", x: 0, y: s1.y, w: s1.w, h: s1.h, full: true });
      s1.duo = s2.id;
      stackAfter(s2, s1); relayout(); fitHost();
      ctl(c); preload(f.k).then(() => { draw(c); draw(s1); });
      return s2;
    } catch (e) { fail("make", e); return null; }
  }
  // one more MS2 panel next to the others, under the same Full Scan (it takes the next choice: it is made the active panel)
  function addMs2(/** @type {Bag} */ s1) {
    try {
      const s2 = byId(s1.duo), f2 = s2 && E.files[s2.k]; if (!s2 || !f2) return null;
      const q = addPanel("spec", { tab: s1.tab, level: 2, k: f2.k, dda: s1.id, dock: s1.id, extra: true, sid: null, ion: null, title: "MS2", x: 0, y: s2.y, w: s2.w, h: s2.h, full: true });
      relayout(); fitHost(); ctl(q); draw(q); setActive(q); uiSave();
      return q;
    } catch (e) { fail("addMs2", e); return null; }
  }
  // right click on a chromatogram or a Full Scan of a DDA file: bring the MS2 panel back if it was closed
  function ensure(/** @type {Bag} */ p) {
    const s1 = p.type === "chrom" ? E.panels.find((/** @type {Bag} */ q) => q.type === "spec" && q.link === p.id && q.el) : p, c = p.type === "chrom" ? p : byId(p.link);
    if (!s1 || !c || byId(s1.duo)) return;
    make(c, s1);
  }
  function restored(/** @type {Bag} */ made) {                                             // after a reload: the trio is back, load its data
    try { sync(); made.forEach((/** @type {Bag} */ q) => { if (q.dda != null && q.el) { const f = E.files[q.k]; const s1 = byId(q.dda); if (s1) preload(s1.k).then(() => { draw(s1); draw(q); const c = byId(s1.link); if (c) draw(c); }); } }); } catch (e) { fail("restored", e); }
  }
  function onClose(/** @type {Bag} */ p) {
    try {
      if (p.duo != null) {
        // Batch removal can close the child synchronously. A second close would mask the file undo.
        // An undo or a redo records nothing: the redo finds the close of the child as its own next step, the undo of an opening takes the child along.
        const doing = HISTORY ? HISTORY.doing() : "";
        const closeLater = (/** @type {Bag} */ child) => setTimeout(() => {
          if (doing === "redo" || !E.panels.includes(child)) return;
          if (doing) { closePanel(/** @type {Pannello} */ (child)); relayout(); } else child.el?.querySelector(".x")?.click();
        }, 0);
        extras(p).forEach(closeLater);
        const s2 = byId(p.duo);
        p.duo = null;
        if (s2) closeLater(s2);
      }
      if (p.dda != null && !p.extra) { const s1 = byId(p.dda); if (s1) { s1.duo = null; ctl(/** @type {Pannello} */ (s1)); } }
    } catch (e) { console.info("DDA close", e); }
  }

  // ---------------------------------------------------------------- choosing an MS2
  // what the MS2 panel says while it has nothing to show (null = it can draw)
  function waiting(/** @type {Bag} */ p) {
    if (p.sid != null || (p.avg && p.avg.length)) return null;
    const s1 = byId(p.dda), D = s1 && ready(s1.k);
    if (p.ion != null && D) {                                              // an ion was followed but the instrument never took an MS2 of it
      const f = E.files[p.k], dec = HR.prof(f, 2).dec, txt = I18N.t("dda.none", { ion: p.ion.toFixed(dec) });
      const mixed = p._mixed ?? (p._mixed = D.sid.map((/** @type {unknown} */ _, /** @type {number} */ i) => i).filter((/** @type {number} */ i) => holds(D, i, p.ion)));
      return mixed.length ? txt + " " + I18N.t("dda.mixed", { n: mixed.length }) : txt;
    }
    return window.DDAMARK ? window.DDAMARK.why(_in, p) : I18N.t("dda.click");
  }
  // the MS2 panel reads its scans by id from the Full Scan item above it (ctl() keeps a spectrum on a ticked Full Scan item; another DDA file may be shown since)
  const own = (/** @type {Pannello} */ s2, /** @type {FileAperto} */ f) => { if (s2.k !== f.k) { s2.k = f.k; ctl(s2); } };
  // a marker clicked on the Full Scan: the MS2 panel is brought to the middle of the view, so it is seen whole (smooth unless the system asks for less motion)
  const reveal = (/** @type {Bag} */ s2) => { try { s2.el?.scrollIntoView({ block: "center", inline: "nearest", behavior: matchMedia("(prefers-reduced-motion: reduce)").matches ? "auto" : "smooth" }); } catch (e) { /* no scrolling area: nothing to do */ } };
  async function selectMs2(/** @type {Pannello} */ s2, /** @type {string | number} */ sid, /** @type {Bag} */ o = {}) {
    try {
      const s1 = byId(s2.dda); if (!s1) return false;
      const c = s1.link != null ? byId(s1.link) : null, f = E.files[s1.k];
      const D = await get(f.k), i = D.idx.get(sid); if (i == null) return false; own(s2, f);
      /** @type {Bag} */ (s2).diaPeak = dia(f) && o.ms1Mz != null && holds(D, i, o.ms1Mz) ? { sid, mz: o.ms1Mz } : null;
      s2.sid = sid; s2.avg = null; s2.auto = !!o.auto; s2.r0 = D.rt[i] - 1e-4; s2.r1 = D.rt[i] + 1e-4;
      s1.ddaSel = { sid, i };
      const dec = HR.prof(E.files[/** @type {number} */ (s2.k)], 2).dec;
      s2.title = D.prec[i] != null ? I18N.t("dda.ms2Title", { mz: D.prec[i].toFixed(dec) }) : "MS2"; ctl(s2);
      if (c && D.parent[i] != null && o.parent !== false) {            // the cursor goes to the parent Full Scan, which s1 shows exactly
        const prt = D.prt[i];
        c.cur = prt; c.sel = null;
        if (c._a && c.zoom && (prt < c.zoom[0] || prt > c.zoom[1])) { const w = c.zoom[1] - c.zoom[0]; c.zoom = clampView(prt - w / 2, prt + w / 2, c._a.full[0], c._a.full[1]); }
        draw(c); pushLinked(c, prt - 1e-4, prt + 1e-4, s1.k, true);
        if (o.zoom !== false && D.lo[i] != null) { const m = o.zoomMz ?? D.tgt[i] ?? D.prec[i]; if (m != null) { pushZh(s1); s1.zoom = o.zoomMz != null ? [m - 5, m + 5] : [Math.min(m - 5, D.lo[i]), Math.max(m + 5, D.hi[i])]; } }          // the Full Scan goes to the precursor, or to the whole window of a DIA scan (Backspace: whole range)
      }
      draw(s2); draw(s1); uiSave();
      return true;
    } catch (e) { return fail("selectMs2", e); }
  }
  // the MS2 scans of the file in the order of the acquisition, optionally only those of the followed ion
  function list(/** @type {Pannello} */ s2, /** @type {Bag} */ D, allowWindows = true) {
    const f = E.files[/** @type {number} */ (s2.k)], out = [];
    for (let i = 0; i < D.sid.length; i++) {
      if (s2.ion != null && !(D.prec[i] != null && Math.abs(D.prec[i] - s2.ion) <= tolOf(f, s2.ion))) continue;
      out.push(i);
    }
    if (allowWindows && s2.ion != null && !out.length)                                      // never fragmented itself: the MS2 scans whose isolation window contained it
      for (let i = 0; i < D.sid.length; i++) if (holds(D, i, s2.ion)) out.push(i);
    return out;
  }
  async function step(/** @type {Pannello} */ s2, /** @type {number} */ d) {
    if (s2._pre) return /** @type {any} */ (window).TICPROV.stepChild(d); try {      // _pre: the file is still being indexed
      const s1 = byId(s2.dda), f = E.files[s1.k], D = await get(f.k);
      if (s2.sid == null) {                                                // nothing shown yet: the first MS2 after (before) the chromatogram cursor, else the first / last one
        const l0 = list(s2, D); if (!l0.length) return false;
        const c = s1.link != null ? byId(s1.link) : null, t = c && c.cur != null ? c.cur : s1.r0;
        let at = d > 0 ? l0[l0.length - 1] : l0[0];
        if (t != null) { const k = d > 0 ? l0.findIndex(i => D.rt[i] >= t) : l0.length - 1 - [...l0].reverse().findIndex(i => D.rt[i] <= t); if (k >= 0 && k < l0.length) at = l0[k]; }
        return selectMs2(s2, D.sid[at], { zoom: false });
      }
      const lst = list(s2, D), here = D.idx.get(s2.sid); let j = -1;
      if (d > 0) j = lst.find(i => i > here) ?? -1; else for (let q = lst.length - 1; q >= 0; q--) if (lst[q] < here) { j = lst[q]; break; }
      if (j < 0) { nearMsg(I18N.t(d > 0 ? (s2.ion != null ? "dda.lastIon" : "dda.last") : (s2.ion != null ? "dda.firstIon" : "dda.first"))); return false; }
      return selectMs2(s2, D.sid[j], { zoom: false });
    } catch (e) { return fail("step", e); }
  }
  // arrows with the MS2 panel active
  function key(/** @type {KeyboardEvent} */ e, /** @type {number} */ dir) {
    try {
      const ap = fsPanelOr(); if (!ap || ap.dda == null || !window.DDA) return false;
      e.preventDefault(); step(ap, dir); return true;
    } catch (er) { return fail("key", er); }
  }
  const fsPanelOr = () => (typeof fsPanel === "function" && fsPanel()) || E.active;
  // a triangle on the chromatogram: its MS2 appears in the trio
  function onTri(/** @type {Bag} */ c, /** @type {Bag} */ tt) {
    try {
      const s1 = E.panels.find((/** @type {Bag} */ q) => q.type === "spec" && q.link === c.id && q.duo != null && q.el), s2 = s1 && target(s1);
      if (!s2 || tt.sid == null) return false;
      selectMs2(s2, tt.sid); return true;
    } catch (e) { return fail("onTri", e); }
  }
  // triangles of the chromatogram of a trio: the MS2 of the file (only the followed ion)
  function events(/** @type {Bag} */ c, /** @type {number} */ k) {
    try {
      const s1 = E.panels.find((/** @type {Bag} */ q) => q.type === "spec" && q.link === c.id && q.duo != null && q.el); if (!s1) return null;
      const s2 = byId(s1.duo), D = s2 && ready(s1.k); if (!D || E.files[k] !== E.files[s1.k]) return null;
      const out = (s2.ion != null ? list(s2, D) : D.sid.map((/** @type {unknown} */ _, /** @type {number} */ i) => i)).map((/** @type {number} */ i) => [D.rt[i], D.prec[i], D.sid[i]]);
      out.k2 = s2.k; return out;
    } catch (e) { console.info("DDA events", e); return null; }
  }

  // ---------------------------------------------------------------- drawing of the MS2 panel
  const dataOf = (/** @type {Bag} */ p) => {                                                   // like the answer of /api/spectrum: mz, y, scans
    const mk = (/** @type {Bag} */ j) => ({ mode: j.pmz ? "profile" : "centroid", mz: j.mz, y: j.y, ...(j.pmz ? { pmz: j.pmz, py: j.py } : {}), scans: j.n || 1, sid: j.sid ?? null, i0: null, n: null, scan: j });
    if (p.avg && p.avg.length > 1) return avgCache(p.k, p.avg).then((/** @type {Bag} */ j) => { p._scan = j; return mk(j); });
    return scanCache(p.k, p.sid).then((/** @type {Bag} */ j) => { p._scan = j; return mk(j); });
  };
  const fmt1 = (/** @type {number} */ v) => (+v).toFixed(2).replace(/\.?0+$/, "");
  function caption(/** @type {Bag} */ p) {
    const j = p._scan; if (!j) return;
    const parts = [];
    if (p.avg && p.avg.length > 1) parts.push(I18N.t("dda.scanAvgOf", { n: p.avg.length }));
    else {
      const D = ready(p.k), i = D && D.idx.get(p.sid);
      parts.push(I18N.t("dda.scanNo", { n: j.no ?? j.sid + 1 }));
      if (j.parent != null) parts.push(I18N.t("dda.scanParent", { n: j.parent_no ?? j.parent + 1 }));
    }
    if (j.act) parts.push(j.act);
    if (j.ce != null) parts.push(j.nce ? `NCE ${fmt1(j.ce)}` : `CE ${fmt1(j.ce)} eV`);
    if (j.lo != null && j.hi != null) parts.push(I18N.t("dda.isolation", { w: fmt1((j.hi - j.lo) / 2) }));
    if (j.lo != null && j.hi != null && j.prec != null && (j.prec < j.lo || j.prec > j.hi)) parts.push(I18N.t("dda.ionOutside", { mz: (+j.prec).toFixed(4) }));          // the trailer's ion lies outside the window: say so, the window is what was fragmented
    p.leg.innerHTML = `<span style="font-variant-numeric:tabular-nums">${EH(parts.join(" · "))}</span>`;
    const t = p.el.querySelector(".ttl"); if (t && j.filter) t.title = "T: " + j.filter;
  }

  // ---------------------------------------------------------------- what is drawn on top of the spectra
  // the markers (dda-marcatori.js, loaded on the first drawing of a DDA trio; the panel is drawn again once it is there)
  function decorate(/** @type {Bag} */ p, /** @type {CanvasRenderingContext2D} */ g, /** @type {(v: number) => number} */ X, /** @type {(v: number) => number} */ Y, /** @type {number} */ W, /** @type {Bag} */ c) {
    try {
      if (p.dda == null && p.duo == null) return;
      const K = window.DDAMARK; if (!K) { loadScript("m:dda-marcatori.js").then(() => drawSoon(p), (/** @type {unknown} */ e) => console.info("DDA markers", e)); return; }
      if (p.dda != null) K.ms2(_in, p, g, X, Y, W); else K.full(_in, p, g, X, Y, W, c);
    } catch (e) { console.info("DDA decorate", e); }
  }
  // a click inside a flag
  function click(/** @type {Bag} */ p, /** @type {number} */ px, /** @type {number} */ py) {
    try {
      if (p.duo == null || !p._a || !p._a.lbls) return false;
      if (p.rul || (p.meas && p.meas.ref != null)) return false;                 // the ruler is on: a click on a flag measures that peak, it does not open the MS2
      const l = window.DDAMARK && DDAMARK.flagAt(p, px, py);
      const s2 = target(p), D = ready(E.files[p.k].k); if (!s2 || !D) return false;
      if (!l) return peak(p, s2, D, px, py);
      if (l.fl != null) { selectMs2(s2, D.sid[l.fl], l.keep ? { parent: false, zoom: false } : {}).then(() => reveal(s2)); return true; }      // keep: a flag of an averaged Full Scan, which stays as it is
      s2.ion = D.prec[l.nb[0]]; s2._mixed = null;                                // a peak fragmented in another scan: the closest MS2 in time, the Full Scan stays where it is
      selectMs2(s2, D.sid[l.nb[0]], { parent: false }).then(() => reveal(s2)); return true;
    } catch (e) { return fail("click", e); }
  }

  // ---------------------------------------------------------------- right click: average of the MS2 of an ion, follow an ion
  // a click on a peak, away from the flags: its MS2 (dda-marcatori.js `peak`); the ruler, a measure and the waiting XIC button keep their click
  function peak(/** @type {Bag} */ p, /** @type {Pannello} */ s2, /** @type {Bag} */ D, /** @type {number} */ px, /** @type {number} */ py) {
    const X = window.XICBTN; if (!window.DDAMARK || !p._a.snap || p.rul || (p.meas && p.meas.ref != null) || (X && X.pending(p))) return false;
    const b = p._a.snap(px), h = b && DDAMARK.peak(_in, p, b.m); if (!h) return false;
    if (X) X.click(p, px, py);                                                // the peak is also the one of the XIC button, as a plain click makes it
    if (h.near) { s2.ion = D.prec[h.j]; s2._mixed = null; nearMsg(I18N.t("dda.peak.near", { d: Math.abs(D.rt[h.j] - h.rt).toFixed(2) })); }
    selectMs2(s2, D.sid[h.j], { ms1Mz: b.m, ...(dia(E.files[p.k]) ? { zoomMz: b.m } : {}), ...(h.keep ? { parent: false, zoom: false } : h.near ? { parent: false } : {}) }).then(() => reveal(s2)); return true;
  }
  function lowerBound(/** @type {number[]} */ a, /** @type {number} */ v) { let lo = 0, hi = a.length; while (lo < hi) { const m = (lo + hi) >> 1; if (a[m] < v) lo = m + 1; else hi = m; } return lo; }
  function nearest(/** @type {number[]} */ a, /** @type {number} */ v) { if (!a.length) return -1; const i = lowerBound(a, v); if (i <= 0) return 0; if (i >= a.length) return a.length - 1; return Math.abs(a[i] - v) < Math.abs(a[i - 1] - v) ? i : i - 1; }
  // the MS2 of an ion around a retention time: within +-NEAR_MIN min, the NEAR_MAX closest in time, in order of acquisition
  function around(/** @type {Bag} */ D, /** @type {FileAperto} */ f, /** @type {number} */ ion, /** @type {number} */ rt) {
    const t = tolOf(f, ion), l = [];
    for (let i = lowerBound(D.rt, rt - NEAR_MIN); i < D.sid.length && D.rt[i] <= rt + NEAR_MIN + 1e-9; i++) if (D.prec[i] != null && Math.abs(D.prec[i] - ion) <= t) l.push(i);
    return l.sort((u, v) => Math.abs(D.rt[u] - rt) - Math.abs(D.rt[v] - rt)).slice(0, NEAR_MAX).sort((u, v) => u - v);
  }
  async function average(/** @type {Bag} */ s1, /** @type {number} */ ion, /** @type {number} */ rt) {
    try {
      const s2 = byId(s1.duo), f = E.files[s1.k], D = await get(f.k), l = around(D, f, ion, rt);
      if (!s2 || !l.length) return false;
      if (l.length === 1) return selectMs2(s2, D.sid[l[0]], { parent: false, zoom: false }); own(s2, f);
      const dec = HR.prof(E.files[s2.k], 2).dec;
      s2.ion = ion; s2.sid = null; s2.auto = false; s2.avg = l.map(i => D.sid[i]); s2._mixed = null;
      s2.title = I18N.t("dda.avgTitle", { n: l.length, mz: ion.toFixed(dec) }); s2.r0 = D.rt[l[0]]; s2.r1 = D.rt[l[l.length - 1]]; ctl(s2); draw(s2); draw(s1); uiSave();
      return true;
    } catch (e) { return fail("average", e); }
  }
  // the precursor intensity of the MS2 `idx` of D (precursor mz): the index's, else (a Thermo .raw has none) read by Rust from their parent
  // survey scans, only those of this precursor (/api/dda_window mz&tol over the parents' RT)
  async function pints(/** @type {number} */ k, /** @type {Bag} */ D, /** @type {number[]} */ idx, /** @type {number} */ mz, /** @type {number} */ tol) {
    const own = (/** @type {number} */ i) => D.pint[i] || 0;
    let r0 = Infinity, r1 = -Infinity;
    for (const i of idx) if (D.pint[i] == null && D.prt[i] != null) { r0 = Math.min(r0, D.prt[i]); r1 = Math.max(r1, D.prt[i]); }
    if (r0 > r1) return own;
    const w = await J(`api/dda_window?k=${k}&r0=${r0 - 1e-3}&r1=${r1 + 1e-3}&mz=${mz}&tol=${tol}` + HR.q()), m = new Map();
    for (const g of (w && w.groups) || []) g.sid.forEach((/** @type {number} */ s, /** @type {number} */ n) => m.set(s, g.pint[n]));
    return (/** @type {number} */ i) => D.pint[i] ?? m.get(D.sid[i]) ?? 0;
  }
  const top = (/** @type {number[]} */ idx, /** @type {(i: number) => number} */ v) => idx.reduce((b, i) => (v(i) > v(b) ? i : b), idx[0]);
  // "Follow ion in MS2": its XIC appears right under the chromatogram, the Full Scan and the MS2 follow the XIC, only its MS2 are shown
  async function follow(/** @type {Bag} */ s1, /** @type {number} */ mz) {
    try {
      const s2 = byId(s1.duo), c = s1.link != null ? byId(s1.link) : null, f = E.files[s1.k]; if (!s2 || !c) return false;
      const D = await get(f.k);
      s2.ion = mz; s2.avg = null; s2.sid = null; s2._mixed = null; s2.title = "MS2"; s2.r0 = s2.r1 = null;
      const x = xicDirect(mz, c); if (!x) return false;
      x.ms2tri = true; x.cur = c.cur; c.ms2tri = false;
      s1.link = x.id; s1.src = x.id; x.ddaFollow = true;
      relayout(); fitHost(); ctl(x); ctl(s2); draw(c);
      const windows = dia(f), lst = list(s2, D, windows);      // an exact precursor for DDA; isolation windows for DIA, then of the cycle of the Full Scan shown
      if (lst.length) await selectMs2(s2, D.sid[top(lst, windows && s1.r0 != null ? (/** @type {number} */ i) => -Math.abs((D.prt[i] ?? D.rt[i]) - (s1.r0 + (s1.r1 ?? s1.r0)) / 2) : await pints(f.k, D, lst, mz, tolOf(E.files[s2.k], mz)))], windows ? { zoomMz: mz, ms1Mz: mz } : {});
      else { draw(s2); draw(s1); }
      draw(x); uiSave(); return true;
    } catch (e) { return fail("follow", e); }
  }
  // MS2 scans of the shown Full Scan whose precursor is the peak m (within the tolerance of the Banco), closest first: [{ j, prec }].
  // With o.rt = [t0, t1] (or null: any time) the scans are those of the whole file, not of one Full Scan (p = { k }): the precursor m inside the RT window, the one closest to the middle of the window first
  // (an entry of the inclusion list of the method); each carries its `rt`.
  /** @param {Bag} p @param {number} m @param {Bag} [o] */ function ms2For(p, m, o) {
    try {
      if (m == null) return [];
      if (o) {
        const f = E.files[p.k], D = ready(f.k); if (!D) return [];
        const tol = tolOf(f, m), [t0, t1] = o.rt || [-Infinity, Infinity], mid = o.rt ? (t0 + t1) / 2 : null;
        return D.sid.map((/** @type {unknown} */ _, /** @type {number} */ j) => j).filter((/** @type {number} */ j) => { const q = D.tgt[j] ?? D.prec[j]; return q != null && Math.abs(q - m) <= tol && D.rt[j] >= t0 && D.rt[j] <= t1; })
          .map((/** @type {number} */ j) => ({ j, prec: D.tgt[j] ?? D.prec[j], rt: D.rt[j] })).sort((/** @type {Bag} */ a, /** @type {Bag} */ b) => (mid != null ? Math.abs(a.rt - mid) - Math.abs(b.rt - mid) : Math.abs(a.prec - m) - Math.abs(b.prec - m)));
      }
      if (p.duo == null || !p._a) return [];
      const f = E.files[p.k], D = ready(f.k), d0 = p._a.data[0].d; if (!D || d0.sid == null) return [];
      const tol = tolOf(f, m);
      return (D.byParent.get(d0.sid) || []).map((/** @type {number} */ j) => ({ j, prec: D.tgt[j] ?? D.prec[j] })).filter((/** @type {Bag} */ q) => q.prec != null && Math.abs(q.prec - m) <= tol).sort((/** @type {Bag} */ a, /** @type {Bag} */ b) => Math.abs(a.prec - m) - Math.abs(b.prec - m));
    } catch (e) { return []; }
  }
  // The MS2 scan of an entry of the inclusion list of the method (m/z, RT window), shown like a row of the list of precursors
  async function openEntry(/** @type {FileAperto} */ f, /** @type {number} */ mz, /** @type {number[] | null} */ rt) {
    try {
      const D = await get(f.k), q = ms2For({ k: f.k }, mz, { rt })[0]; if (!q) return false;
      return await showMs2(D, q.prec, q.j, f.k);
    } catch (e) { return fail("openEntry", e); }
  }
  const openMs2 = (/** @type {Bag} */ p, /** @type {number} */ j) => selectMs2(byId(p.duo), ready(E.files[p.k].k).sid[j]);
  function menu(/** @type {Bag} */ p, /** @type {number} */ px, /** @type {number} */ py, /** @type {Bag} */ m) {
    try {
      if (p.duo == null || !p._a) return [];
      const f = E.files[p.k], D = ready(f.k), out = [];
      const l = window.DDAMARK && DDAMARK.flagAt(p, px, py);
      const d0 = p._a.data[0].d, rt = D && d0.sid != null ? D.ms1.rt[D.ms1pos.get(d0.sid)] : null;
      if (l && D && rt != null) { const n = around(D, f, l.ion, rt).length; out.push({ label: I18N.t("dda.avg", { n }), tip: I18N.t("dda.avg.tip", { min: NEAR_MIN, max: NEAR_MAX }), fn: () => average(p, l.ion, rt) }); }
      const ion = l ? l.ion : m;
      out.push({ label: I18N.t("dda.add"), tip: I18N.t("dda.add.tip"), fn: () => addMs2(p) });
      if (ion != null) out.push({ label: I18N.t("dda.follow"), tip: I18N.t("dda.follow.tip"), fn: () => follow(p, ion) });
      return out;
    } catch (e) { console.info("DDA menu", e); return []; }
  }
  // little dots on every Full Scan of the trace of a followed ion (when the points are few enough to be told apart)
  function dots(/** @type {Bag} */ c, /** @type {CanvasRenderingContext2D} */ g, /** @type {(v: number) => number} */ X, /** @type {(v: number) => number} */ Y, /** @type {Bag[]} */ sr, /** @type {number} */ x0, /** @type {number} */ x1, /** @type {(s: Bag, v: number) => number} */ U) {
    try {
      const s1 = E.panels.find((/** @type {Bag} */ q) => q.type === "spec" && q.link === c.id && q.duo != null && q.el), s2 = s1 && byId(s1.duo); if (!s2 || s2.ion == null) return;
      for (const s of sr) {
        if (E.files[s.k] !== E.files[s1.k]) continue;
        let n = 0; s.x.forEach((/** @type {number} */ r) => { if (r >= x0 && r <= x1) n++; }); if (n >= 400) continue;
        g.save(); g.fillStyle = s.color; s.x.forEach((/** @type {number} */ r, /** @type {number} */ i) => { if (r < x0 || r > x1) return; g.beginPath(); g.arc(X(r), Y(U(s, s.ys[i])), 1.8, 0, 7); g.fill(); }); g.restore();
      }
    } catch (e) { console.info("DDA dots", e); }
  }

  // ---------------------------------------------------------------- list of the precursors (MS2 tab of a DDA file; the MSn Browser of Thermo, simplified)
  const listMode = () => E.tab === "ms2" && tabFiles("ms2").some((/** @type {FileAperto} */ f) => f.dda) && window.ms2Exps && ms2Exps().length > 8;
  const listBlock = () => `<div class="fgh"><span>${I18N.t("dda.list.head")}</span><em>${ms2Exps().length}</em></div><div class="fl pr" style="padding:6px 8px"><button id="ddalist" type="button" title="${I18N.t("dda.list.title")}">${I18N.t("dda.list.btn")}</button></div>`;
  // precursors grouped within the tolerance of the profile (ppm for high resolution, 0.5 Da otherwise): [{mz, n, rt0, rt1, idx}]
  function groups(/** @type {Bag} */ D, /** @type {FileAperto} */ f, /** @type {number} */ t0, /** @type {number} */ t1) {
    const idx = D.sid.map((/** @type {unknown} */ _, /** @type {number} */ i) => i).filter((/** @type {number} */ i) => D.prec[i] != null && (t0 == null || (D.rt[i] >= t0 && D.rt[i] <= t1))).sort((/** @type {number} */ a, /** @type {number} */ b) => D.prec[a] - D.prec[b]), out = [];
    let g = null;
    for (const i of idx) {
      const m = D.prec[i];
      if (g && m - g.anchor <= tolOf(f, g.anchor)) { g.idx.push(i); }
      else out.push(g = { anchor: m, idx: [i] });
    }
    return out.map(g => {
      const v = new Map(); g.idx.forEach(i => v.set(D.prec[i], (v.get(D.prec[i]) || 0) + 1));
      let rt0 = Infinity, rt1 = -Infinity; for (const i of g.idx) { const t = D.rt[i]; if (t < rt0) rt0 = t; if (t > rt1) rt1 = t; }
      return { mz: [...v.entries()].sort((a, b) => b[1] - a[1])[0][0], n: g.idx.length, rt0, rt1, idx: g.idx };
    });
  }
  async function openList() {
    try {
      const all = tabFiles("ms2").filter((/** @type {Bag} */ x) => x.dda), f = all.find((/** @type {FileAperto} */ x) => phys(x) === phys(E.files[E.cur])) || all[0]; if (!f) return;
      const D = await get(f.k), c = tabPanels("ms2").find((/** @type {Bag} */ p) => p.type === "chrom"), z = c && c.zoom ? c.zoom : null, dec = HR.prof(f, 2).dec;
      const G = groups(D, f, z ? z[0] : null, z ? z[1] : null), st = { col: "mz", dir: 1 };
      big(I18N.t("dda.list.head"), `<div class="sm muted" style="margin-bottom:6px">${all.length > 1 ? `<b>${EH(f.label)}</b> · ` : ""}${z ? I18N.t("dda.list.zoom", { n: G.length, t0: z[0].toFixed(2), t1: z[1].toFixed(2) }) : I18N.t("dda.list.all", { n: G.length })} ${I18N.t("dda.list.click")}</div><div style="max-height:62vh;overflow:auto"><table id="ddatb"></table></div>`, () => {
        const render = () => {
          const rows = G.map((/** @type {Bag} */ g, /** @type {number} */ k) => ({ g, k })).sort((a, b) => st.dir * ((st.col === "mz" ? a.g.mz - b.g.mz : st.col === "rt" ? a.g.rt0 - b.g.rt0 : a.g.n - b.g.n)));
          const ar = (/** @type {string} */ c2) => st.col === c2 ? (st.dir > 0 ? " ▲" : " ▼") : "";
          Q("#ddatb").innerHTML = `<tr><th data-c="mz" style="cursor:pointer">${I18N.t("dda.col.mz")}${ar("mz")}</th><th data-c="rt" style="cursor:pointer">${I18N.t("dda.col.rt")}${ar("rt")}</th><th class="num" data-c="n" style="cursor:pointer">${I18N.t("dda.col.n")}${ar("n")}</th></tr>` +
            rows.map(({ g, k }) => `<tr data-r="${k}" style="cursor:pointer"><td>${g.mz.toFixed(dec)}</td><td>${g.rt0.toFixed(2)}–${g.rt1.toFixed(2)} min</td><td class="num">${g.n}</td></tr>`).join("");
          Q("#ddatb").querySelectorAll("th[data-c]").forEach((/** @type {HTMLElement} */ h) => h.onclick = () => { st.dir = st.col === h.dataset.c ? -st.dir : 1; st.col = /** @type {string} */ (h.dataset.c); render(); });
          Q("#ddatb").querySelectorAll("tr[data-r]").forEach((/** @type {HTMLElement} */ r) => r.onclick = () => { Q("#bigdlg").close(); fromList(f, G[Number(r.dataset.r)]); });
        };
        render();
      });
    } catch (e) { fail("openList", e); }
  }
  // the Full Scan with its MS2 panel opens and the MS2 scan i of D is chosen, following the precursor ion
  async function showMs2(/** @type {Bag} */ D, /** @type {number} */ ion, /** @type {number} */ i, /** @type {number} */ k) {
    setTab("full", true);
    // the pair of panels is there once both exist and the Full Scan is drawn; a slow machine gets up to 5 s, then a message (a fixed pause was too short there and too long elsewhere)
    const pair = () => { const a = E.panels.find((/** @type {Bag} */ q) => q.type === "spec" && q.duo != null && q.el && q.tab === "full"), b = a && byId(a.duo); return a && b && a._a && b.el ? a : null; };
    let s1 = pair();
    for (const t0 = performance.now(); !s1 && performance.now() - t0 < 5000;) { await new Promise(r => setTimeout(r, 50)); s1 = pair(); }
    if (!s1) return nearMsg(I18N.t("dda.slow"));
    ddaFile(s1, k); const s2 = byId(s1.duo);
    s2.ion = ion; s2._mixed = null; s2.avg = null;
    await selectMs2(s2, D.sid[i]);
    const c = byId(s1.link); if (c) draw(c);
    return true;
  }
  async function fromList(/** @type {FileAperto} */ f, /** @type {Bag} */ g) {
    try { const D = await get(f.k); await showMs2(D, g.mz, top(g.idx, await pints(f.k, D, g.idx, g.mz, tolOf(f, g.mz))), f.k); } catch (e) { fail("fromList", e); }
  }
  // "Show the MS2 next to the Full Scan": the entry of the right-click menu when the MS2 panel is not there (closed, or an old notebook)
  function menuShow(/** @type {Bag} */ p) {
    try {
      const s1 = p.type === "chrom" ? E.panels.find((/** @type {Bag} */ q) => q.type === "spec" && q.link === p.id && q.el) : p.type === "spec" && p.link != null && p.dda == null ? p : null;
      if (!s1 || byId(s1.duo)) return null;
      const f = E.files[s1.k]; if (!trio(f) || f.kind !== "full") return null;
      return { label: I18N.t("dda.show"), tip: I18N.t("dda.show.tip"), fn: () => ensure(p) };
    } catch (e) { return null; }
  }

  // ---------------------------------------------------------------- style: joined panels
  const st = document.createElement("style");
  st.textContent = ".pnl.jt{border-bottom-left-radius:0;border-bottom-right-radius:0}.pnl.jb{border-top-left-radius:0;border-top-right-radius:0;border-top-color:transparent}";
  document.head.appendChild(st);

  // the actions of the spectrum menu (registry actions/1): the MS2 of a peak (high resolution), the DDA trio, the MS2 beside the Full Scan
  if (typeof AZIONI !== "undefined") {
    /** @param {any} c */
    const ms2Of = c => c.a?.hrp && c.has ? ms2For(c.p, c.m)[0] : null;
    AZIONI.register({ id: "spec.ms2", group: "ms2", views: ["spec"], visible: (/** @type {Bag} */ c) => !!c.a?.hrp, needs: "ms2f", available: (/** @type {Bag} */ c) => !!ms2Of(c), name: (/** @type {Bag} */ c) => I18N.t("ctx.spec.openMs2", { mz: ms2Of(c) ? ms2Of(c).prec.toFixed(mzd(c.p, 2)) : "…" }),
      aria: (/** @type {Bag} */ c) => I18N.t("ctx.spec.openMs2.aria", { mz: c.lab }), run: (/** @type {Bag} */ c) => { const q = ms2Of(c); if (q) openMs2(c.p, q.j); } });
    AZIONI.register({ id: "spec.dda", group: "dda", views: ["spec"], rows: (/** @type {Bag} */ c) => menu(c.p, c.px, c.py, c.m).map(/** @param {any} o */ o => ({ name: o.label, tip: o.tip, run: o.fn })) });
    AZIONI.register({ id: "chrom.ddaShow", group: "link", order: 1, views: ["chrom"], rows: (/** @type {Bag} */ c) => { const q = menuShow(c.p); return q ? [{ name: q.label, tip: q.tip, run: q.fn }] : []; } });
    AZIONI.register({ id: "spec.ddaShow", group: "link", order: 1, views: ["spec"], rows: (/** @type {Bag} */ c) => { const q = menuShow(c.p); return q ? [{ name: q.label, tip: q.tip, run: q.fn }] : []; } });
  }
  // the MS2 started from the survey scans of [r0, r1] min, grouped by precursor (Rust: /api/dda_window)
  const win = (/** @type {number} */ k, /** @type {number} */ r0, /** @type {number} */ r1) => memo(`ddw|${keyOf(k)}|${r0}|${r1}|${HR.q()}`, () => J(`api/dda_window?k=${k}&r0=${r0}&r1=${r1}` + HR.q()));
  const _in = { allIons, byId, ready, preload, tolOf, nearest, lowerBound, fmt1, NEAR_MIN, win, target, selectMs2 };
  return { NEAR_MIN, NEAR_MAX, trio, _in, addMs2, docked, joined, sync, make, ensure, restored, onClose, waiting, selectMs2, nearest, step, key, onTri, events, scanData: dataOf, caption, decorate, click, menu, ms2For, openMs2, menuShow, openEntry, showMs2, onFile: ddaFile, listMode, listBlock, openList, follow, average, dots, around, get, ready, preload, ms2Item, list };
})();
window.DDA = DDA;
