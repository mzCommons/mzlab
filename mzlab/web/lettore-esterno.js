// @ts-strict
// The readers modules in the workers of the ENGINE (rust-worker.js, idx-worker.js): the engine (mzlab-wasm) has no reader for a Thermo `.raw`, a Waters `.raw` folder or an Agilent `.D`; the dataset is opened on the module of its family, loaded in the same
// worker on the first dataset of the family (carica-modulo.js, never for other files), and the engine reads it through `ExternalReader` (crates/mzlab-wasm/src/external.rs): synchronous calls, no mzML in between.
// The index crosses as one Uint8Array and a scan as its head and views of its columns, read by the engine (`transport.rs`); the engine refuses a module whose `protocollo()` is not its own (err.file.wiffLoad).
// `native_external(open)` of the engine takes `open(names, sizes, read)` -> the object of a session of the module, or null for a dataset no module reads. The module is loaded BEFORE the engine asks
// (`prepara`, async): the engine cannot wait for a download.
import { loadModulo, readyModulo, forgetIfTrapped, trapGuard, installZstd } from "./carica-modulo.js";

/** the family whose module reads a dataset, by the name of its members (the same rule as `LETTORI_FAM` in lettori-famiglie.js, for the families the engine reads through a module); "" when none does */
export function famigliaEsterna(/** @type {string[]} */ names) {
  if (names.length === 1 && /\.mzml$/i.test(names[0])) return "aperti";      // the engine refuses an mzML with numpress arrays; the page makes a dataset of one only for those
  if (names.some(n => /(^|[/\\])_func001\.dat$/i.test(n))) return "waters";   // a MassLynx folder (waters-raw.js): its members are «x.raw/_FUNC001.DAT»…, never a .raw FILE
  if (names.some(n => /\.wiff$/i.test(n)) && names.some(n => /\.wiff\.scan$/i.test(n))) return "sciex";   // a SCIEX pair: the engine has no .wiff reader (core feature `wiff-reader` off), every pair goes to the module
  // a Bruker `.d` (agilent-d.js `BrukerD`): the database and its bin tell it, before the Agilent rule (both are `.d` folders)
  if (names.some(n => /(^|[/\\])analysis\.(tdf|tsf)(_bin)?$/i.test(n))) return "bruker";
  if (names.some(n => /(^|[/\\])analysis\.baf$/i.test(n))) return "brukerbaf";   // Q-TOF before the timsTOF, and FT-ICR
  if (names.some(n => /(^|[/\\])analysis\.yep$/i.test(n))) return "brukeryep";   // ion traps
  if (names.some(n => /(^|[/\\])fid$/i.test(n)) && names.some(n => /(^|[/\\])acqus?$/i.test(n))) return "brukerflex";   // a MALDI sample of the flex series
  // an Agilent `.D`: the engine has no reader for it (core feature `agilent-d` off); the members the reader of the module recognises it by (`AcqData/MSScan.bin`, or `data.ms` / `MSD1.MS` of a ChemStation run)
  if (names.some(n => /(^|[/\\])acqdata[/\\]msscan\.bin$/i.test(n) || /(^|[/\\])(data\.ms|msd1\.ms)$/i.test(n))) return "agilent";
  if (names.length === 1 && /\.(qgd|lcd)$/i.test(names[0])) return "shimadzu";      // a Shimadzu GC/MS `.qgd` or LC `.lcd` (shell.js moduliToNat): one file, one sample
  // the open formats of one file (shell.js SITE_NAT): ANDI/netCDF, mzPeak, mzXML, mzData, and the HDF5 ones (mzMLb, mz5)
  const open = names.length === 1 && /\.(cdf|nc|mzpeak|mzxml|mzdata|mzmlb|mz5)$/i.exec(names[0])?.[1].toLowerCase();
  if (open) return open === "mzpeak" ? open : open === "mzmlb" || open === "mz5" ? "hdf5" : open.startsWith("mz") ? "mzxml" : "andi";
  return names.some(n => /\.raw$/i.test(n)) ? "thermo" : "";
}

/** the error the page translates when the module cannot be loaded (thrown as the engine's own errors: a JSON string) */
function loadError(/** @type {string} */ fam, /** @type {any} */ e) {
  return JSON.stringify({ error_key: "err.file.moduleLoad", params: { family: fam, detail: String(e && e.message || e) } });
}

/** the methods of a session, each through `g` */
const wrap = (/** @type {(f: Function) => Function} */ g, /** @type {Record<string, Function>} */ o) => Object.fromEntries(Object.entries(o).map(([k, f]) => [k, g(f)]));

