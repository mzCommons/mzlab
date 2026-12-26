// @ts-strict
// Automatic background of the SPECTRUM: when «background of a stretch» is chosen and no stretch is typed, the program picks one from the TIC of each file.
// Pure choice (regioni, waste, around, tested in Node: tests/fondo_node.js) + the glue used by drawSpec (picchi.js) and ctl (pannelli.js). Classic script, loaded after fondo.js.
// A typed stretch can have a second one (bw2, bw3: after the peak); the chromatogram entry «Spectrum minus background» proposes both around a dragged range.
// the stretch of the spectrum background (and the choice «background of a stretch») is one undoable action (commands.js)
COMMANDS.handler("spec.background", {
  read: p => JSON.stringify([p.bg ?? null, p.bw0 ?? null, p.bw1 ?? null, p.bwi ?? null, p.bw2 ?? null, p.bw3 ?? null]),
  apply: (p, snap) => { [p.bg, p.bw0, p.bw1, p.bwi, p.bw2, p.bw3] = JSON.parse(snap); ctl(p); },
});
const FONDOSP = (() => {
  /** @param {number[]} a */
  const sorted = a => a.slice().sort((p, q) => p - q);
  const r2 = v => Math.round(v * 100) / 100;
  /** End (min from the first scan) of the leading waste: the run of points at the floor (< 5 % of the 90th percentile of the run) before the signal arrives. 0 when the trace does not start at the floor.
   *  @param {number[]} x @param {number[]} y */
  /** Median step of the time axis (min). @param {number[]} x */
  const dtOf = x => { const d = x.slice(1).map((v, i) => v - x[i]).sort((p, q) => p - q); return d[d.length >> 1] || 0.01; };
  function waste(x, y) {
    const n = x.length, q = sorted(y)[Math.floor(0.9 * (n - 1))]; if (!(q > 0)) return 0;
    let i = 0; while (i < n >> 2 && y[i] < 0.05 * q) i++;
    return i > 2 ? r2(x[i] - x[0]) : 0;
  }
  /** Background windows of a TIC: waste and solvent front are left out (the end of the front, the end of the waste or FONDO.ZD, whichever is later, plus a margin), then the quietest windows
   *  (mean + 2 SD, so a peak or a rising gradient scores badly) of ~6 % of the run (0.3-1.5 min) are ranked: up to 3 that do not overlap.
   *  Returns { lead, win, cands: [[t0, t1], ...] } (min, best first) or null when the run is too short. @param {number[]} x @param {number[]} y @param {number | null} [front] end of the solvent front (QUALITA.fondoFront) */
  function regioni(x, y, front) {
    const n = x.length; if (n < 30 || y.length !== n) return null;
    const T = x[n - 1] - x[0], lead = Math.max(front || 0, waste(x, y), FONDO.ZD), start = x[0] + lead + Math.max(0.1, 0.02 * T);
    const win = Math.max(0.3, Math.min(1.5, 0.06 * T)), m = Math.max(3, Math.round(win / dtOf(x)));
    const s1 = [0], s2 = [0]; for (let i = 0; i < n; i++) { s1.push(s1[i] + y[i]); s2.push(s2[i] + y[i] * y[i]); }
    const all = [];
    for (let i = 0; i + m <= n; i++) {
      if (x[i] < start) continue;
      const mu = (s1[i + m] - s1[i]) / m, sd = Math.sqrt(Math.max(0, (s2[i + m] - s2[i]) / m - mu * mu));
      all.push({ i, sc: mu + 2 * sd });
    }
    all.sort((a, b) => a.sc - b.sc);
    const cands = [], used = [];
    for (const c of all) {
      if (used.some(j => Math.abs(j - c.i) < m)) continue;
      used.push(c.i); cands.push([r2(x[c.i]), r2(x[c.i + m - 1])]);
      if (cands.length === 3) break;
    }
    return cands.length ? { lead: r2(lead), win: r2(win), cands } : null;
  }
  /** Is a stretch typed in the header of the spectrum panel? @param {any} p */
  const typed = p => p.bg === "w" && p.bw0 != null && p.bw1 != null && p.bw1 > p.bw0;
  /** The second stretch (after the peak), averaged with the first by the engine (`bgrt2`, `bgrt3`). @param {any} p */
  const second = p => typed(p) && p.bw2 != null && p.bw3 != null && p.bw3 > p.bw2 ? [p.bw2, p.bw3] : [];
  /** The function drawSpec uses for the background of each file: [k, t0, t1] of the typed stretch, of the chosen automatic one (p.bwi), of the file chosen as reference, or null.
   *  Fetches the TIC of each file when the stretch is automatic; the header is rebuilt once when the candidates change. @param {any} p @param {any[]} files @param {any} sref */
  async function bgOf(p, files, sref) {
    const win = /** @type {Record<number, any>} */ ({});
    if (p.bg === "w" && !typed(p)) {
      await Promise.all(files.map(f => getChrom(f.k, "tic", 1).then(async c => { const fe = c && window.QUALITA ? await QUALITA.fondoFront(c.rt, c.y) : null, r = c && regioni(c.rt, c.y, fe); if (r) win[f.k] = r; }).catch(() => {})));
      const a0 = win[files[0].k];
      if (JSON.stringify(a0 ? a0.cands : "") !== JSON.stringify(p._bgauto ? p._bgauto.cands : "")) { p._bgauto = a0 || null; ctl(p); }
    }
    return f => p.bg === "w" ? (typed(p) ? [f.k, p.bw0, p.bw1, 1, 1, ...second(p)] : win[f.k] ? [f.k, ...win[f.k].cands[Math.max(0, Math.min(win[f.k].cands.length - 1, +p.bwi || 0))]] : null)
      : (sref && sref.k !== f.k ? [sref.k, p.r0, p.r1, sref.factor, sref.clip ? 1 : 0] : null);
  }
  /** Legend text after «background subtracted»: the automatic stretch, written; the two stretches; the lines the engine cut below zero (`bg.clipped`).
   *  @param {any} p @param {number[] | null} b @param {any} [d] the answer of the route */
  const note = (p, b, d) => (b ? I18N.t("spec.bgSubtracted") + (p.bg === "w" && !typed(p) ? I18N.t("spec.bgAuto", { a: b[1], b: b[2] }) : "")
    + (b.length > 5 ? I18N.t("spec.bgTwo", { a: b[1], b: b[2], c: b[5], d: b[6] }) : "") + (d && d.bg && d.bg.clipped ? I18N.t("spec.bgClipped", { n: d.bg.clipped }) : "") : "");
  /** Header controls after the two time boxes: the select of the automatic stretches, or (once a stretch is typed) the button back to automatic. @param {any} p */
  function ui(p) {
    if (p.bw0 != null || p.bw1 != null) return `<button type="button" data-o="bwauto" title="${EH(I18N.t("bgauto.back.title"))}" aria-label="${EH(I18N.t("bgauto.back.title"))}">↺</button>`;
    const c = p._bgauto && p._bgauto.cands; if (!c) return "";
    return `<select data-o="bwi" aria-label="${EH(I18N.t("bgauto.pick"))}" title="${EH(I18N.t("bgauto.pick.title", { lead: p._bgauto.lead }))}">${c.map((r, i) => `<option value="${i}"${i === (+p.bwi || 0) ? " selected" : ""}>${I18N.t("bgauto.opt", { n: i + 1, a: r[0], b: r[1] })}</option>`).join("")}</select>`;
  }
  /** The two time boxes of the stretch (the automatic one as placeholder) and the controls of ui(). @param {any} p */
  function box(p) {
    const a = (p._bgauto?.cands[+p.bwi || 0]) || ["", ""], inp = (o, v, ph) => `<input data-o="${o}" data-num="0: v" value="${v ?? ""}" style="width:56px"${v == null ? ` placeholder="${ph}"` : ""}>`;
    const two = typed(p) ? `<label class="muted" title="${EH(I18N.t("bg.second.title"))}">+ ${inp("bw2", p.bw2, "")} ${I18N.t("ctl.range.to")} ${inp("bw3", p.bw3, "")}</label>` : "";
    return `<label class="muted">${I18N.t("ctl.range.from")} ${inp("bw0", p.bw0, a[0])} ${I18N.t("ctl.range.to")} ${inp("bw1", p.bw1, a[1])} min</label>` + two + ui(p);
  }
  // the button back to automatic (one listener for every panel: the header is rebuilt by ctl)
  if (typeof document !== "undefined") document.addEventListener("click", e => {
    const b = e.target instanceof Element ? e.target.closest('[data-o="bwauto"]') : null, p = b && E.panels.find(q => q.el && q.el.contains(b));
    if (p) { COMMANDS.run("spec.background", p, () => { p.bw0 = p.bw1 = p.bw2 = p.bw3 = null; p.bwi = 0; }); ctl(p); draw(p); uiSave(); }
  });
  return { waste, regioni, bgOf, note, box, around: fondoSpAround };
})();
/** Background stretches proposed around a peak range: as wide as the peak, half a width away on each side (the user edits them in the header).
 *  @param {number} s0 @param {number} s1 */
