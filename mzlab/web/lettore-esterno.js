// @ts-strict
// The readers modules in the workers of the ENGINE (rust-worker.js, idx-worker.js): the engine (mzlab-wasm) has no reader for a Thermo `.raw`, a Waters `.raw` folder or an Agilent `.D`; the dataset is opened on the module of its family, loaded in the same
// worker on the first dataset of the family (carica-modulo.js, never for other files), and the engine reads it through `ExternalReader` (crates/mzlab-wasm/src/external.rs): synchronous calls, no mzML in between.
// The index crosses as one Uint8Array and a scan as its head and views of its columns, read by the engine (`transport.rs`); the engine refuses a module whose `protocollo()` is not its own (err.file.wiffLoad).
// `native_external(open)` of the engine takes `open(names, sizes, read)` -> the object of a session of the module, or null for a dataset no module reads. The module is loaded BEFORE the engine asks
// (`prepara`, async): the engine cannot wait for a download.
import { loadModulo, trapGuard, installZstd } from "./carica-modulo.js";
import { createTold } from "./told-traces.js";

/** the family whose module reads a dataset, by the name of its members (the same rule as `LETTORI_FAM` in lettori-famiglie.js, for the families the engine reads through a module); "" when none does */
export function famigliaEsterna(/** @type {string[]} */ names) {
  if (names.length === 1 && /\.mzml$/i.test(names[0])) return "aperti";      // the engine refuses an mzML with numpress arrays; the page makes a dataset of one only for those
  if (names.some(n => /(^|[/\\])_func(\d+\.dat|tns\.inf)$/i.test(n))) return "waters";   // a MassLynx folder (waters-raw.js): its members are «x.raw/_FUNC001.DAT»…, never a .raw FILE
  if (names.some(n => /\.wiff$/i.test(n)) && names.some(n => /\.wiff\.scan$/i.test(n))) return "sciex";   // a SCIEX pair: the engine has no .wiff reader (core feature `wiff-reader` off), every pair goes to the module
  if (names.length === 1 && /\.wiff$/i.test(names[0])) return "sciex";   // an old .wiff with its spectra inside (shell.js `wiffWhole`)
  // a Bruker `.d` (agilent-d.js `BrukerD`): the database and its bin tell it, before the Agilent rule (both are `.d` folders)
  if (names.some(n => /(^|[/\\])analysis\.(tdf|tsf)(_bin)?$/i.test(n))) return "bruker";
  if (names.some(n => /\.(ms2spectrum|msframe)\.(parquet|bin)$/i.test(n))) return "bruker";   // a miniTDF export
  if (names.some(n => /(^|[/\\])analysis\.baf(_idx)?$/i.test(n))) return "bruker";   // Q-TOF before the timsTOF, and FT-ICR
  if (names.some(n => /(^|[/\\])analysis\.yep$/i.test(n))) return "bruker";   // ion traps
  if (names.some(n => /\.m[/\\]apexacquisition\.method$/i.test(n))) return "misc";   // an FT-ICR run with its signal alone (agilent-d.js `BrukerD.APEX`)
  if (names.some(n => /(^|[/\\])fid$/i.test(n)) && names.some(n => /(^|[/\\])acqus?$/i.test(n))) return "bruker";   // a MALDI sample of the flex series
  if (names.some(n => /(^|[/\\])storage\.mcf_idx$/i.test(n))) return "bruker";   // an image of the flex series (agilent-d.js `BrukerFlex.containers`)
  // an Agilent `.D`: the engine has no reader for it (core feature `agilent-d` off); the members the reader of the module recognises it by (`AcqData/MSScan.bin`, or `data.ms` / `MSD1.MS` of a ChemStation run)
  if (names.some(n => /(^|[/\\])acqdata[/\\]msscan\.bin$/i.test(n) || /(^|[/\\])(data\.ms|msd[1-4]\.ms)$/i.test(n))) return "agilent";
  if (names.length === 1 && /\.(ms|ch|uv)$/i.test(names[0])) return "agilent";      // the `data.ms` or a detector file of a ChemStation run, copied out of its folder under any name
  if (/\.dx$/i.test(names[0]) || names.some(n => /\.ms(scan|peak)\.bin$/i.test(n))) return "agilent";      // an injection of OpenLab, with the files of its spectra (imzml-pair.js)
  if (names.some(n => /(^|[/\\])[^/\\]+\.(unt|u2)$/i.test(n))) return "bruker";      // what HyStar measured, without mass data (bruker.md)
  if (names.some(n => /\.d[/\\][^/\\]+\.(ch|uv)$/i.test(n))) return "agilent";      // a ChemStation run without a mass spectrometer
  if (names.length === 1 && /\.(qgd|lcd|gcd)$/i.test(names[0])) return "shimadzu";      // a Shimadzu GC/MS `.qgd`, GC `.gcd` or LC `.lcd` (shell.js moduliToNat): one file, one sample
  // the open formats of one file (shell.js SITE_NAT): ANDI/netCDF, mzPeak, mzXML, mzData, and the HDF5 ones (mzMLb, mz5)
  if (names.length === 1 && /\.(cdf|nc|mzpeak|mzxml|mzdata(\.xml)?|mzmlb|mz5|mbi|h5|iarc)$/i.test(names[0])) return "aperti";
  if (names.length === 1 && /\.(it[am]x?|epos|pos|rhit|mcd|im|sac|datx|icp|op|bin|xml|jpf|jsp|jdx|jcamp|spc|gaml|animl|mea|qmp|mzdb|trift|peg|smp|uep)$/i.test(names[0])) return "misc";
  // Peak lists are opened explicitly. A text member alone cannot identify a vendor folder.
  if (names.length === 1 && /^[^/\\]+\.(mgf|ms[12]|dta|pkl|xy|txt)$/i.test(names[0])) return "misc";
  if (names.length === 1 && /\.(arw|prm|res|result|penx)$/i.test(names[0])) return "traces";   // an LC without mass spectra (traces.md)
  if (names.some(n => /(^|[/\\])data\d+\.icp$/i.test(n))) return "misc";      // a run of the ICP-MS ChemStation (agilent-d.js `IcpChem`)
  if (names.some(n => /(^|[/\\])integrated\.index$/i.test(n))) return "misc";      // a run of a Nu Instruments ICP-TOF (agilent-d.js `NuTof`)
  if (names.some(n => /\.ffc$/i.test(n))) return "misc";   // a JEOL AccuTOF run: index, spectra and calibration (imzml-pair.js)
  if (names.some(n => /\.run$/i.test(n))) return "misc";   // an Axima spectrum: settings, counts and calibration (imzml-pair.js)
  if (/^[^/\\]+\.dat$/i.test(names[0]) && names.some(n => /\.(scn|exp)$/i.test(n))) return "misc";   // a MASsoft run: the values, the list of scans, the cycles and the instrument (imzml-pair.js)
  if (names.length === 2 && names.some(n => /\.imzml$/i.test(n)) && names.some(n => /\.ibd$/i.test(n))) return "aperti";   // an image: the text and its data (imzml-pair.js)
  if (names.length === 1 && /\.(dat|asc|cmbx)$/i.test(names[0])) return "thermo";      // a backup of Chromeleon, with the `.raw` in it, and EZChrom Elite: the readers of a `.dat` are in one module, which tells them by the content (traces.md)
  return names.some(n => /\.raw$/i.test(n)) ? "thermo" : "";
}

