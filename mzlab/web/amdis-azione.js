// @ts-check
// «Export for AMDIS…» of the chromatogram menu (Library group): the spectrum at the apex of every integrated peak of a GC-MS (electron ionisation) file, written by the engine
// as the NIST MSP library AMDIS imports (`spectrum-export/1`, format `amdis`; the same bytes as `mzlab-cli spectrum export --format amdis`). The page keeps no format: it reads the
// spectra and hands them over. Grey with a reason when the chart has no integrated peak or the file is not EI (`pulsanti-grigi.md`).
/** @typedef {Record<string, any>} Bag */
if (typeof AZIONI !== "undefined") {
  const W = /** @type {any} */ (window);
  // whether a file is EI, by the rule of ei.rs: asked once per file, the first time it is shown (a load of 200 files does not ask 200 times for files nobody looks at).
  // Kept by name: the place of a file changes when another one is removed or the list is put in another order
  /** @type {Map<string, boolean>} */ const ei = new Map();
  /** the requests on their way; `missed`: an index step arrived meanwhile, so an empty answer may be older than the index @type {Map<string, { missed: boolean }>} */
  const asking = new Map();
  const nameOf = (/** @type {number} */ k) => String(E.files[k]?.file ?? "");
  /** Whether file `k` is electron ionisation, by its scan filters or, when they are empty (MSConvert of a GC run), by the source of its header; null: not indexed yet.
   * @param {number} k @returns {Promise<boolean | null>} */
  async function ask(k) {
    const j = await J(`api/filters?k=${k}`), l = (j && j.filters) || [];
    if (!l.length) return null;
    if (!l.every((/** @type {Bag} */ g) => /^ms\d/.test(g.key))) return l.some((/** @type {Bag} */ g) => /(^|\s)EI(\s|$)/i.test(g.key));
    return !!(await J(`api/fileinfo?k=${k}`))?.ei;
  }
  /** @param {number} k */
  function probe(k) {
    const n = nameOf(k);
    if (!n || ei.has(n) || asking.has(n) || typeof J !== "function") return;
    const me = { missed: false };
    asking.set(n, me);
    ask(k).catch(() => null /* not a file with scan filters: stays unknown, which is grey */).then(yes => {
      if (asking.get(n) !== me) return;      // another file has taken this name meanwhile
      asking.delete(n);
      if (nameOf(k) === n && yes !== null) {      // else the list changed while the answer travelled: it may be of another file
        ei.set(n, yes);
        if (yes) W.BARRA?.syncMode();      // the Libraries tab opens for an EI file (barra.js)
      } else if (me.missed) {
        const f = E.files.find((/** @type {Bag} */ q) => q && !q.gone && !q._pre && q.file === n);
        if (f) probe(f.k);
      }
    });
  }
  /** @type {Set<string>} */ const tried = new Set();
  addEventListener("mzlab-index", (/** @type {any} */ e) => {
    if (typeof E === "undefined") return;
    const d = e.detail || {};
    // a file loaded again under a name already seen can be another file
    const old = [...new Set([...tried, ...ei.keys()])].filter(n => fileBase(n) === d.name);
    if (old.length && !E.files.some((/** @type {Bag} */ f) => !f.gone && old.includes(f.file))) old.forEach(n => { ei.delete(n); tried.delete(n); asking.delete(n); });
    E.files.forEach((/** @type {Bag} */ f) => { if (!f || f.gone || f._pre || !tried.has(f.file)) return;
      const on = asking.get(f.file);
      if (on) on.missed = true; else probe(f.k);
    });
  });
  // the bar asks this at every repaint: a file not seen yet is probed once from here, then again only by mzlab-index
  W.EI_FILES = { ask, any: () => {
    if (typeof E === "undefined") return false;
    const shown = E.files.filter((/** @type {Bag} */ f) => f && !f.gone && !f._pre && f.vis !== false);      // _pre: still read, a request about it is never answered (tic-provvisorio.js)
    shown.forEach((/** @type {Bag} */ f) => { if (!tried.has(f.file)) { tried.add(f.file); probe(f.k); } });
    return shown.some((/** @type {Bag} */ f) => !!ei.get(f.file));
  } };
  /** the integrated peaks of the chart that belong to a file seen as EI @param {Bag} p */
  const peaksOf = p => (p.ints || []).filter((/** @type {Bag} */ it) => it.k != null && ei.get(nameOf(it.k)));
  /** @param {Bag} c */
  const need = c => {
    const l = c.p.ints || [];
    if (!l.length) return "peaksNone";
    l.forEach((/** @type {Bag} */ it) => { if (it.k != null) probe(it.k); });
    return peaksOf(c.p).length ? "" : "noEi";
  };
  // the time of the highest point of the trace inside the window of the integration (the apex the peak list reports)
  /** @param {Bag} p @param {Bag} it */
  function apexOf(p, it) {
    const s = ((p._a && p._a.sr) || []).find((/** @type {Bag} */ q) => q.k === it.k && q.key === it.key), y = s && (s.ym || s.ys);
    if (!s || !y) return null;
    const lo = Math.min(it.a, it.b), hi = Math.max(it.a, it.b);
    let best = -1;
    for (let i = 0; i < s.x.length; i++) if (s.x[i] >= lo && s.x[i] <= hi && (best < 0 || y[i] > y[best])) best = i;
    return best < 0 ? null : s.x[best];
  }
  const half = 1e-4;      // min: the window of one exact scan (as NEAR of eventi.js)
  /** @param {Bag} c */
  async function run(c) {
    const p = c.p, spectra = [];
    // Different ions can point to the same scan. Keep coincident scans from different files.
    const scans = new Set(), names = new Set();
    for (const it of peaksOf(p)) {
      const rt = apexOf(p, it), f = E.files[it.k];
      if (rt == null || !f) continue;
      const scan = `${it.k}:${rt}`;
      if (scans.has(scan)) continue;
      scans.add(scan);
      const s = await getSpec(it.k, rt - half, rt + half, 1, "");
      if (!s || !s.mz || !s.mz.length) continue;
      const lab = String(it.name || "").trim();
      const timed = `${lab || f.label || f.file} RT ${rt.toFixed(4)}`;
      let name = lab || timed;
      if (names.has(name)) name = timed;
      for (let i = 2; names.has(name); i++) name = `${timed} (${i})`;
      names.add(name);
      spectra.push({ mz: s.mz, it: s.y, rt, sid: String(spectra.length + 1), file: f.label || f.file, name, polarity: 1 });
    }
    const doc = await W.WORKFLOW.engineExport("amdis", {}, spectra);
    const say = (/** @type {Bag} */ x) => I18N.t(x.key, x.params);
    if (doc.errors && doc.errors.length || !doc.text) { if (typeof nearMsg === "function") nearMsg((doc.errors || []).map(say).join(" ") || I18N.t("err.export.peaks")); return; }
    const f0 = E.files[peaksOf(p)[0].k], base = String(f0.label || f0.file || "spectra").replace(/\.[^.]+$/, "").replace(/[^\w.-]+/g, "_").slice(0, 60);
    await dl(`${base}_amdis.msp`, doc.text, "text/plain;charset=utf-8");
    if (W.WORKFLOW) W.WORKFLOW.logOp("export_amdis", { file: f0.file, n: spectra.length });
    if (doc.warnings && doc.warnings.length && typeof nearMsg === "function") nearMsg(doc.warnings.map(say).join(" "));
  }
  AZIONI.register({ id: "chrom.exportAmdis", group: "lib", order: 4, views: ["chrom", "xic"], download: true, iconKey: "save",
    name: () => I18N.t("ctx.chrom.exportAmdis"), tip: () => I18N.t("ctx.chrom.exportAmdis.tip"), needs: need, run });
}
