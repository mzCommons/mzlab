// @ts-strict
// @ts-noany
// High-resolution mass spectrometry (HRMS) target screening calculation core.
"use strict";

const LISTE_TARGET_CORE = (function() {
  /** @type {Record<string, number>} */ const ADDUCT_DELTAS = {
    "[M+H]+": 1.007276,
    "[M+Na]+": 22.989218,
    "[M+NH4]+": 18.033823,
    "[M-H]-": -1.007276,
    "[M+HCOO]-": 44.998201,
    "[M+Cl]-": 34.969402
  };

  function parseFormulaCounts(/** @type {string} */ formula) {
    /** @type {Record<string, number>} */ const counts = {};
    if (!formula) return counts;
    const regex = /([A-Z][a-z]*)(\d*)/g;
    let m;
    while ((m = regex.exec(formula)) !== null) {
      if (m[1]) {
        const count = m[2] ? parseInt(m[2], 10) : 1;
        counts[m[1]] = (counts[m[1]] || 0) + count;
      }
    }
    return counts;
  }

  function calcTargetMz(/** @type {TgtEntry} */ entry, /** @type {string} */ adduct) {
    if (entry.mz && adduct in entry.mz) return entry.mz[adduct] ?? NaN;      // the engine said "no such ion" (null): no target, not the neutral mass
    if (adduct === "[M+H]+" && isFinite(entry.mz_mh)) return entry.mz_mh;
    if (adduct === "[M+Na]+" && isFinite(entry.mz_mna)) return entry.mz_mna;
    if (adduct === "[M+NH4]+" && isFinite(entry.mz_mnh4)) return entry.mz_mnh4;
    const delta = ADDUCT_DELTAS[adduct] || 0;
    if (isFinite(entry.monoisotopic_mass)) return entry.monoisotopic_mass + delta;
    return NaN;
  }

  function estimateNoise(/** @type {number[]} */ y) {
    if (!y || !y.length) return 1.0;
    const sorted = y.slice().sort((a, b) => a - b);
    const mid = Math.floor(sorted.length / 2);
    const med = sorted.length % 2 === 0 && sorted.length > 1
      ? (sorted[mid - 1] + sorted[mid]) * 0.5
      : sorted[mid];
    const dev = y.map(v => Math.abs(v - med)).sort((a, b) => a - b);
    const devMid = Math.floor(dev.length / 2);
    const mad = dev.length % 2 === 0 && dev.length > 1
      ? (dev[devMid - 1] + dev[devMid]) * 0.5
      : dev[devMid];
    const n = mad * 1.4826;
    return n > 1e-6 ? n : 1.0;
  }

  function peakAt(/** @type {number[]} */ rt, /** @type {number[]} */ y, /** @type {number} */ i, /** @type {number} */ j, /** @type {number} */ noise) {
    const apexIdx = Math.floor((i + j) / 2);
    const height = y[apexIdx];
    const snRatio = height / noise;
    const fracH = 0.05 * height;

    let left = i;
    while (left > 0 && y[left - 1] <= y[left] && y[left - 1] > fracH) left--;
    if (left > 0 && y[left - 1] <= fracH) left--;

    let right = j;
    while (right < y.length - 1 && y[right + 1] <= y[right] && y[right + 1] > fracH) right++;
    if (right < y.length - 1 && y[right + 1] <= fracH) right++;

    let area = 0.0;
    for (let k = left; k < right; k++) {
      const dt = rt[k + 1] - rt[k];
      area += (y[k] + y[k + 1]) * 0.5 * dt;
    }
    return { apex_idx: apexIdx, rt_apex: rt[apexIdx], rt_start: rt[left], rt_end: rt[right], height, area, sn_ratio: snRatio, right };
  }

  function detectChromPeaks(/** @type {number[]} */ rt, /** @type {number[]} */ y, /** @type {number} */ minSn, /** @type {number} */ minArea, /** @type {number} */ noise) {
    const n = y.length;
    if (n < 3) return [];
    const threshold = minSn * noise;
    /** @type {TgtPeak[]} */ const peaks = [];
    let i = 1;
    while (i < n - 1) {
      if (y[i] > y[i - 1] && y[i] >= y[i + 1] && y[i] >= threshold) {
        let j = i;
        while (j < n - 1 && y[j + 1] === y[i]) j++;
        if (j === n - 1 || y[j + 1] < y[i]) {
          const pk = peakAt(rt, y, i, j, noise);
          if (pk.area >= minArea && pk.sn_ratio >= minSn) peaks.push(pk);
          i = pk.right + 1;
          continue;
        }
      }
      i++;
    }
    return peaks;
  }

  function extractXic(/** @type {TgtSpec[]} */ ms1Spectra, /** @type {number} */ lo, /** @type {number} */ hi) {
    /** @type {number[]} */ const rt = [], y = [];
    let maxY = 0.0;
    for (let i = 0; i < ms1Spectra.length; i++) {
      const s = ms1Spectra[i];
      rt.push(s.rt);
      let sumI = 0.0;
      const mzs = s.mz || [];
      const intensities = s.intensity || s.y || [];
      for (let j = 0; j < mzs.length; j++) {
        if (mzs[j] >= lo && mzs[j] <= hi) sumI += intensities[j];
      }
      if (sumI > maxY) maxY = sumI;
      y.push(sumI);
    }
    return { rt, y, maxY };
  }

  function expectedIsotopeRatio(/** @type {string} */ neutralFormula, /** @type {string} */ adduct) {
    const counts = parseFormulaCounts(neutralFormula);
    if (adduct === "[M+H]+") counts["H"] = (counts["H"] || 0) + 1;
    else if (adduct === "[M+Na]+") counts["Na"] = (counts["Na"] || 0) + 1;
    else if (adduct === "[M+NH4]+") {
      counts["N"] = (counts["N"] || 0) + 1;
      counts["H"] = (counts["H"] || 0) + 4;
    }
    const nC = counts["C"] || 0, nN = counts["N"] || 0;
    return Math.max(0.01, nC * 0.0108 + nN * 0.0037);
  }

  function computeIsotopeScore(/** @type {string} */ neutralFormula, /** @type {string} */ adduct, /** @type {number} */ targetMz, /** @type {TgtSpec | null | undefined} */ spec, /** @type {number} */ tolerancePpm) {
    if (!spec || !spec.mz) return null;
    const expM1Ratio = expectedIsotopeRatio(neutralFormula, adduct);
    const expM1Mz = targetMz + 1.003355;
    const tolM0 = targetMz * tolerancePpm * 1e-6, tolM1 = expM1Mz * tolerancePpm * 1e-6;
    let m0Int = 0.0, m1Int = 0.0, m1Obs = targetMz;
    const mzs = spec.mz, intensities = spec.intensity || spec.y || [];

    for (let i = 0; i < mzs.length; i++) {
      const m = mzs[i], inten = intensities[i];
      if (Math.abs(m - targetMz) <= tolM0 && inten > m0Int) m0Int = inten;
      if (Math.abs(m - expM1Mz) <= tolM1 && inten > m1Int) { m1Int = inten; m1Obs = m; }
    }

    if (m0Int > 0.0 && m1Int > 0.0) {
      const obsRatio = m1Int / m0Int;
      const dPpm = (m1Obs - expM1Mz) / expM1Mz * 1e6;
      const tm = Math.exp(-0.5 * Math.pow(dPpm / tolerancePpm, 2));
      const ti = Math.exp(-0.5 * Math.pow(Math.log(obsRatio / expM1Ratio) / 0.35, 2));
      return Math.round(tm * ti * 100) / 100;
    }
    return null;
  }

  function checkMs2Match(/** @type {number} */ targetMz, /** @type {number} */ rtApex, /** @type {number} */ peakWidth, /** @type {TgtSpec[]} */ ms2Spectra, /** @type {number} */ tolerancePpm) {
    const windowRt = Math.max(peakWidth, 0.05);
    for (let i = 0; i < ms2Spectra.length; i++) {
      const s = ms2Spectra[i];
      if (Math.abs(s.rt - rtApex) <= windowRt) {
        const prec = s.precursor != null ? s.precursor : s.prec;
        if (prec != null && Math.abs((prec - targetMz) / targetMz * 1e6) <= tolerancePpm) {
          return true;
        }
      }
    }
    return false;
  }

  function formatProposalAndMotif(/** @type {TgtPeak} */ peak, /** @type {number} */ ppmError, /** @type {number | null} */ isotopeScore, /** @type {boolean} */ ms2Matched, /** @type {number} */ tolerancePpm) {
    const isoVal = isotopeScore != null ? isotopeScore : 0.0;
    let proposal = "";
    if (peak.sn_ratio >= 5.0 && isoVal >= 0.7 && ms2Matched) proposal = "Prev. 1";
    else if (peak.sn_ratio >= 5.0 && isoVal >= 0.7) proposal = "Prev. 2";
    else if (peak.sn_ratio >= 3.0 && Math.abs(ppmError) <= tolerancePpm) proposal = "Prev. 3";
    else return null;

    const isoStr = isotopeScore != null && isotopeScore >= 0.7
      ? `isotope pattern confirmed (score ${isotopeScore.toFixed(2)})`
      : isotopeScore != null ? `isotope pattern unconfirmed (score ${isotopeScore.toFixed(2)})` : "isotope pattern unconfirmed";
    const ms2Str = ms2Matched ? "MS2 precursor matched" : "no MS2 precursor matched";
    const motif = `Peak at RT ${peak.rt_apex.toFixed(2)} min, S/N ${peak.sn_ratio.toFixed(1)}, mass error ${ppmError >= 0 ? "+" : ""}${ppmError.toFixed(1)} ppm, ${isoStr}, ${ms2Str}`;
    return { proposal, motif };
  }

  function evaluatePeak(/** @type {TgtEntry} */ entry, /** @type {string} */ adduct, /** @type {number} */ targetMz, /** @type {TgtSpec[]} */ ms1Spectra, /** @type {TgtSpec[]} */ ms2Spectra, /** @type {TgtPeak} */ peak, /** @type {TgtOpts} */ opts) {
    const spec = ms1Spectra[peak.apex_idx];
    const tolDa = targetMz * opts.tolerance_ppm * 1e-6;
    let observedMz = targetMz, maxApexI = 0.0;
    const mzs = spec.mz || [], intensities = spec.intensity || spec.y || [];

    for (let i = 0; i < mzs.length; i++) {
      if (mzs[i] >= targetMz - tolDa && mzs[i] <= targetMz + tolDa && intensities[i] > maxApexI) {
        maxApexI = intensities[i];
        observedMz = mzs[i];
      }
    }

    const ppmError = (observedMz - targetMz) / targetMz * 1e6;
    const peakWidth = peak.rt_end - peak.rt_start;
    const ms2Matched = checkMs2Match(targetMz, peak.rt_apex, peakWidth, ms2Spectra, opts.tolerance_ppm);
    const isotopeScore = computeIsotopeScore(entry.neutral_formula, adduct, targetMz, spec, opts.tolerance_ppm);
    const pm = formatProposalAndMotif(peak, ppmError, isotopeScore, ms2Matched, opts.tolerance_ppm);
    if (!pm) return null;

    return {
      id: entry.id, name_en: entry.name_en, neutral_formula: entry.neutral_formula, adduct,
      target_mz: targetMz, observed_mz: observedMz, ppm_error: ppmError,
      rt_apex: peak.rt_apex, rt_start: peak.rt_start, rt_end: peak.rt_end,
      height: peak.height, area: peak.area, sn_ratio: peak.sn_ratio,
      isotope_score: isotopeScore, ms2_matched: ms2Matched,
      proposal: pm.proposal, motif: pm.motif
    };
  }

  function proposalRank(/** @type {string} */ p) {
    if (p === "Prev. 1") return 1;
    if (p === "Prev. 2") return 2;
    if (p === "Prev. 3") return 3;
    return 4;
  }

  function sortMatches(/** @type {TgtMatch[]} */ matches) {
    return matches.slice().sort((a, b) => {
      const ra = proposalRank(a.proposal), rb = proposalRank(b.proposal);
      return ra !== rb ? ra - rb : b.sn_ratio - a.sn_ratio;
    });
  }

  function cercaTargets(/** @type {TgtEntry[]} */ listEntries, /** @type {TgtSpec[]} */ spectra, /** @type {Partial<TgtOpts>} */ options = {}) {
    const opts = {
      tolerance_ppm: options.tolerance_ppm || 5.0,
      min_sn: options.min_sn || 3.0,
      min_area: options.min_area || 1000.0,
      adducts: options.adducts || ["[M+H]+", "[M+Na]+", "[M+NH4]+"]
    };
    const ms1 = spectra.filter(s => s.level === 1), ms2 = spectra.filter(s => s.level === 2);
    if (!ms1.length || !listEntries.length) return [];

    /** @type {TgtMatch[]} */ const matches = [];
    for (let i = 0; i < listEntries.length; i++) {
      const entry = listEntries[i];
      for (let j = 0; j < opts.adducts.length; j++) {
        const adduct = opts.adducts[j];
        const targetMz = calcTargetMz(entry, adduct);
        if (!isFinite(targetMz)) continue;
        const tolDa = targetMz * opts.tolerance_ppm * 1e-6;
        const xic = extractXic(ms1, targetMz - tolDa, targetMz + tolDa);
        if (xic.maxY <= 0.0) continue;

        const noise = estimateNoise(xic.y);
        const peaks = detectChromPeaks(xic.rt, xic.y, opts.min_sn, opts.min_area, noise);
        for (let k = 0; k < peaks.length; k++) {
          const m = evaluatePeak(entry, adduct, targetMz, ms1, ms2, peaks[k], opts);
          if (m) matches.push(m);
        }
      }
    }
    return sortMatches(matches);
  }

  /** a text cell: a leading ' when a spreadsheet would run it as a formula (csv_safe of the engine, #4920), quotes when it needs them */
  const cell = (/** @type {unknown} */ v) => { const s = String(v ?? ""), t = /^[=+\-@\t\r]/.test(s) ? "'" + s : s; return /[",\r\n]/.test(t) ? `"${t.replace(/"/g, '""')}"` : t; };
  function csvExport(/** @type {TgtMatch[]} */ matches) {
    const header = [
      "# mzLab Target screening export - " + new Date().toISOString().replace("T", " ").slice(0, 19),
      "id,name,neutral_formula,adduct,theoretical_mz,observed_mz,ppm_error,rt_apex,rt_start,rt_end,height,area,sn_ratio,isotope_score,ms2_matched,proposal,motif"
    ];
    const rows = matches.map(m => [
      cell(m.id), cell(m.name_en), cell(m.neutral_formula), cell(m.adduct),
      m.target_mz.toFixed(5), m.observed_mz.toFixed(5), m.ppm_error.toFixed(2),
      m.rt_apex.toFixed(4), m.rt_start.toFixed(4), m.rt_end.toFixed(4),
      m.height.toFixed(1), m.area.toFixed(1), m.sn_ratio.toFixed(1),
      m.isotope_score != null ? m.isotope_score.toFixed(2) : "",
      m.ms2_matched ? "true" : "false", cell(m.proposal), cell(m.motif)
    ].join(","));
    return header.concat(rows).join("\n");
  }

  return {
    ADDUCT_DELTAS,
    parseFormulaCounts,
    calcTargetMz,
    estimateNoise,
    detectChromPeaks,
    extractXic,
    computeIsotopeScore,
    checkMs2Match,
    formatProposalAndMotif,
    evaluatePeak,
    proposalRank,
    sortMatches,
    cercaTargets,
    csvExport
  };
})();

if (typeof module !== "undefined") module.exports = LISTE_TARGET_CORE;
if (typeof window !== "undefined") /** @type {any} */ (window).LISTE_TARGET_CORE = LISTE_TARGET_CORE;