/** the error the page translates when the module cannot be loaded (thrown as the engine's own errors: a JSON string) */
function loadError(/** @type {string} */ fam, /** @type {any} */ e) {
  return JSON.stringify({ error_key: "err.file.moduleLoad", params: { family: fam, detail: String(e && e.message || e) } });
}

/** the methods of a session, each through `g` */
const wrap = (/** @type {(f: Function) => Function} */ g, /** @type {Record<string, Function>} */ o) => Object.fromEntries(Object.entries(o).map(([k, f]) => [k, g(f)]));

/** a session on module `w` (`read.measured`: the module gives the m/z without the lock mass correction, reading.rs), by what it has: the parts of a pair, the SHA-1 of the members the page knows, or neither */
const openOn = (/** @type {any} */ w, /** @type {string[]} */ names, /** @type {Float64Array} */ sizes, /** @type {Function} */ read, /** @type {string[]} */ sums, /** @type {number} */ part) =>
  w.open_part ? w.open_part(names, sizes, read, sums, part) : w.open_with_sha1 && sums.some(Boolean) ? w.open_with_sha1(names, sizes, read, sums) : w.open(names, sizes, read);

/** `read.lean` (rust-nativo.js `leanDi`): the browser had no room for the profile scans, session `h` reads the sample without them; a file with none to leave ends in `why`, the error that asked for it */
function leave(/** @type {any} */ w, /** @type {number} */ h, /** @type {string} */ why) { if (!(w.leave_profiles && w.leave_profiles(h))) { w.close(h); throw why; } }

