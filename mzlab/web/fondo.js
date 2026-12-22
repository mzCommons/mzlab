// @ts-strict
// Background of a chromatogram trace (TIC / XIC / MRM): the state of a panel and its migration. The arithmetic (SNIP baseline, level of a stretch, solvent front) is in Rust
// (crates/mzlab-core/src/trace_fondo.rs) and reached through QUALITA.fondo / QUALITA.fondoFront; tested in Node (tests/fondo_node.js). Classic script, loaded before grafici.js.
// The state of a panel is p.fondo = { mode: "none" | "auto" | "tract", w, ib }: "auto" = SNIP baseline of half-width w min, centred on the mean of the noise;
// "tract" = the level of a stretch chosen by the student, ib = { mode: "mean" | "median" | "line", a: [t0, t1], b: [t0, t1] | null }.
// The order is fixed (grafici.js, corrected): raw traces -> difference with the blank (in the engine, never clipped) -> ONE background on the difference.
// The zero of the axis is the mean level of the background, for every method. Nothing here clips: «negativi a 0» is only a way of drawing.
const FONDO = (() => {
  /** Default length (min) of the initial zone, counted from the first scan: the solvent front, where the baseline means nothing. */
  const ZD = 0.5;
  /** End time (min) of the initial zone of a trace; -Infinity when no background is on. @param {number[]} x @param {{ mode: string, zd?: number } | null | undefined} fo */
  const zoneEnd = (x, fo) => (!fo || fo.mode === "none" || !x.length ? -Infinity : x[0] + (fo.zd != null && fo.zd >= 0 ? fo.zd : ZD));
  /** The state of a panel from a saved one or an old notebook (snip / snipw / ibk). @param {any} o */
  function migra(o) {
    o = o || {};
    if (o.fondo && typeof o.fondo === "object") {
      const f = o.fondo, mode = f.mode === "auto" || f.mode === "tract" ? f.mode : "none";
      if (f.mode && f.mode !== "none" && mode === "none" && FONDOPOLY.is(f)) return { mode: f.mode, w: +f.w > 0 ? +f.w : 1, ib: null, ...FONDOPOLY.fields(f) };
      return { mode: mode === "tract" && !f.ib ? "none" : mode, w: +f.w > 0 ? +f.w : 1, ib: f.ib || null, ...(f.zd != null && +f.zd >= 0 ? { zd: +f.zd } : {}) };
    }
    const ib = o.ibk && o.ibk.a ? { mode: o.ibk.mode || "mean", a: o.ibk.a, b: o.ibk.b || null } : null;
    return { mode: ib ? "tract" : o.snip ? "auto" : "none", w: +o.snipw > 0 ? +o.snipw : 1, ib };
  }
  /** «negativi a 0» of an old notebook (it was inside ibk and only for the tract). @param {any} o */
  const clipOld = o => !!(o && (o.clipDraw || (!o.fondo && o.ibk && o.ibk.clip)));
  return { migra, clipOld, zoneEnd, ZD };
})();
