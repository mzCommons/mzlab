// @ts-strict
"use strict";
// Search: «In the open files» under a typed m/z, a number or a formula ion (lazy, loadScript("ricerca-dove.js") from ricerca.js). One row per open file with scans: the apex
// of the MS1 trace of the mass, and under it the MS2 scans that fragment it. Every number is the engine's (api/rawms2?op=where, the route `raw where` prints); a file
// without signal is listed as «not found», never hidden. A click opens the XIC of that file with the cursor on the apex, or the MS2 spectrum nearest the apex.
const RICDOVE = (() => {
  /** @typedef {{ic: string, chip: string, html: string, detail: string, run: () => void}} DoveRow */
  /** @typedef {{found: boolean, apex_rt: number | null, apex_intensity: number | null, n_scans_above: number, ms2_count: number, ms2_first_rt: number | null, ms2_nearest_rt: number | null, ms2_nearest_precursor: number | null}} WhereRow */
  const memo = new Map();
  const sci = (/** @type {number} */ v) => v >= 1e4 || v < 0.1 ? v.toExponential(1).replace("e+", "e") : String(Math.round(v * 10) / 10);
  /** The row of one file for this m/z (the engine, memoised per file and mass); null when the file has no answer. */
  async function ask(/** @type {{k: number}} */ f, /** @type {number} */ mz) {
    const key = FILEMEM.id(f) + "|" + mz;
    if (!memo.has(key)) {
      memo.set(key, fetch(`api/rawms2?k=${f.k}&op=where&mz=${encodeURIComponent(String(mz))}`).then(r => r.json())
        .then(j => (j && !j.error && Array.isArray(j.rows) && j.rows[0] ? /** @type {WhereRow} */ (j.rows[0]) : null)).catch(() => null));
      if (memo.size > 400) memo.delete(memo.keys().next().value);
    }
    return memo.get(key);
  }
  const until = async (/** @type {() => unknown} */ ok, /** @type {number} */ ms) => { for (let t = 0; t < ms && !ok(); t += 50) await new Promise(r => setTimeout(r, 50)); };
  /** The XIC of this file alone, the cursor on the apex once its trace is drawn. */
  async function goFile(/** @type {any} */ f, /** @type {number} */ mz, /** @type {number | null} */ rt) {
    const before = new Set(E.panels);
    await openXic(null, { mz, diretto: true, file: f.k });
    const p = E.panels.find((/** @type {any} */ q) => !before.has(q));
    if (!p || rt == null) return;
    await until(() => p._a, 4000);
    if (p._a) ricGoRt(rt, p);
  }
  /** The product-ion spectrum of the MS2 scan nearest the apex: the MS2 tab at that precursor, its chromatogram and spectrum at that RT. */
  function goMs2(/** @type {WhereRow} */ r) {
    const e = ms2Exps().find((/** @type {any} */ x) => x.prec != null && r.ms2_nearest_precursor != null && Math.abs(x.prec - r.ms2_nearest_precursor) <= 0.6);
    if (e && r.ms2_nearest_rt != null) extractMs2({ r0: r.ms2_nearest_rt, r1: r.ms2_nearest_rt }, e);
  }
  /** @param {number} mz  @returns {Promise<{id: string, title: string, rows: DoveRow[]}[]>} */
  async function groups(mz) {
    const files = scanFiles(E.files.filter((/** @type {any} */ f) => !f.gone));
    const got = await Promise.all(files.map((/** @type {any} */ f) => ask(f, mz)));
    /** @type {DoveRow[]} */
    const rows = [];
    files.forEach((/** @type {any} */ f, /** @type {number} */ i) => {
      const r = got[i]; if (!r) return;
      const name = EH(String(f.label || f.name));
      rows.push(r.found
        ? { ic: RIC_ICON.xic, chip: ricT("pal.k.where"), html: `${name} <span class="pal-d">${EH(ricT("pal.where.apex", { rt: String(Number(r.apex_rt).toFixed(2)), y: sci(r.apex_intensity ?? 0), n: String(r.n_scans_above) }))}</span>`, detail: "", run: () => { void goFile(f, mz, r.apex_rt); } }
        : { ic: RIC_ICON.xic, chip: ricT("pal.k.where"), html: `${name} <span class="pal-d">${EH(ricT("pal.where.none"))}</span>`, detail: "", run: () => { void goFile(f, mz, null); } });
      if (r.ms2_count > 0 && r.ms2_nearest_rt != null) rows.push({ ic: RIC_ICON.rt, chip: ricT("pal.k.ms2"), html: `${name} <span class="pal-d">${EH(ricT(r.found ? "pal.where.ms2" : "pal.where.ms2first", { n: String(r.ms2_count), rt: String(Number(r.ms2_nearest_rt).toFixed(2)) }))}</span>`, detail: "", run: () => goMs2(r) });
    });
    return rows.length ? [{ id: "where", title: ricT("pal.res.where"), rows }] : [];
  }
  /** The members of a homologue series (`CF2 series 412.9664`): a row for every member found in a file, none for the members a file does not hold; one calm row when no file holds any.
   * @param {number[]} mzs  @param {boolean} hr  @returns {Promise<{id: string, title: string, rows: DoveRow[]}[]>} */
  async function members(mzs, hr) {
    const files = scanFiles(E.files.filter((/** @type {any} */ f) => !f.gone));
    const got = await Promise.all(files.map((/** @type {any} */ f) => Promise.all(mzs.map(m => ask(f, m)))));
    /** @type {DoveRow[]} */
    const rows = [];
    files.forEach((/** @type {any} */ f, /** @type {number} */ i) => mzs.forEach((m, j) => {
      const r = got[i][j]; if (!r || !r.found) return;
      const apex = ricT("pal.where.apex", { rt: String(Number(r.apex_rt).toFixed(2)), y: sci(r.apex_intensity ?? 0), n: String(r.n_scans_above) });
      rows.push({ ic: RIC_ICON.xic, chip: ricT("pal.k.where"), html: `${EH(String(f.label || f.name))} <span class="pal-d">m/z ${hr ? m.toFixed(4) : m.toFixed(1)} · ${EH(apex)}</span>`, detail: "", run: () => { void goFile(f, m, r.apex_rt); } });
    }));
    if (!rows.length && files.length) rows.push({ ic: RIC_ICON.xic, chip: ricT("pal.k.where"), html: `<span class="pal-d">${EH(ricT("pal.where.nomembers"))}</span>`, detail: "", run: () => {} });
    return rows.length ? [{ id: "where", title: ricT("pal.res.where"), rows }] : [];
  }
  return { groups, members, sci };
})();