/** The sessions opened before the engine asks, by the members and their SHA-1: `take` gives each once. @param {Map<string, any>} loaded the modules, by family */
function createEarly(loaded) {
  /** @type {Map<string, { w: any, h: number, c: number, header: string, turn: (read: Function) => void }>} */
  const kept = new Map(), live = /** @type {Set<any>} */ (new Set());      // live: the `read` of the sessions of the engine over a whole dataset
  const keyOf = (/** @type {ArrayLike<string>} */ names, /** @type {ArrayLike<number>} */ sizes, /** @type {string[]} */ sums) => sums.every(Boolean) ? JSON.stringify([Array.from(names), Array.from(sizes), sums]) : "";
  const drop = (/** @type {string} */ k) => { const e = kept.get(k); kept.delete(k); if (e) try { e.w.close(e.h); } catch (_) { /* a module that trapped: its sessions went with it */ } };
  return {
    /** the session of these members on module `w`, reading through `read` from now on; null when none is ready */
    take(/** @type {string[]} */ names, /** @type {Float64Array} */ sizes, /** @type {string[]} */ sums, /** @type {Function} */ read, /** @type {any} */ w) {
      const k = keyOf(names, sizes, sums), e = kept.get(k); live.add(read);
      if (!e) return null;
      if (e.w !== w) { drop(k); return null; }      // of an instance that trapped since
      kept.delete(k); e.turn(read);
      return e;
    },
    /** the session that reads through `read` was closed */
    left: (/** @type {Function} */ read) => { live.delete(read); },
    /** the engine has a session of its own over these copies (`toldKey` of rust-nativo.js): the other samples of a dataset share it, none is opened ahead */
    has: (/** @type {string} */ told) => [...live].some(r => r.told === told),
    /** opens the dataset (every member with its SHA-1) and reads the header of sample `c` while this worker has nothing else to do. Returns what closes the session if nobody took it.
     * Its reads go through `read` until the engine gives its own @param {string[]} names @param {Float64Array} sizes @param {string[]} sums @param {any} read @param {number} c @returns {() => void} */
    open(names, sizes, sums, read, c) {
      const fam = famigliaEsterna(names), w = loaded.get(fam), k = keyOf(names, sizes, sums);
      if (!w || !k || kept.has(k) || fam === "aperti") return () => {};      // an open format is read whole at its opening: two at once would hold its columns twice
      let now = read;
      const through = Object.assign((/** @type {number} */ i, /** @type {number} */ o, /** @type {number} */ n) => now(i, o, n),
        { into: (/** @type {number} */ i, /** @type {number} */ o, /** @type {Uint8Array} */ v) => { if (now.into) return now.into(i, o, v); const b = now(i, o, v.length); v.set(b); return b.length; } });
      try {
        const g = (/** @type {Function} */ f) => trapGuard(fam, f, () => loaded.delete(fam))(), h = g(() => openOn(w, names, sizes, through, sums, -1));
        if (kept.size > 3) drop(/** @type {string} */ (kept.keys().next().value));      // none is kept for a file nobody asked again
        const e = { w, h, c, header: "", turn: (/** @type {Function} */ r) => { now = r; } };
        kept.set(k, e); e.header = g(() => w.file_header(h, c));
      } catch (_) { drop(k); }      // the engine opens it itself and tells what is wrong
      return () => drop(k);
    },
  };
}

