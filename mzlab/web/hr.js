// @ts-strict
"use strict";
// High resolution: how precisely m/z values are written and compared (classic script, loaded after explore.js).
// The server sends, for every file, the mass profile of its survey scans (`prof1`) and of its product-ion scans (`prof2`):
// {hr, an, dec, tol, unit} and, on a profile, `win` (the XIC half window in ppm). Everything in the page that decides decimals, a tolerance or the grouping of m/z goes through HR.prof().
// The 3200 QTRAP files have the low-resolution profile (1 decimal, the unit window of the XIC): nothing changes for them.
const HR = (() => {
  const LOW = { hr: false, an: "?", dec: 1, tol: 0.5, xic: 0.5, unit: "Da" };
  const num = (v, lo, hi, d) => { v = +v; return Number.isFinite(v) ? Math.min(hi, Math.max(lo, v)) : d; };
  // profile of file f at a level (1 survey, 2 product ions); `f` may be undefined (no file yet): low resolution
  function prof(f, level) {
    const lv = level || (f && f.lv) || 1, p = f && (lv > 1 ? f.prof2 : f.prof1);
    if (!p) return LOW;
    // ion trap: 2 decimals, 0.5 Da (as Thermo's default), not high resolution
    if (!p.hr) return { ...p, xic: p.tol };
    // `xic` is the half window of an XIC: a profile file gives the width of its peaks (`win`) until the user sets another ppm
    const tol = num(UIP.hrPpm, 1, 50, p.tol);
    return { ...p, dec: Math.round(num(UIP.hrDec, 3, 5, p.dec)), tol, xic: +UIP.hrPpm === 5 && p.win || tol, unit: "ppm" };
  }
  const isHr = (f, level) => prof(f, level).hr;
  // decimals for a group of files (a graph with several files): the largest of their profiles
  const dec = (files, level) => maxOf((files || []).filter(Boolean).map(f => prof(f, level).dec), 1);
  const anyHr = (files, level) => (files || []).some(f => f && isHr(f, level));
  // half width (Da) of an ion window at m/z for file f: ppm for high resolution, null = "use the unit window of today"
  const tolDa = (f, mz, level) => { const q = prof(f, level); return q.hr ? mz * q.tol * 1e-6 : null; };
  const fmt = (f, level, v) => (v == null || !Number.isFinite(v)) ? "" : v.toFixed(prof(f, level).dec);
  const ppm = (obs, ref) => (obs - ref) / ref * 1e6;
  // "tolerance 5 ppm" or "0.5 Da" as text for titles and tooltips
  // appended to server requests: the server must also behave as today when the switch is off
  const q = () => "";
  // short label of the instrument, for lists and the method window: "Orbitrap Exploris 120 · R 45 000 / 15 000"
  const rtxt = r => r ? Math.round(r).toString().replace(/\B(?=(\d{3})+(?!\d))/g, " ") : "";
  function label(f) {
    if (!f || !(f.prof1 && f.prof1.hr) && !(f.prof2 && f.prof2.hr)) return "";
    const r = [f.res1, f.res2].filter(Boolean).map(rtxt); const rr = r.length === 2 && r[0] === r[1] ? [r[0]] : r;
    return [f.instrument, rr.length ? "R " + rr.join(" / ") : "", f.dda ? "DDA" : ""].filter(Boolean).join(" · ");
  }
  // a file whose high-resolution reading failed on the server opens as low resolution: say it once
  const told = new Set();
  function notice(files) {
    const bad = (files || []).filter(f => f && f.hr_err && !told.has(f.file));
    if (!bad.length) return;
    bad.forEach(f => { told.add(f.file); console.info("HR", f.file, f.hr_err); });
    nearMsg(I18N.t("hr.notice", { files: bad.map(f => f.label || f.file).join(", ") }));
  }
  // ---------------------------------------------------------------- isotope pattern with the fine structure (high resolution)
  // isoPattern() of tables.js groups isotopologues by nominal mass (right for unit resolution). Here every different exact mass stays a peak
  // (13C2 and 34S at M+2 are 11 mDa apart); masses closer than 0.5 mDa are one peak. The engine computes it (api/isotope_fine);
  // n = element counts of the ion, z = charge.
  // fw = peak width (fwhmFn): with it, the peaks an instrument of that width shows of the fine structure (the rule of the isotope score and of the overlay).
  /** @param {Record<string, number>} n @param {number} z @param {number} [minRel] @param {any} [fw] @returns {Promise<{ mz: number, rel: number }[]>} */
  const isoFine = async (n, z = 1, minRel = 0.1, fw = null) => (await J(`api/isotope_fine?n=${Object.entries(n).filter(e => e[1] > 0).map(e => e.join(":")).join(",")}&z=${z}&min=${minRel}${fw ? fw.q : ""}`)).map(/** @param {number[]} r */ r => ({ mz: r[0], rel: r[1] }));
  // R200 = resolving power at m/z 200 as Thermo writes it (Orbitrap: R falls with 1/sqrt(m/z)); the FWHM at m/z is m/R(m)
  const resAt = (R200, mz) => R200 * Math.sqrt(200 / mz);
  // the width of a peak of the simulation: from the resolving power (at m/z 200, scaling with 1/sqrt(m/z)), or fixed in Da, or in ppm; given as FWHM or as the width at 10% / 5% of the height
  // the function carries `q`, the same width as the query of api/isotope_fine
  const WDEF = { fwhm: 1, "10": 1.8227, "5": 2.3223 };            // width at that fraction of a Gaussian / FWHM
  function fwhmFn(iso, f, level) {
    const k = WDEF[iso.def || "fwhm"] || 1;
    if (iso.fw && iso.fw.v > 0) { const v = iso.fw.v / k; return iso.fw.mode === "ppm" ? Object.assign(m => m * v * 1e-6, { q: `&ppm=${v}` }) : Object.assign(() => v, { q: `&da=${v}` }); }
    const R = iso.R === 0 ? 0 : (iso.R || (f && (level > 1 ? f.res2 : f.res1)) || 0);
    return R > 0 ? Object.assign(m => m / resAt(R, m), { q: `&r200=${R}` }) : null;
  }
  // the Gaussian profile of the lines of a pattern (points = points per FWHM): {x, y}, highest point = 100
  function isoCurve(pat, fw, pts = 10) {
    const sg = m => fw(m) / 2.3548, a = pat[0].mz - 5 * sg(pat[0].mz), b = pat[pat.length - 1].mz + 5 * sg(pat[pat.length - 1].mz);
    const step = minOf(pat.map(r => fw(r.mz))) / Math.max(3, pts), n = Math.min(6000, Math.max(20, Math.ceil((b - a) / step))), x = [], y = [];
    for (let i = 0; i <= n; i++) { const m = a + (b - a) * i / n; let v = 0; for (const r of pat) { const d = (m - r.mz) / sg(r.mz); if (Math.abs(d) < 6) v += r.rel * Math.exp(-0.5 * d * d); } x.push(m); y.push(v); }
    const mx = maxOf(y) || 1; return { x, y: y.map(v => 100 * v / mx) };
  }
  // ions of a simulation: one per adduct (with its concentration, %), or, with a charge distribution {z0, hw}, one per charge state (protonated / deprotonated)
  // weighted by 2^(-4 ((z - z0) / hw)^2) (hw = full width at half height, in charge units); the isotope calculation itself is the one of the engine (isoFine)
  function isoSeries(iso) {
    const adds = iso.adds && iso.adds.length ? iso.adds : [{ ad: iso.ad, c: 100 }], cd = iso.cd, out = [];
    adds.forEach(a => {
      const base = QQQRef.ionCounts(iso.formula, a.ad), w0 = (a.c == null ? 100 : a.c) / 100;
      if (cd && (cd.z0 > 1 || cd.hw > 0)) {
        const sg = base.z < 0 ? -1 : 1, M0 = QQQRef.ionCounts(iso.formula, sg > 0 ? "[M]+" : "[M]-"), hw = cd.hw || 0;
        for (let z = Math.max(1, Math.floor(cd.z0 - 1.5 * hw)); z <= Math.max(1, Math.ceil(cd.z0 + 1.5 * hw)); z++) {
          const w = hw > 0 ? Math.pow(2, -4 * ((z - cd.z0) / hw) ** 2) : (z === Math.round(cd.z0) ? 1 : 0), n = { ...M0.n };
          n.H = (n.H || 0) + sg * z; if (w < 0.02 || n.H < 0) continue;
          out.push({ ion: { n, z: sg * z }, w: w * w0, tag: `${z}${sg > 0 ? "+" : "−"}` });
        }
      } else out.push({ ion: base, w: w0, tag: a.ad });
    });
    if (!out.length) throw new Error(I18N.t("bn.iso.noSeries"));
    return out;
  }
  // the combined pattern of the simulation, 100 = its most intense peak; every peak knows the first peak (m0) of its own ion, and a tag when there are several ions
  async function isoPat(iso, fw) {
    const parts = isoSeries(iso), out = [], pats = await Promise.all(parts.map(sr => isoFine(sr.ion.n, sr.ion.z, 0.1, fw)));
    parts.forEach((sr, i) => { const pt = pats[i], m0 = pt[0].mz; pt.forEach(r => out.push({ ...r, rel: r.rel * sr.w, m0, tag: parts.length > 1 ? sr.tag : "" })); });
    out.sort((a, b) => a.mz - b.mz);
    const mx = maxOf(out.map(r => r.rel)) || 1;
    return out.map(r => ({ ...r, rel: 100 * r.rel / mx }));
  }
  // the simulation in place of the spectrum («Sostituisci»): centroids (and the Gaussian line when the style is «profilo»), height of the observed top
  async function isoAsSpectrum(p, f, dObs) {
    const iso = p.iso, fw = fwhmFn(iso, f, p.level);
    const adds = iso.adds?.length ? iso.adds : [{ ad: iso.ad }];
    // Only a scalar leaves the panel. Observed arrays stay local.
    const request = {
      formula: iso.formula, adducts: adds.map(a => ({ name: a.ad, percent: a.c ?? 100 })),
      scale: maxOf(dObs?.y || [], 0) || 1e6
    };
    if (fw) {
      const [key, value] = fw.q.slice(1).split("=");
      request[key === "r200" ? key : "width_" + key] = Number(value);
      if (iso.style === "profilo") request.profile_points = iso.pts || 10;
    }
    if (iso.cd && (iso.cd.z0 > 1 || iso.cd.hw > 0)) request.charges = { center: iso.cd.z0, width: iso.cd.hw || 0 };
    return JSON.parse((await LIB.call("isoSimulate", { request: JSON.stringify(request) })).text);
  }
  // ---------------------------------------------------------------- XIC of an ion
  // A trace {mz, ion: true} is an ion: its exact m/z. Each file reads it with ITS tolerance: ppm of the profile for a high-resolution file,
  // the unit window of today (xicWin, explore.js) for the others. A classic trace {mz, w} is an explicit window in Da (all files alike).
  const xicFiles = tab => scanFiles(tabFiles(tab || E.tab));
  const ionText = (mz, f, t) => { const q = prof(f, f.lv); return `m/z ${(+mz).toFixed(q.dec)} \u00b1 ` + (t && t.wda != null ? `${+t.wda.toFixed(5)} Da` : `${+ionPpm(f, t).toFixed(1)} ppm`); };
  // the trace for an ion if a high-resolution file is among the files the XIC is for; otherwise null (the caller makes the classic unit-window trace)
  function ionTrace(mz, o = {}) {
    const fs = xicFiles(o.tab), hf = fs.find(f => isHr(f, f.lv));
    if (!hf) return null;
    return { id: E.seq++, mz: +(+mz).toFixed(5), ion: true, obs: !!o.obs && !fs.every(f => isHr(f, f.lv)), label: (o.prefix ? o.prefix + " \u00b7 " : "") + ionText(mz, hf) };
  }
  // [centre, half width] in Da of trace t for file f
  function xicArgs(f, t, p) {
    if (!t.ion) return [t.mz, t.w ?? p.tol];
    // interval chosen in Da in «Display options»
    if (t.wda != null) return [t.mz, t.wda];
    const q = prof(f, f.lv);
    if (q.hr) return [t.mz, t.mz * ionPpm(f, t) * 1e-6];
    const [a, b] = xicWin(t.mz, t.obs);
    return [rh((a + b) / 2, 2), rh((b - a) / 2, 2)];
  }
  // lower and upper m/z written in the header of an XIC panel for trace t (ion traces: the window of the first high-resolution file)
  function xicEdges(t, p) {
    const f = xicFiles(p.tab).find(x => isHr(x, x.lv)), q = f && prof(f, f.lv);
    if (!t.ion || !q) return null;
    const d = q.dec, w = t.wda != null ? t.wda : t.mz * ionPpm(f, t) * 1e-6; return [+(t.mz - w).toFixed(d + 1), +(t.mz + w).toFixed(d + 1)];
  }
  return { isoSeries, isoPat, resAt, fwhmFn, isoCurve, isoAsSpectrum, WDEF, LOW, prof, isHr, dec, anyHr, tolDa, fmt, ppm, q, label, notice, isoFine, ionTrace, ionText, xicArgs, xicEdges, xicFiles, savedWins };
})();
window.HR = HR;
function ionPpm(/** @type {any} */ f, /** @type {any} */ t) { return t?.ppm ?? t?.wins?.[f.file] ?? HR.prof(f, f.lv).xic; }      // of an ion trace in a file: chosen by hand, else the saved work's, else the file's
/** What the notebook keeps for an ion trace with no window chosen by hand: the one each file reads it with, so a later measure does not change a saved work. @param {string} tab @param {any} t */
function savedWins(tab, t) {
  if (t.ppm != null || t.wda != null) return undefined;
  const now = HR.xicFiles(tab).filter(f => HR.isHr(f, f.lv)).map(f => [f.file, ionPpm(f, t)]);
  return now.length ? { ...t.wins, ...Object.fromEntries(now) } : t.wins;
}
