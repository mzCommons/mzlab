// @ts-check
// The open file behind a sample name of the card «Manual integrations» (integrazioni-manuali.js): its colour, and the concentration of a standard or a QC
// from the sample table. The concentration is shown in the card and in the Excel file; it is not a column of the engine's CSV. Also the reader of that CSV,
// and the names of its analytes in the saved calibration.
/** The sample name the engine writes (manint::sample_of). @param {string} n */
export const sampleOf = n => n.replace(/\.mzml$/i, "");
const files = () => /** @type {any[]} */ (typeof E !== "undefined" ? E.files : []).filter(f => f && !f.gone);
/** @param {string} name */
const fileOf = name => files().find(f => sampleOf(f.file || "") === name);
/** The colour of a sample as the Files list and the chart draw it (`f.color`); "" when no file has that name. @param {string} name */
export const colorOfSample = name => { const f = fileOf(name); return f && f.color ? String(f.color) : ""; };
const concOf = (/** @type {any} */ f) => f && f.conc != null && ["std", "qc", "calibration"].includes(SAMPLES.kindOf(f)) ? `${f.conc} ${f.cunit || ""}`.trim() : "";
/** The concentration with its unit; "" for a sample or a standard without one. @param {string} name */
export const concOfSample = name => concOf(fileOf(name));
/** Changes when a concentration of the sample table does. */
export const concKey = () => files().map(concOf).join("|");

/** The calibration (`NB.qcal`, quancurve.js) names its internal standard and the standards left out by analyte: they follow a new name, unless a row (`names`) still has the old one.
 * @param {string} old @param {string} nm @param {(string | null)[]} names */
export function renameInCal(old, nm, names) {
  const q = NB.qcal; if (!q || names.includes(old)) return;
  NB.qcal = { ...q, istd: q.istd === old ? nm : q.istd, exclude: (q.exclude || []).map((/** @type {any} */ e) => (e.a === old ? { ...e, a: nm } : e)) };
}

/** The rows of a CSV with quoted fields, without the `'` the engine puts before a name that starts like a formula. @param {string} text */
export function rows(text) {
  /** @type {string[][]} */ const out = [];
  for (const line of text.split("\n")) {
    if (!line) continue;
    /** @type {string[]} */ const cells = []; let cur = "", q = false;
    for (let i = 0; i < line.length; i++) {
      const c = line[i];
      if (q) { if (c === '"' && line[i + 1] === '"') { cur += '"'; i++; } else if (c === '"') q = false; else cur += c; }
      else if (c === '"') q = true; else if (c === ",") { cells.push(cur); cur = ""; } else cur += c;
    }
    cells.push(cur); out.push(cells.map(v => /^'[=+\-@\t\r]/.test(v) ? v.slice(1) : v));
  }
  return out;
}