/** The `sciex` module does not carry the text of the method document (`wiff-method`, crates/mzlab-core): it answers `{"defer":"sciexmetodo",...}` and the module `sciexmetodo` writes it from the same `.wiff`
 * (`wiff_metodo_pair`, the arguments are the answer's). That module is loaded by the first `lr_metodo` (rust-metodo.js) before it asks again, so a call here that finds it not loaded gives the answer back as it
 * is. `names`, `sizes`, `read` and `sums` are those of the dataset, the `.wiff` is the member the answer names. */
function deferredMethod(/** @type {string} */ r, /** @type {string[]} */ names, /** @type {Float64Array} */ sizes, /** @type {Function} */ read, /** @type {string[]} */ sums) {
  if (!r.startsWith('{"defer":"sciexmetodo"')) return r;
  const mm = readyModulo("sciexmetodo");
  if (!mm) return r;
  const a = JSON.parse(r), at = names.indexOf(a.name), i = at >= 0 ? at : names.findIndex(n => /\.wiff$/i.test(n));
  try { return mm.wiff_metodo_pair(names[i], sizes[i], read, i, a.sample, sums[i] || "", a.scan || 0, a.guessed || 0); }
  catch (e) { forgetIfTrapped("sciexmetodo", e); throw e; }
}

/** @param {Function} native_external the one of the .wasm of this worker */
export function createEsterno(native_external) {
  /** @type {Map<string, any>} the modules loaded, by family */
  const loaded = new Map();
  let registered = false;
  /** @type {Map<string, string>} the SHA-1 of the members the page took while it copied them, by name and size (`prepara`) */
  const known = new Map();
  const takes = (/** @type {string} */ fam) => !!fam;
  // `part` (natives/open.rs of the engine): -1 the whole dataset, -2 the listing of a SCIEX pair, c >= 0 the blocks of its injection c alone (the module's `open_part`)
  const open = (/** @type {string[]} */ names, /** @type {Float64Array} */ sizes, /** @type {Function} */ read, /** @type {string[] | undefined} */ sha1, /** @type {number | undefined} */ part) => {
    const fam = famigliaEsterna(Array.from(names));
    if (!takes(fam)) return null;
    const w = loaded.get(fam);
    if (!w) throw loadError(fam, "module not loaded");
    const sums = Array.from(names, (n, i) => (sha1 && sha1[i]) || known.get(n + "\0" + sizes[i]) || "");
    // the module reads the members with the engine's own `read`; the SHA-1 of a member the page knows is not read again
    // a call that traps forgets the module here and in carica-modulo.js: the next `prepara` loads a fresh instance
    const g = (/** @type {Function} */ f) => trapGuard(fam, f, () => loaded.delete(fam));
    const h = g(() => w.open_part ? w.open_part(names, sizes, read, sums, part ?? -1) : w.open_with_sha1 && sums.some(Boolean) ? w.open_with_sha1(names, sizes, read, sums) : w.open(names, sizes, read))();
    return wrap(g, {
      // the version of the binary transport of the index and the scans (a module of an older build has none)
      protocol: () => (w.protocol ? w.protocol() : 1),
      samples: () => w.samples(h),
      // one Uint8Array: the columns of the index (crates/mzlab-core/src/transport.rs)
      index: (/** @type {number} */ c) => w.index(h, c),
      scan: (/** @type {number} */ c, /** @type {number} */ k) => w.scan(h, c, k),
      // the scan as its head and views of the module's columns, copied by the engine in one piece each (a module of an older build has only `scan`)
      ...(w.scan_parts ? { scan_parts: (/** @type {number} */ c, /** @type {number} */ k) => w.scan_parts(h, c, k) } : {}),
      // one Uint8Array: what the mzML says of the scan besides its points (precursors, activation, the maker's totals)
      scan_extra: (/** @type {number} */ c, /** @type {number} */ k) => w.scan_extra(h, c, k),
      // the same, less what no row of the index reads (the trailer userParams): the index is built from it (a module of an older build has only `scan_extra`)
      ...(w.row_extra ? { row_extra: (/** @type {number} */ c, /** @type {number} */ k) => w.row_extra(h, c, k) } : {}),
      scan_header: (/** @type {number} */ c, /** @type {number} */ k) => w.scan_header(h, c, k),
      chromatograms: (/** @type {number} */ c) => w.chromatograms(h, c),
      chromatogram: (/** @type {number} */ c, /** @type {string} */ id) => w.chromatogram(h, c, id),
      method: (/** @type {number} */ c) => deferredMethod(w.method(h, c), names, sizes, read, sums),
      file_header: (/** @type {number} */ c) => w.file_header(h, c),
      // the spectra a truncated file declares but does not hold (a module of an older build has none)
      missing: (/** @type {number} */ c) => (w.missing ? w.missing(h, c) : 0),
      // why: `warn.file.truncated`, `warn.raw.eventsRefused`, `warn.raw.damaged` (empty for a module of an older build)
      cause: (/** @type {number} */ c) => (w.cause ? w.cause(h, c) : ""),
      // the `read-report/1` of the sample, the document `mzlab-cli file info` gives as `read_report` (a module of an older build has none: null)
      read_report: (/** @type {number} */ c) => (w.read_report ? w.read_report(h, c) : null),
      // the optical (DAD / PDA) answers of the `sciex`, `waters` and `thermo` modules: JSON or null; `dad_data` the whole matrix as bytes (a module without a detector or of an older build has none)
      ...(w.dad_map ? {
        dad_map: (/** @type {number} */ c) => w.dad_map(h, c),
        dad_spectrum: (/** @type {number} */ c, /** @type {number} */ a, /** @type {number} */ b) => w.dad_spectrum(h, c, a, b),
        dad_wavelength: (/** @type {number} */ c, /** @type {number} */ a, /** @type {number} */ b) => w.dad_wavelength(h, c, a, b),
        dad_propose: (/** @type {number} */ c, /** @type {number} */ a, /** @type {number} */ b) => w.dad_propose(h, c, a, b),
        dad_data: (/** @type {number} */ c) => w.dad_data(h, c),
      } : {}),
      close: () => w.close(h),
    });
  };
  return {
    /** loads the module of the family that reads the dataset with these members (nothing for the others) and registers `open` on the engine; rejects with the JSON `err.file.moduleLoad` */
    async prepara(/** @type {string[]} */ names, /** @type {{ name: string, size: number, sha1?: string }[] | undefined} */ members, /** @type {string | undefined} */ mod = undefined) {
      // a member without a SHA-1 must not inherit the one of an earlier member with the same name and size
      for (const m of members || []) { const k = m.name + "\0" + m.size; if (m.sha1) known.set(k, m.sha1); else known.delete(k); }
      const fam = famigliaEsterna(names);
      if (!takes(fam)) return;
      if (!registered) { native_external(open); registered = true; }
      // `scan_parts` of `aperti` is synchronous: an mzML that mixes numpress and zstd spectra needs the decoder at hand. Best effort and asked every time (a decoder that trapped or did not download is
      // installed again): a numpress-only file never needs it, so a failed download must not stop the preparation; a scan that does need it answers `error.zstdModule`
      if (fam === "aperti" || fam === "mzpeak" || fam === "hdf5") await Promise.race([installZstd().catch(() => {}), new Promise(r => setTimeout(r, 4000))]);   // a stalled download waits 4 s at most
      if (loaded.has(fam)) return;
      try { loaded.set(fam, await loadModulo(fam)); } catch (e) { throw loadError(fam, e); }
    },
    /** the function `fn` of the module that reads the dataset with these members, for the routes the module answers whole (`native_samples`, `sample_ranges` of a SCIEX variant: the listing
     * the engine's own reader cannot give); null for any other dataset, when the module is not loaded (`prepara` first) or has no such function */
    direct(/** @type {string[]} */ names, /** @type {string} */ fn) { const fam = famigliaEsterna(names), w = fam === "sciex" && loaded.get(fam); return w && w[fn] ? trapGuard(fam, w[fn], () => loaded.delete(fam)) : null; },
    /** a session of the module over the members of a dataset, for the page's own reads (the series of the instrument log); `prepara` first */
    open,
    loaded: () => [...loaded.keys()],
    /** `early_tic(names, sizes, read)` of the module of `fam` once loaded (`prepara`): the TIC of a `.raw` from its scan head; null for a module of an older build */
    earlyTic(/** @type {string} */ fam) { const w = loaded.get(fam); return w && w.early_tic ? trapGuard(fam, w.early_tic, () => loaded.delete(fam)) : null; },
    /** `early_first(names, sizes, read, k, rt)` of the module of `fam`: the TIC and one scan of a `.raw` from one reading of its head; null for an older build */
    earlyFirst(/** @type {string} */ fam) { const w = loaded.get(fam); return w && w.early_first ? trapGuard(fam, w.early_first, () => loaded.delete(fam)) : null; },
    /** `early_warm(names, sizes, read)`, `early_warm_scan(k, rt, parent?)`, `early_warm_close()` of the module of `fam`: a `.raw` kept open for its scans; null for an older build */
    earlyWarm(/** @type {string} */ fam) { const w = loaded.get(fam), g = (/** @type {Function} */ f) => trapGuard(fam, f, () => loaded.delete(fam)); return w && w.early_warm ? { open: g(w.early_warm), scan: g(w.early_warm_scan), child: w.early_warm_scan.length >= 3 && g((/** @type {number} */ parent, k = -1) => w.early_warm_scan(k, NaN, parent)), close: g(w.early_warm_close) } : null; },
  };
}