/** @param {Function} native_external the one of the .wasm of this worker @param {boolean} [table] the index builder: of the header it reads only what the scan table needs, so the module gives that alone (`table_header`: a `.raw` reads neither its method nor its trailers) */
export function createEsterno(native_external, table = false) {
  /** @type {Map<string, any>} the modules loaded, by family */
  const loaded = new Map(), early = createEarly(loaded), told = createTold(table); let registered = false, runs = /** @type {any} */ (null);
  /** @type {Map<string, string>} the SHA-1 of the members the page took while it copied them, by name and size (`prepara`) */
  const known = new Map(), takes = (/** @type {string} */ fam) => !!fam;
  // `part` (natives/open.rs of the engine): -1 the whole dataset, -2 the listing of a SCIEX pair, c >= 0 the blocks of its injection c alone (the module's `open_part`)
  const open = (/** @type {string[]} */ names, /** @type {Float64Array} */ sizes, /** @type {Function} */ read, /** @type {string[] | undefined} */ sha1, /** @type {number | undefined} */ part) => {
    const fam = famigliaEsterna(Array.from(names));
    if (!takes(fam)) return null;
    const w = loaded.get(fam);
    if (!w) throw loadError(fam, "module not loaded");
    const sums = Array.from(names, (n, i) => (sha1 && sha1[i]) || known.get(n + "\0" + sizes[i]) || "");
    // the module reads the members with the engine's own `read`; the SHA-1 of a member the page knows is not read again
    // a call that traps forgets the module here and in carica-modulo.js: the next `prepara` loads a fresh instance
    const g = (/** @type {Function} */ f) => trapGuard(fam, f, () => loaded.delete(fam)), traces = told.of(read);
    const lean = /** @type {any} */ (read).lean, mine = !lean && !/** @type {any} */ (read).measured && (part === undefined || part === -1) ? early.take(names, sizes, sums, read, w) : null, h = mine ? mine.h : g(() => openOn(w, names, sizes, read, sums, part ?? -1))(); if (lean) g(() => leave(w, h, lean))();
    return wrap(g, {
      // the version of the binary transport of the index and the scans (a module of an older build has none)
      protocol: () => (w.protocol ? w.protocol() : 1),
      samples: () => w.samples(h),
      // one Uint8Array: the columns of the index (crates/mzlab-core/src/transport.rs)
      index: (/** @type {number} */ c) => w.index(h, c),
      ...(w.index_rows ? { index_rows: (/** @type {number} */ c) => w.index_rows(h, c) } : {}),   // `bruker`: no TIC of a product scan
      scan: (/** @type {number} */ c, /** @type {number} */ k) => w.scan(h, c, k),
      // the scan as its head and views of the module's columns, copied by the engine in one piece each (a module of an older build has only `scan`)
      ...(w.scan_parts ? { scan_parts: (/** @type {number} */ c, /** @type {number} */ k) => { const r = runs?.parts(c, k); if (r) w.decoded_elsewhere?.(h, c, k, r[2]); return r || w.scan_parts(h, c, k); } } : {}),   // `bruker` notes the base peaks (BPC) of what it did not decode
      // one Uint8Array: what the mzML says of the scan besides its points (precursors, activation, the maker's totals)
      scan_extra: (/** @type {number} */ c, /** @type {number} */ k) => w.scan_extra(h, c, k),
      // the same, less what no row of the index reads (the trailer userParams): the index is built from it (a module of an older build has only `scan_extra`)
      ...(w.row_extra ? { row_extra: (/** @type {number} */ c, /** @type {number} */ k) => runs?.extra(c, k) || w.row_extra(h, c, k) } : {}),
      ...(w.scan_profile ? { scan_profile: (/** @type {number} */ c, /** @type {number} */ k) => w.scan_profile(h, c, k) } : {}),   // the profile a `.raw` keeps beside its centroids, else undefined
      // the points of a scan with their ion mobility, for the `mobility` module (rust-mobility.js); the families with an ion mobility have it
      ...(w.frame ? { frame: (/** @type {number} */ c, /** @type {number} */ k) => w.frame(h, c, k) } : {}),
      scan_header: (/** @type {number} */ c, /** @type {number} */ k) => w.scan_header(h, c, k),
      chromatograms: (/** @type {number} */ c) => traces.list(c, () => w.chromatograms(h, c)),
      chromatogram: (/** @type {number} */ c, /** @type {string} */ id) => traces.trace(c, id, () => w.chromatogram(h, c, id)),
      method: (/** @type {number} */ c) => w.method(h, c),
      file_header: (/** @type {number} */ c) => (mine && mine.c === c ? mine.header : table && w.table_header ? w.table_header(h, c) : w.file_header(h, c)),
      // the spectra not read, how many the file declares (undefined from an older module) and why: `warn.file.truncated`, `warn.raw.damaged` (empty from an older module)
      missing: (/** @type {number} */ c) => (w.missing ? w.missing(h, c) : 0), declared: (/** @type {number} */ c) => (w.declared ? w.declared(h, c) : undefined),
      cause: (/** @type {number} */ c) => (w.cause ? w.cause(h, c) : ""),
      // the `read-report/1` of the sample, the document `mzlab-cli file info` gives as `read_report` (a module of an older build has none: null)
      read_report: (/** @type {number} */ c) => (w.read_report ? w.read_report(h, c) : null),
      // the optical (DAD / PDA) answers of the modules with a detector (reading/dad.rs): JSON or null; `dad_data` the whole matrix as bytes (a module without a detector or of an older build has none)
      ...(w.dad_map ? {
        dad_map: (/** @type {number} */ c) => w.dad_map(h, c),
        dad_spectrum: (/** @type {number} */ c, /** @type {number} */ a, /** @type {number} */ b) => w.dad_spectrum(h, c, a, b),
        dad_wavelength: (/** @type {number} */ c, /** @type {number} */ a, /** @type {number} */ b) => w.dad_wavelength(h, c, a, b),
        dad_propose: (/** @type {number} */ c, /** @type {number} */ a, /** @type {number} */ b) => w.dad_propose(h, c, a, b),
        dad_data: (/** @type {number} */ c) => w.dad_data(h, c),
      } : {}),
      close: () => { early.left(read); return w.close(h); },
    });
  };
  return {
    /** the scans decoded ahead by the helpers of the index build (idx-scansioni.js) */ decoded: (/** @type {any} */ r = undefined) => (runs = r || runs),
    /** loads the module of the family that reads the dataset with these members (nothing for the others) and registers `open` on the engine; rejects with the JSON `err.file.moduleLoad` */
    async prepara(/** @type {string[]} */ names, /** @type {{ name: string, size: number, sha1?: string }[] | undefined} */ members, /** @type {string | undefined} */ mod = undefined) {
      // a member without a SHA-1 must not inherit the one of an earlier member with the same name and size
      for (const m of members || []) { const k = m.name + "\0" + m.size; if (m.sha1) known.set(k, m.sha1); else known.delete(k); }
      const fam = famigliaEsterna(names);
      if (!takes(fam)) return;
      if (!registered) { native_external(open); registered = true; }
      // `scan_parts` of `aperti` is synchronous: an mzML that mixes numpress and zstd spectra needs the decoder at hand. Best effort and asked every time (a decoder that trapped or did not download is
      // installed again): a numpress-only file never needs it, so a failed download must not stop the preparation; a scan that does need it answers `error.zstdModule`
      // (an mzXML, an mzData or a netCDF never holds zstd)
      if (fam === "aperti" && /\.(mzml|mzpeak|mzmlb|mz5)$/i.test(names[0])) await Promise.race([installZstd().catch(() => {}), new Promise(r => setTimeout(r, 4000))]);   // a stalled download waits 4 s at most
      // asked every time: `loadModulo` answers with the module it has, or loads a fresh one when a conversion of this worker (rust-nativo.js) trapped it
      try { loaded.set(fam, await loadModulo(fam)); } catch (e) { throw loadError(fam, e); }
    },
    /** the function `fn` of the module that reads the dataset with these members, for the routes the module answers whole (`native_samples`, `sample_ranges` of a SCIEX variant: the listing
     * the engine's own reader cannot give); null for any other dataset, when the module is not loaded (`prepara` first) or has no such function */
    direct(/** @type {string[]} */ names, /** @type {string} */ fn) { const fam = famigliaEsterna(names), w = fam === "sciex" && loaded.get(fam); return w && w[fn] ? trapGuard(fam, w[fn], () => loaded.delete(fam)) : null; },
    /** a session of the module over the members of a dataset, for the page's own reads (the series of the instrument log); `prepara` first */
    open, ahead: early.open, has: early.has, told,      // the traces the builder asked, for the sessions of the engine (told-traces.js)
    loaded: () => [...loaded.keys()],
    /** `early_tic(names, sizes, read)` of the module of `fam` once loaded (`prepara`): the TIC of a `.raw` from its scan head; null for a module of an older build */
    earlyTic(/** @type {string} */ fam) { const w = loaded.get(fam); return w && w.early_tic ? trapGuard(fam, w.early_tic, () => loaded.delete(fam)) : null; },
    /** `early_first(names, sizes, read, k, rt)` of the module of `fam`: the TIC and one scan of a `.raw` from one reading of its head; null for an older build */
    earlyFirst(/** @type {string} */ fam) { const w = loaded.get(fam); return w && w.early_first ? trapGuard(fam, w.early_first, () => loaded.delete(fam)) : null; },
    /** `early_warm(names, sizes, read)`, `early_warm_scan(k, rt, parent?)`, `early_warm_close()` of the module of `fam`: a `.raw` kept open for its scans; null for an older build */
    earlyWarm(/** @type {string} */ fam) { const w = loaded.get(fam), g = (/** @type {Function} */ f) => trapGuard(fam, f, () => loaded.delete(fam)); return w && w.early_warm ? { open: g(w.early_warm), scan: g(w.early_warm_scan), child: w.early_warm_scan.length >= 3 && g((/** @type {number} */ parent, k = -1) => w.early_warm_scan(k, NaN, parent)), close: g(w.early_warm_close) } : null; },
  };
}
