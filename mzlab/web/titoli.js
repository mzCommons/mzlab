// @ts-check
// The ONE naming scheme of the panels (table in docs/agenti/panel-titles.md): a title says only what the panel shows, never a file name.
// `nome(p, ctx)` is pure (tests/titoli_node.js); `di(p)` reads the page state.
(() => {
  const T = (/** @type {string} */ k, /** @type {any} */ a) => I18N.t(k, a);
  // experiment name and MRM test from esperimenti.js (ESP.mrm is a predicate)
  const MS2 = ESP.ms2, isMrm = ESP.mrm;
  /** «MS⁴»: the real level, whatever it is (MS^n of ion traps and Orbitraps) @param {number | string} l */
  const msSup = l => "MS" + String(l).replace(/\d/g, d => "⁰¹²³⁴⁵⁶⁷⁸⁹"[+d]);
  const fnm = (/** @type {number} */ v) => String(+(+v).toFixed(2));
  /** distinct precursors (0.6 Da) of the MS2 files shown @param {any[]} files */
  const nPrecOf = files => { const out = []; for (const f of files) for (const v of f.precursors || []) if (!out.some(u => Math.abs(u - v) < 0.6)) out.push(v); return out.length; };
  /** the scan with a fixed ion of a triple quadrupole that a file (or a part of it) holds: PREC (the fixed ion is the PRODUCT), NL / NG (a fixed loss or gain), "" for any other @param {any} f */
  const fixedScan = f => (/^(PREC|NL|NG)(?= |$)/.exec(f?.part ?? (f?.acq?.length === 1 ? f.acq[0] : "")) || [""])[0];
  /** @param {any} p @param {{ nPrec?: number, lv?: number, fixed?: boolean }} [ctx] fixed: `prec` is the fixed product of precursor-ion scans */
  function nome(p, ctx = {}) {
    const t = typeof p.title === "string" ? p.title : "";
    // DDA stores the instrument-formatted precursor in the title. Preserve its precision on reload.
    if (p.type === "spec" && p.dda != null && p.level === 2 && !p.uv) {
      if (t === "MS2") return "MS²";
      const mz = t.match(/(?:[0-9]+(?:\.[0-9]+)?|\?)$/)?.[0];
      if (mz && t === T("dda.ms2Title", { mz })) return T("panel.title.productOf", { ms: "MS²", prec: mz });
    }
    const own = t && t[0] !== "@" && !/^MS²$/.test(t);  // typed by the student: kept
    if (own) return t;
    const prec = p.prec != null && p.prec !== "" ? fnm(p.prec) : null;
    if (p.type === "chrom") {
      // several ticked channels keep kind "tic" (canali.js setMs): when the TIC itself is unticked, the first channel left names the panel
      const ch = Array.isArray(p.channels) ? p.channels : [], kind = ch.length && !ch.includes("tic") && ch[0] === "bpc" ? "bpc" : p.kind || "tic";
      if (kind === "pda") {
        if (p.mz0 == null) return T("panel.title.pdaAll");
        const read = new Set((p._a?.sr || []).map((/** @type {any} */ s) => s.primaryNm).filter(Boolean));
        if (read.size) return T("panel.title.pda", { nm: [...read].join(", ") });
        const a = fnm(p.mz0), b = p.mz1 != null && Math.abs(p.mz1 - p.mz0) > 1e-9 ? fnm(p.mz1) : null;
        return T("panel.title.pda", { nm: b ? `${a}–${b}` : a });
      }
      const K = kind === "bpc" ? T("ctl.kind.bpc") : kind === "tic" ? "TIC" : null;
      if (/^an:/.test(kind)) return /^an:cc_temp$/i.test(kind) ? T("ctl.an.cc_temp") : kind.slice(3);      // a detector channel: its name in the file
      if (!K) return T(`ctl.kind.${kind}`) === `ctl.kind.${kind}` ? String(kind).toUpperCase() : T(`ctl.kind.${kind}`);
      if (p.tab === MS2) {
        const ms = msSup(ctx.lv ?? 2);
        if (prec == null) return T(ctx.nPrec === 0 ? "panel.title.ticMs2" : "panel.title.ticMs2All", { ms });
        if (ctx.fixed) return T("panel.title.ticPrecOf", { prec });
        return (ctx.nPrec ?? 2) > 1 ? T("panel.title.ms2prec", { ms, prec }) : T("panel.title.ticMs2", { ms });  // one precursor: the trace IS the TIC
      }
      return prec != null ? T("panel.title.kindPrec", { kind: K, prec }) : K;
    }
    if (p.type === "spec") {
      if (p.uv) return T("panel.title.uv");
      const ms = msSup(p.level);
      if (p.level === 1 && p.duo != null) return ms;
      if (ctx.fixed && prec != null) return T("panel.title.precOf", { prec });
      if (p.level > 1) return prec != null ? T("panel.title.productOf", { ms, prec }) : ms;
      return T("panel.title.spectrum");      // a plain spectrum: «Spectrum · 14.33 min» reads better than «MS¹» (owner, 8 Dec); MS² and up keep their level
    }
    if (p.type === "xic") return (p.traces || []).length === 1 ? T("panel.title.xicOne", { label: p.traces[0].label }) : T("panel.title.xic");
    if (isMrm(p)) {
      const sim = t === "@sim" || t === "@mrm" && !!window.SIMUI && typeof shownFor === "function" && SIMUI.panelSim(p), trs = Array.isArray(p.tr) ? p.tr : p.tr ? [p.tr] : [];
      // a SIM ion is named as in its menu (m/z or «ion N» from 1), never by key
      return trs.length === 1 ? T(sim ? "panel.title.simOne" : "panel.title.mrmOne", { tr: sim ? SIMUI.label(trs[0]) : trs[0] }) : T(sim ? "panel.title.sim" : "panel.title.mrm");
    }
    if (p.type === "map") return p.mapKind === "pda" ? T("panel.title.mapPda") : T("panel.title.map");
    return t;
  }
  /** the name of a live panel (precursors counted over the MS2 files shown, level of those with its precursor) @param {any} p */
  const di = p => { const fs = tabFiles(MS2).filter((/** @type {any} */ f) => f.vis && !f.gone && (!p.ks || !f.precursors?.length || p.ks.includes(f.k))), fp = fs.filter(f => p.prec && f.precursors?.some(q => Math.abs(q - p.prec) < .05)); return nome(p, { fixed: fp.length > 0 && fp.every(f => fixedScan(f) === "PREC"), nPrec: nPrecOf(fs), lv: (fp[0] ? fp : fs).reduce((m, f) => Math.min(m, f.lv), 9) % 9 || 2 }); };
  window.TITOLI = { nome, di, nPrecOf, fixedScan, msSup };
})();
