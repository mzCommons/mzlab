// @ts-check
// The open file behind a sample name of the card «Manual integrations» (integrazioni-manuali.js): its colour, and the concentration of a standard or a QC
// from the sample table. The concentration is shown in the card and in the Excel file; it is not a column of the engine's CSV.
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
