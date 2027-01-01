// @ts-strict
"use strict";
// Files of a maker (Thermo .raw, SCIEX .wiff + .wiff.scan, Agilent .D folder) are loaded as they are (rust-nativo.js): no mzML is made. A sample is listed as `x.mzML` (a File with the members attached:
// `mzlabNat`, read by lr.js) and goes through upload() like any mzML; «Download .mzML» writes its mzML on request. Classic script, loaded after conversione.js; the pure helpers are run by node in tests/test_nativo.py.

const NATIVO = {
  // one key for the dataset (its samples share the members in the browser storage): the name without odd characters + a random part
  key(ds) { return String(ds).replace(/[^\w.-]+/g, "_").slice(0, 60) + "-" + Math.random().toString(36).slice(2, 8); },
  // the File that stands for sample `c` (number `id`) of a dataset in the list of the files; `members` = [{ name, blob }], names relative to the dataset; `mod` = the readers module
  // the engine reads the dataset through (a SCIEX variant: "sciex", lettore-esterno.js), kept in the stub
  sample(name, key, members, c, id, centroid, sampleSize, mod) {
    const f = new File([JSON.stringify({ mzlab: "nat1", ds: key })], name),
      size = sampleSize != null ? sampleSize : (members.length === 1 ? members[0].blob.size : null);
    Object.defineProperty(f, "mzlabNat", { value: mod ? { key, members, c, id, centroid: !!centroid, size, mod } : { key, members, c, id, centroid: !!centroid, size } });
    if (typeof CONV !== "undefined") CONV.meta.set(name, { members, c, id });      // the sample name is asked for when «Name files by sample name» is chosen (conversione.js)
    return f;
  },
  // the size to show: the one of the sample or members
  size(f) { return f && f.mzlabNat ? f.mzlabNat.size : f && f.mzlabModulo ? f.mzlabModulo.size : f.size + (f.mzlabParts || []).reduce((n, b) => n + b.size, 0); },
  // the members of a file of the list: itself, and the `.ibd` of an `.imzML`, the spectra of a `.dx`, the counts and the calibration of a `.run`, the spectra and the calibration of a `.ffc` (imzml-pair.js)
  members(f) { return [f, ...(f.mzlabParts || [])].map(b => ({ name: b.name, blob: b })); },
  // the engine of the page when it reads the files of a maker as they are, else null
  async engine() { const rb = window.MZLAB_RUST_READY ? await window.MZLAB_RUST_READY : null; return rb && !rb.disabled && rb.nativo ? rb : null; },
  // Thermo .raw files: each is one sample; the other files go on as they are
  raws(files, taken) {
    const out = [];
    for (const f of files) {
      if (!/\.raw$/i.test(f.name)) { out.push(f); continue; }
      out.push(NATIVO.sample(convName(f.name, [...taken, ...files.filter(x => !/\.raw$/i.test(x.name)).map(x => x.name), ...out.map(x => x.name)]), NATIVO.key(f.name), [{ name: f.name, blob: f }], 0, 1, false));
    }
    return out;
  },
  // mzML files with MS-Numpress arrays (`isNumpress(f)`: the family `aperti` of the readers modules): each is one sample read as it is through the module, no mzML is written; the other files go on as they are.
  // One with UV spectra goes on too: its session has no optical matrix, so the site converts it
  async numpress(files, isNumpress) {
    const out = [];
    for (const f of files) {
      out.push(/\.mzml$/i.test(f.name) && !f.mzlabNat && !f.mzlabModulo && await isNumpress(f) && !await NATIVO.uvSpectra(f) ? NATIVO.sample(f.name, NATIVO.key(f.name), [{ name: f.name, blob: f }], 0, 1, false) : f);
    }
    return out;
  },
  // whether an mzML holds UV or PDA spectra: their terms may sit anywhere in it, so it is read piece by piece, up to the first one
  async uvSpectra(/** @type {Blob} */ f) {
    const step = 4 << 20, over = 32;
    for (let at = 0; at < f.size; at += step) if (/accession="MS:100080[456]"/.test(await f.slice(at, at + step + over).text())) return true;
    return false;
  },
  // the desktop app: its Files are stubs without bytes (desktop-shim.js) that no module of the page can read, and its native side reads every family. A file with an extension only a module
  // reads (`exts`) or an mzML the native readers take (`maybe(f)`, then MS-Numpress: a plain one is refused) becomes the samples the native side lists (`samplesOf`), named as the module names its mzML (`nameOf`); one the list already holds (`known`) is left out
  async desktop(files, exts, maybe, samplesOf, nameOf, known = async (/** @type {{ name: string, blob: Blob }[]} */ _mem) => false) {
    // the questions to the native side go out together, a few at a time (one after the other they held up a list of 100 files for over a second); the names are given after, in the order of the list
    const isXml = (/** @type {any} */ f) => /\.xml$/i.test(f.name), isOnly = (/** @type {any} */ f) => exts.some(e => f.name.toLowerCase().endsWith(e)), found = new Map(), todo = files.filter(f => !f.mzlabNat && !f.mzlabModulo);
    const ask = async () => {
      for (let f = todo.shift(); f; f = todo.shift()) {
        if (!isOnly(f) && !(/\.(mzml|xml)$/i.test(f.name) && await maybe(f))) continue;
        const mem = NATIVO.members(f); if (isOnly(f) && await known(mem)) { found.set(f, { again: true }); continue; }
        found.set(f, { mem, s: await samplesOf(mem).then(r => r.samples, () => null) });
      }
    };
    await Promise.all(Array.from({ length: Math.min(8, todo.length) }, ask));
    const out = [];
    for (const f of files) {
      const { mem, s, again } = found.get(f) || {}, only = isOnly(f) || isXml(f);
      if (again) continue;
      if (!s || !s.length) { out.push(f); continue; }
      const key = NATIVO.key(f.name);
      s.forEach((x, c) => out.push(NATIVO.sample(!only ? f.name : nameOf(s.length > 1 ? x.name : f.name), key, mem, c, x.id, false, s.length > 1 ? x.size : undefined)));
    }
    return out;
  },
  // an mzPeak with UV spectra: its session has no optical matrix, so the site converts it (the mzML carries the matrix). The names of the members are plain text in the directory at the end of the archive
  async optical(/** @type {{ name: string, blob: Blob }} */ m) {
    return /\.mzpeak$/i.test(m.name) && (await m.blob.slice(-65536).text()).includes("wavelength_spectra");
  },
  // the samples of a pair that the browser storage already holds with a current index (the same members: names, sizes, dates): their entries of `list`, else null (a part of them only, an engine without natsame); the desktop app answers natsame from its own store
  // every name of the list is a candidate: a sample named by its DATA name does not start with the stem of the pair
  // `samples` (optional) is the caller's thunk for rb.nativeSamples(mem): the pair is then parsed once for the check and for the caller
  async cached(rb, mem, list, samples) {
    if (!rb.nativeSame) return null;
    const cands = list.map(f => f.name); if (!cands.length) return null;
    const hits = await rb.nativeSame(mem, cands); if (!hits.length) return null;
    const s = (await (samples ? samples() : rb.nativeSamples(mem))).samples;
    return hits.length === s.length ? list.filter(f => hits.includes(f.name)) : null;
  },
  // «from the cache» on the row of each sample of `hit` (entries of the list); one that was removed a moment ago (its row stays until the undo ends) is opened again, as dropDups does for an mzML
  cachedRows(hit) {
    const L = /** @type {any} */ (window).MZLAB_LR;
    for (const x of hit) {
      CONVROWS.add(x.name, "open");
      CONVROWS.finish(x.name, "done", { scans: x.n_spectra || x.scans || 0, kind: (x.mixed || []).length > 1 ? "mixed" : x.kind, missing: L?.missing?.get(x.name) || 0, note: L?.noteKey?.(x.name) || "", cached: true });
      if (x.kind in GORD && !OPENNOW.isOpen(x.name) && !OPENNOW.coming(x.name)) OPENNOW.tick(x, true);
    }
    return hit.length > 0;
  },
  // a dataset given again: when `cached` finds it, its row says «from the cache» and true is returned (nothing to load). `samples`: its samples when it can hold several (a .raw and a .D hold one)
  async cachedOne(rb, mem, list, samples = async () => ({ samples: [{ id: 1 }] })) { return NATIVO.cachedRows(await NATIVO.cached(rb, mem, list, samples).catch(() => null) || []); },
  // the same for a dataset the readers module wrote as mzML in this page (it has no stub in OPFS for natsame): the sample of `list` whose source members (CONV.sources: names, sizes, dates) are these; lost with the page
  cachedModulo(mem, list) {
    const id = (/** @type {{ name: string, blob: any }[]} */ a) => a.map(m => m.name + "|" + m.blob.size + "|" + (m.blob.lastModified || 0)).sort().join("\n"), want = id(mem);
    return NATIVO.cachedRows(list.filter(x => { const s = CONV.sources.get(x.name); return !!s && s.mem.length === mem.length && id(s.mem) === want; }));
  },
  // the text key of a phase of the loading of a sample (the event mzlab-index carries `phase`), for CONVROWS and the rows of the loading
  rowState(phase) { return { read: "nread", open: "nopen", scans: "nscan", chrom: "nchrom" }[phase] || "index"; },
};

if (typeof module !== "undefined") module.exports = NATIVO;
