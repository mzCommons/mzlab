// @ts-check
"use strict";
// The profile a Thermo .raw keeps beside its centroids, for the spectrum of one scan (option "Peaks of a scan" of the Display menu: p.pv).
// The engine gives it with `api/scan?profile=1` (pmz, py); picchi.js draws it as the line it draws for any profile scan. No point is computed here.
// Loaded on first use (picchi.js); window.PROFVIEW.
const PROFVIEW = (() => {
  /** @type {Map<string, Promise<any>>} */ const cache = new Map();
  const get = (/** @type {number} */ k, /** @type {number} */ sid) => {
    const key = `${FILEMEM.id(E.files[k])}|${sid}`; let q = cache.get(key);
    if (!q) { q = J(`api/scan?k=${k}&sid=${sid}&profile=1`).catch(() => null); cache.set(key, q); if (cache.size > 40) cache.delete(/** @type {string} */ (cache.keys().next().value)); }
    return q;
  };
  /** The nodes [m/z, noise, baseline] of the scan's noise function (api/scaninfo, `thermo:noise_function`), or null. */
  const nodes = (/** @type {number} */ k, /** @type {number} */ sid) => {
    const key = `nz|${FILEMEM.id(E.files[k])}|${sid}`; let q = cache.get(key);
    if (!q) { q = J(`api/scaninfo?k=${k}&sid=${sid}`).then(h => { const v = (h.pairs || []).find((/** @type {any} */ e) => e.name === "thermo:noise_function"); return v && v.value ? String(v.value).split(";").map(s => s.split(",").map(Number)).filter(n => n.length === 3 && n.every(isFinite)) : null; }).catch(() => null); cache.set(key, q); if (cache.size > 40) cache.delete(/** @type {string} */ (cache.keys().next().value)); }
    return q;
  };
  /** Gives each one-scan spectrum of `data` its profile points (p.pv) and its noise nodes (p.nz), when the scan has them. @param {any} p @param {any[]} data */
  async function attach(p, data) {
    let any = false, found = false, nzAny = false, nzFound = false;
    await Promise.all(data.map(async x => {
      if (x.d.sid == null || x.d.scans !== 1) return;
      if (p.pv && !x.d.pmz) { any = true; const j = await get(x.f.k, x.d.sid); if (j && j.pmz && j.pmz.length) { x.d = { ...x.d, pmz: j.pmz, py: j.py }; found = true; } }
      if (p.nz) { nzAny = true; const n = await nodes(x.f.k, x.d.sid); if (n && n.length) { x.d = { ...x.d, nz: n }; nzFound = true; } }
    }));
    p._pvNone = any && !found; p._nzNone = nzAny && !nzFound;
  }
  /** The noise and the baseline as two dashed polylines through the nodes (the engine's values; in % of the highest peak when the axis is relative). */
  function noise(/** @type {CanvasRenderingContext2D} */ g, /** @type {any} */ x, /** @type {(m: number) => number} */ X, /** @type {(v: number) => number} */ Y, /** @type {number} */ x0, /** @type {number} */ x1) {
    const nz = x.d.nz; if (!nz) return;
    let k = 1; if (x.d.y0) { let a = 0, b = 0; for (let j = 0; j < x.d.y.length; j++) { if (x.d.y[j] > a) a = x.d.y[j]; if (x.d.y0[j] > b) b = x.d.y0[j]; } if (b > 0) k = a / b; }
    g.save(); g.setLineDash([5, 4]); g.lineWidth = 1.2;
    [[1, "--warn"], [2, "--muted"]].forEach(([c, v]) => { g.strokeStyle = ecss(/** @type {string} */ (v)); g.beginPath(); let on = false;
      for (const n of nz) { const px = X(n[0]), py = Y(n[/** @type {number} */ (c)] * k); if (!on) { g.moveTo(px, py); on = true; } else g.lineTo(px, py); }
      g.stroke(); });
    g.restore();
  }
  /** The centroids as sticks over the profile line. */
  function sticks(/** @type {CanvasRenderingContext2D} */ g, /** @type {any} */ x, /** @type {(m: number) => number} */ X, /** @type {(v: number) => number} */ Y, /** @type {number} */ x0, /** @type {number} */ x1, /** @type {string} */ color) {
    g.save(); g.strokeStyle = color; g.globalAlpha = 1; g.lineWidth = 1; g.beginPath();
    for (let j = 0; j < x.d.mz.length; j++) { const m = x.d.mz[j]; if (m < x0 || m > x1 || x.d.y[j] <= 0) continue; const px = Math.round(X(m)) + 0.5; g.moveTo(px, Y(0)); g.lineTo(px, Y(x.d.y[j])); }
    g.stroke(); g.restore();
  }
  return { attach, sticks, noise, forget: () => cache.clear() };
})();
window.PROFVIEW = PROFVIEW;
