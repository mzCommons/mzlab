// @ts-strict
// Provenance of an exported table (schema provenance/1). The Rust engine (api/provenance, mzlab-core::provenance) writes the first line
// «# mzLab x.y.z · file=... · background=... · ...»; this file only collects what the page knows (files, background, SNIP, smoothing, tolerance)
// and puts the result in the three places a table leaves the program: dl() (CSV/TSV: the line, first row), dlx() (.xlsx: a last sheet) and the clipboard (PROV.tsv).
// A build that is not a release names itself (build=x.y.z+commit).
// The line starts with «#»: pandas skips it (read_csv(..., comment="#")), R too (comment.char = "#"); Excel shows it as row 1 (delete it, or Data > From Text/CSV and start at row 2).
// Every CSV/TSV and .xlsx goes through dl()/dlx() and gets it by default; an export adds the fields it knows ({table, file, p = panel}); the files of mzFinder, made for other programs, pass false.
/** The half window each of these XIC traces is read with in the files drawn, one text per distinct value. A typed ion carries its own (unit cell, ppm of the file):
 * not the panel default `p.tol`. @param {any[]} traces @param {any} p panel @returns {string} */
function xicTolText(traces, p) {
  const drawn = imageFiles(p), files = drawn.length ? drawn : [undefined];
  return [...new Set(traces.flatMap(t => files.map(/** @param {any} f */ f => {
    const q = t.ion && t.wda == null && f && window.HR ? HR.prof(f, f.lv) : null;
    if (q && q.hr) return `±${+(+(t.ppm ?? q.tol)).toFixed(3)} ppm`;
    return `±${+(+(f && window.HR ? HR.xicArgs(f, t, p)[1] : t.wda ?? t.w ?? p.tol)).toFixed(5)} Da`;
  })))].join(", ");
}
const PROV = (() => {
  /** the fields of the line, in this order; anything else the page collects is left out */
  const ORDER = ["build", "file", "background", "snip", "smooth", "tolerance", "polarity", "acquisition", "window_lo", "window_hi", "precursor_source", "search_mz", "precursor", "charge", "activation", "ce", "rt", "scan", "table", "date", "note"];
  /** the exact build when it is not a release: the site is published many times under one version, and its numbers can change @returns {Record<string, string>} */
  const build = () => (window.MZLAB_BUILD && window.MZLAB_BUILD !== window.MZLAB_VERSION ? { build: window.MZLAB_BUILD } : {});
  /** the time shown, when the panel stands on one scan @param {any} p @returns {Record<string, string>} */
  const at = p => (p.r0 != null && p.r1 != null && p.r1 - p.r0 < 0.01 ? { rt: `${((p.r0 + p.r1) / 2).toFixed(3)} min` } : {});
  /** what the page knows of the scan behind an MS2/MSn spectrum; unknown fields are left out (an average or several precursors give no single scan) @param {any} p @returns {Record<string, string>} */
  const ofScan = p => {
    /** @type {Record<string, string>} */
    const o = {}, j = p._scan, d = p._a && p._a.data || [], avg = p.avg && p.avg.length > 1;
    const precs = [...new Set(d.map(/** @param {any} x */ x => x.ion ?? x.prec).filter(/** @param {any} v */ v => v > 0))], f = E.files[p.k];
    const prec = !avg && j && j.prec > 0 ? j.prec : precs.length === 1 ? precs[0] : p.prec > 0 && !p.all ? p.prec : null;
    if (prec != null) o.precursor = String(+(+prec).toFixed(4));
    if (j && !avg) {
      const z = j.charge ?? j.z; if (z) o.charge = String(z);
      if (j.act) o.activation = j.act;
      if (j.ce != null) o.ce = j.nce ? `NCE ${+(+j.ce).toFixed(2)}` : `${+(+j.ce).toFixed(2)} eV`;
      if (j.rt != null) o.rt = `${(+j.rt).toFixed(3)} min`;
      if (j.no != null) o.scan = String(j.no);
    } else if (!avg) Object.assign(o, at(p));
    if (f && (f.polarity === "positive" || f.polarity === "negative")) o.polarity = f.polarity;
    return o;
  };
  /** the scan of an MS1 spectrum of one file: the number the instrument gave it; a mean has none @param {any} p @returns {Record<string, string>} */
  const ofSurvey = p => {
    const x = (p._a && p._a.data || []).filter(/** @param {any} q */ q => q.d && q.d.scans), d = x.length === 1 ? x[0].d : null;
    return d && d.scans === 1 && d.no != null ? { ...at(p), scan: String(d.no) } : {};
  };
  /** @param {any} p panel @returns {Record<string, string>} */
  const ofPanel = p => {
    /** @type {Record<string, string>} */
    const o = {};
    if (!p) return o;
    const fo = p.fondo || { mode: "none" };
    o.background = fo.mode === "auto" ? "SNIP" : fo.mode === "poly" ? `polynomial order ${fo.order}, ${fo.below} % below, tol ${fo.tol}` : fo.mode === "arpls" ? `arPLS lam ${fo.lam}, ratio ${fo.ratio}` : fo.mode === "tract" ? "tract" : p.bk != null && E.files[p.bk] ? `file ${E.files[p.bk].label}` : "none";
    if (fo.mode === "auto") o.snip = `${fo.w} min`;
    if (p.smooth != null) o.smooth = p.smooth ? `on, ${p.smooth === 5 ? 5 : 3} points` : "off";
    if (p.type === "xic" && p.traces?.length) o.tolerance = xicTolText(p.traces, p);
    if (p.type === "spec" && p.level >= 2) Object.assign(o, ofScan(p));
    else if (p.type === "spec" && !p.uv) Object.assign(o, ofSurvey(p));
    return o;
  };
  /** @param {any} [over] fields to set (or {p: panel}); the page state fills the rest @returns {Record<string, string>} */
  function ctx(over) {
    const { p, ...mine } = over || {}, panel = p || (E.active && E.panels.includes(E.active) ? E.active : null);
    const drawn = p ? imageFiles(p) : [];      // the table of a panel comes from the files it draws, not from every file of the tab
    const names = (drawn.length ? drawn : (E.files || []).filter(/** @param {any} f */ f => !f.gone && f.kind === E.tab)).map(/** @param {any} f */ f => f.label || f.file);
    /** @type {Record<string, string>} */
    const o = { ...build(), file: names.length > 3 ? names.slice(0, 3).join(", ") + ` (+${names.length - 3})` : names.join(", "), ...ofPanel(panel), date: new Date().toISOString().slice(0, 19) + "Z" };
    if (typeof UIP !== "undefined" && UIP.hrPpm != null && E.tab === "hr") o.tolerance = `${UIP.hrPpm} ppm`;
    for (const [k, v] of Object.entries(mine)) if (v != null) o[k] = String(v);
    return Object.fromEntries(ORDER.filter(k => o[k] != null).map(k => [k, o[k]]));
  }
  /** @param {any} [over] @returns {Promise<{schema: string, version: string, line: string, rows: string[][]}|null>} null (and a message) when the engine does not answer */
  async function get(over) {
    try {
      const r = await fetch("api/provenance?" + new URLSearchParams(ctx(over)));
      if (!r.ok) throw new Error("provenance");
      // «# mzLab x.y.z · key=value ...»
      const [schema, line] = (await r.text()).split("\n"), parts = line.split(" · "), version = parts[0].slice(8);
      return { schema, version, line, rows: [[window.APP_NAME, version], ...parts.slice(1).map(x => [x.slice(0, x.indexOf("=")), x.slice(x.indexOf("=") + 1)])] };
    } catch (_) { if (window.toast) window.toast(I18N.t("prov.fail")); return null; }
  }
  /** A text cell that a spreadsheet would run as a formula gets a leading ' (csv_safe in the engine); a number and a lone sign stay. @param {string} v */
  const safe = v => /^[=+@-]./.test(v) && !/^[+-][\d.,]+(e[+-]?\d+)?%?$/i.test(v) ? "'" + v : v;
  /** Text of a table (rows separated by \n) with the provenance line first, when the engine answers. The cells of a tab-separated one are made `safe`; the engine did it for its CSV. @param {string} text @param {any} [over] */
  async function tsv(text, over) {
    if (/^# mzLab /.test(text)) return text;
    if (/^.*\t/.test(text)) text = text.replace(/[^\t\n]+/g, safe);
    const r = await get(over);
    return r ? r.line + "\n" + text : text;
  }
  /** the sheets plus a last sheet «Provenance» (field / value) @param {any[]} sheets @param {any} [over] */
  async function sheets(sheets, over) {
    const r = await get(over);
    if (!r) return sheets;
    return [...sheets, { name: I18N.t("prov.sheet"), head: [I18N.t("prov.field"), I18N.t("prov.value")], rows: [["schema", r.schema], ...r.rows], widths: [16, 70] }];
  }
  return { ctx, get, tsv, safe, sheets };
})();