function fondoSpAround(s0, s1) {
  const r2 = (/** @type {number} */ v) => Math.round(v * 100) / 100, w = s1 - s0, g = Math.max(w / 2, 0.01);
  return [Math.max(0, r2(s0 - g - w)), Math.max(0, r2(s0 - g)), r2(s1 + g), r2(s1 + g + w)];
}
// chromatogram right click on a dragged peak range: its mean spectrum minus the mean of a stretch before and one after (the engine averages both)
if (typeof AZIONI !== "undefined") AZIONI.register({ id: "chrom.specMinusBg", views: ["chrom", "xic"], group: "extract", name: () => I18N.t("ctx.chrom.specMinusBg"), tip: () => I18N.t("ctx.chrom.specMinusBg.tip"),
  visible: /** @param {any} c */ c => ESP.spettri(c.p) && c.p.kind !== "pda", available: /** @param {any} c */ c => !!c.p.sel,
  run: /** @param {any} c */ c => { const [s0, s1] = c.p.sel, [bw0, bw1, bw2, bw3] = fondoSpAround(s0, s1); return newSpec(c.p, s0, s1, nearestFile(c.p, (s0 + s1) / 2), c.p.id, { bg: "w", bw0, bw1, bw2, bw3 }); } });
// a flow injection run: the plug nearest to the click, found by the engine (injections.js, fetched at the first use)
if (typeof AZIONI !== "undefined") AZIONI.register({ id: "chrom.injection", views: ["chrom"], group: "extract", name: () => I18N.t("ctx.chrom.injection"), tip: () => I18N.t("ctx.chrom.injection.tip"),
  visible: /** @param {any} c */ c => ESP.spettri(c.p) && E.files[c.k]?.kind === "infusion", run: /** @param {any} c */ async c => (await import("./injections.js")).open(c.p, c.x) });
