// @ts-strict
"use strict";
// «Fix y scale…» of a chromatogram, XIC or MRM panel: type the largest intensity of the axis (the panel keeps it like a y zoom: it survives the x zoom, the
// session and the undo of history.js, and the fit button gives the automatic scale back). A refused text keeps the value that was there and says so.
const SCALAVAL = (() => {
  /** the typed maximum, or NaN @param {string} t */
  const parse = t => { const v = CAMPI.num(t); return v != null && isFinite(v) && v > 0 ? v : NaN; };
  /** @param {Pannello} p @param {string} text @returns {boolean} */
  function set(p, text) {
    const v = parse(text), a = p._a;
    if (!a || !isFinite(v)) { nearMsg(I18N.t("scale.fix.bad")); return false; }
    pushZh(p); p.zoomY = [Math.min(0, a.ymin), v]; draw(p); uiSave(); return true;
  }
  /** the box that asks for the value, filled with the maximum of the axis now @param {Pannello} p */
  async function open(p) {
    const a = p._a; if (!a) return;
    const was = p.zoomY ? p.zoomY[1] : a.ymax, t = await ask(I18N.t("scale.fix.prompt"), String(+was.toPrecision(4)));
    if (t != null && t !== "") set(p, t);
  }
  // the y unit of a spectrum was switched (% <-> cps): a typed top, a y zoom and the lock follow the same factor, so every peak keeps its pixel height. k = % per cps of the one scan drawn (0: several scans, no conversion)
  /** @param {Pannello} p @param {boolean} rel @param {any[]} data @param {(d: any, win: boolean) => number} topOf */
  function follow(p, rel, data, topOf) {
    const was = p._relShown, k0 = p._k100, d = data.length === 1 ? data[0].d : null; p._relShown = rel; p._k100 = d && !d.diff ? 100 / topOf(d, p.nrm === "view") : 0;
    if (was == null || was === rel || !(k0 > 0)) return;
    const f = rel ? k0 : 1 / k0;
    if (p.zoomY) p.zoomY = p.zoomY.map((/** @type {number} */ v) => v * f);
    if (p.ymaxFix > 0) p.ymaxFix *= f;
    if (p.lock && p.lock.ymax) p.lock = { ...p.lock, ymax: p.lock.ymax * f };
  }
  if (typeof AZIONI !== "undefined") AZIONI.register({ id: "panel.fixY", group: "view", scope: "panel", views: ["chrom", "xic", "mrm"], iconKey: "gauge", order: 6,
    name: () => I18N.t("scale.fix.menu"), available: (/** @type {Record<string, any>} */ c) => !!c.p._a && !c.p._a.stk && !c.p._a.logy, run: (/** @type {Record<string, any>} */ c) => open(c.p) });
  return { set, open, parse, follow };
})();
