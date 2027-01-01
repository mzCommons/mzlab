// @ts-check
// The open file behind a sample name of the card «Integrations» (integrazioni-manuali.js): its colour, and the concentration of a standard or a QC
// from the sample table. The concentration is shown in the card and in the Excel file; it is not a column of the engine's CSV. Also the reader of that CSV,
// the names of its analytes in the saved calibration, and the one table of the transitions and the traces that leaves the card as CSV or as a copy.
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

/** The provenance of an export of the card names the files its rows come from (places in the file list), not every file of the tab. @param {string} table @param {number[]} ks the files of the transitions @param {any} tr the traces of the page (G.MANTR) */
export function provOf(table, ks, tr) {
  const names = [...new Set([...ks, ...(tr && tr.count() ? tr.ks() : [])])].flatMap(k => E.files[k] ? [String(E.files[k].label || E.files[k].file)] : []);
  return { table, ...(names.length ? { file: names.length > 3 ? names.slice(0, 3).join(", ") + ` (+${names.length - 3})` : names.join(", ") } : {}) };
}

/** The calibration (`NB.qcal`, quancurve.js) names its internal standards and the standards left out by analyte: they follow a new name, unless a row (`names`) still has the old one.
 * @param {string} old @param {string} nm @param {(string | null)[]} names */
export function renameInCal(old, nm, names) {
  const q = NB.qcal; if (!q || names.includes(old)) return;
  const now = (/** @type {any} */ v) => (v === old ? nm : v);
  NB.qcal = { ...q, istd: now(q.istd), istds: Object.fromEntries(Object.entries(q.istds || {}).map(([a, v]) => [now(a), now(v)])), exclude: (q.exclude || []).map((/** @type {any} */ e) => (e.a === old ? { ...e, a: nm } : e)) };
}

/** The rows of a CSV with quoted fields, without the `'` the engine puts before a name that starts like a formula (`keep`: with it). @param {string} text @param {boolean} [keep] */
export function rows(text, keep = false) {
  /** @type {string[][]} */ const out = [];
  for (const line of text.split("\n")) {
    if (!line) continue;
    /** @type {string[]} */ const cells = []; let cur = "", q = false;
    for (let i = 0; i < line.length; i++) {
      const c = line[i];
      if (q) { if (c === '"' && line[i + 1] === '"') { cur += '"'; i++; } else if (c === '"') q = false; else cur += c; }
      else if (c === '"') q = true; else if (c === ",") { cells.push(cur); cur = ""; } else cur += c;
    }
    cells.push(cur); out.push(keep ? cells : cells.map(v => /^'+[=+\-@\t\r]/.test(v) ? v.slice(1) : v));
  }
  return out;
}

/** The table of the transitions and the table of the traces as one CSV: the columns of the first, then those only the second has; a cell the engine did not write stays
 * empty, but for the concentration of a transition's sample. The two tables number their samples apart, so `sample_id` becomes the place of the file in one list.
 * @param {string} channels @param {string} traces @param {number[]} ks the open file of each `sample_id` of `channels` @param {number[]} xks the same for `traces` */
export function joined(channels, traces, ks, xks) {
  const one = rows(channels, true), two = rows(traces, true), h1 = one[0], h2 = two[0], head = [...h1, ...h2.filter(c => !h1.includes(c))], ids = [...new Set([...ks, ...xks])];
  /** @param {string[]} own @param {string[]} r @param {number[]} files */
  const line = (own, r, files) => {
    const v = Object.fromEntries(own.map((c, i) => [c, r[i]])), f = E.files[files[+v.sample_id]];
    if (f) v.sample_id = String(ids.indexOf(files[+v.sample_id]));
    if (!own.includes("conc") && concOf(f)) { v.conc = String(f.conc); v.conc_unit = f.cunit || ""; }
    return head.map(c => v[c] ?? "");
  };
  return csvOf([head, ...one.slice(1).map(r => line(h1, r, ks)), ...two.slice(1).map(r => line(h2, r, xks))]);
}

/** The file column holds the original name. Keep the part of a mixed file, without exposing the reader's internal extension.
 * @param {string} sample @param {string} file */
export function shownSample(sample, file) {
  const part = /\.mzml(#.+)$/i.exec(sample);
  return part && file && !file.endsWith(part[1]) ? file + part[1] : sample;
}

/** @param {string[][]} table */
function csvOf(table) {
  const field = (/** @type {string} */ v) => /[,"\r]/.test(v) ? `"${v.replaceAll('"', '""')}"` : v;
  return table.map(r => r.map(field).join(",") + "\n").join("");
}

/** Give a copy the original names without changing row keys in the card. @param {string[][]} table */
export function shownRows(table) {
  const s = table[0].indexOf("sample"), f = table[0].indexOf("file");
  return table.map(row => {
    const name = shownSample(row[s], row[f]);
    if (name === row[s]) return row;
    const copy = row.slice();
    copy[s] = name;
    return copy;
  });
}

/** Keep engine IDs and formula escaping intact. Leave unaffected CSV bytes alone. @param {string} text */
export function shownCsv(text) {
  if (!/\.mzml#/i.test(text)) return text;
  const table = rows(text, true), visible = shownRows(table);
  return visible.some((r, i) => r !== table[i]) ? csvOf(visible) : text;
}
