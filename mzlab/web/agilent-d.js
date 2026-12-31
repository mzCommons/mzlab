// @ts-strict
"use strict";
// Agilent MassHunter .D folders (docs/agenti/agilent.md): a folder loaded with «Load a folder» (cartella-carica.js) holds a run as many files; the ones the Rust engine reads
// (AcqData/MSScan.bin, MSPeak.bin, ...) are grouped by their .D folder here, read as they are by the engine (rust-nativo.js) and handed to upload() as one sample each.
// The other files directly under AcqData (module traces, DAD data...) go along under the key «x:» + path: the readers module of the LC/MS variants keeps them as size and SHA-1 (docs/agenti/agilent-lcms.md).
// The pure parts (locate, group, mzmlName) have no DOM and are tested in node (tests/test_agilent_d.py).

// A Bruker `.d` folder shares the extension with Agilent's: its members tell it (timsTOF: analysis.tdf/.tsf with their bin; older Q-TOF and FT-ICR: analysis.baf; ion traps: analysis.yep). The readers module `bruker` reads it; the engine does not.
const BrukerD = {
  BRUKER: { tdf: "analysis.tdf", tdfbin: "analysis.tdf_bin", tdfwal: "analysis.tdf-wal", tsf: "analysis.tsf", tsfbin: "analysis.tsf_bin", tsfwal: "analysis.tsf-wal", baf: "analysis.baf", idx: "analysis.baf_idx", ami: "Calibrator.ami", cal: "calibration.sqlite", lc: "chromatography-data.sqlite", yep: "analysis.yep", ser: "ser", fid: "fid", scans: "scan.xml", imaging: "ImagingInfo.xml", sample: "SampleInfo.xml" },
  /** the LC program of the run, in the method folder the name of which changes from run to run (`bruker::hystar`) */
  HYSTAR: /^[^/]+\.m\/hystar\.method$/i,
  /** what HyStar measured, traces and diode array, beside the mass data or alone; any name (`bruker::unt`, `bruker::u2`) */
  LC: /^(x:)?[^/]+\.(unt|u2)$/i,
  /** the settings of an FT-ICR run, without which its signal (`ser`, `fid`) has no masses (`brukerftms`) */
  APEX: /^[^/]+\.m\/apexAcquisition\.method$/i,
  /** the signals: a run with nothing else to read is computed from them; without the settings they only name the notice (as `bruker::tdf_helpers::legacy_key`) */
  LEGACY: ["ser", "fid"],
  /** the files of a miniTDF export, told by how their names end (docs/agenti/bruker-minitdf.md); kept under «x:» + path */
  MINI: /^[^/]+\.(ms2spectrum\.(parquet|bin)|msframe\.(parquet|bin)|(mzcalib|timscalib|globalmetadata)\.parquet)$/i,
  mini: (/** @type {any} */ r) => Object.keys(r.files).filter(k => BrukerD.MINI.test(k.slice(2))),
  is: (/** @type {any} */ r) => !!(BrukerD.mini(r).some(k => /\.(ms2spectrum|msframe)\.parquet$/i.test(k)) || r.files.tdf || r.files.tsf || r.files.tdfbin || r.files.tsfbin || r.files.baf || r.files.yep || BrukerD.LEGACY.some(k => r.files[k]) || Object.keys(r.files).some(k => BrukerD.LC.test(k))),
  /** the members of each kind of run: the timsTOF files and `analysis.baf`, both with their recalibration (`cal`, `ami`) and with what the LC measured, `analysis.yep` */
  MEMBERS: /** @type {Record<string, string[]>} */ ({ tims: ["tdf", "tdfbin", "tdfwal", "tsf", "tsfbin", "tsfwal", "cal", "lc", "hystar"], baf: ["baf", "idx", "ami", "cal", "lc"], yep: ["yep", "lc"], ftms: ["ser", "fid", "scans", "imaging", "sample", "lc", "apex"], lc: [] }),
  /** the members the module takes (a BAF beside timsTOF files is not the run) */
  taken: (/** @type {any} */ r) => { const kind = BrukerD.kind(r); if (kind === "mini") return BrukerD.mini(r); const own = BrukerD.MEMBERS[kind].filter(k => r.files[k]); return own.length || kind === "lc" ? [...own, ...Object.keys(r.files).filter(k => BrukerD.LC.test(k))] : own; },
  /** the path of the member `n` in the run, with the capitals it has on the disk (`Analysis.yep`): the mzML names it, as the app and the CLI do; a data file given alone has the name of its sample, and takes the one of the member */
  member: (/** @type {any} */ r, /** @type {string} */ n) => {
    const own = r.files[n].name, plain = BrukerD.BRUKER[n];
    return n === "hystar" || n === "apex" ? r[n] : !plain ? n.slice(2) : own && (own.toLowerCase() === plain.toLowerCase() || (n === "baf" && r.files.idx)) ? own : plain;
  },
  kind: (/** @type {any} */ r) => r.flex ? "flex" : BrukerD.mini(r).length && !r.files.tdf && !r.files.tsf ? "mini" : r.files.tdf || r.files.tsf ? "tims" : r.files.yep && !r.files.baf ? "yep" : !r.files.baf && r.files.apex && BrukerD.LEGACY.some(k => r.files[k]) ? "ftms" : r.files.baf || BrukerD.LEGACY.some(k => r.files[k]) ? "baf" : "lc",
  /** the missing half of a database and bin pair (as `bruker::tdf_aiuti::riconosci`) */
  missing: (/** @type {any} */ r) => [...[["tdf", "tdfbin"], ["tsf", "tsfbin"]].flatMap(([a, b]) => r.files[a] && !r.files[b] ? [b] : !r.files[a] && r.files[b] ? [a] : []).map(k => BrukerD.BRUKER[k]),
    ...BrukerD.mini(r).map(k => k.slice(2)).filter(n => /\.(ms2spectrum|msframe)\.parquet$/i.test(n)).map(n => n.replace(/parquet$/i, "bin")).filter(n => !BrukerD.mini(r).some(k => k.slice(2).toLowerCase() === n.toLowerCase()))],
  /** a Bruker run: an error with a key, or a sample the module writes as mzML (shell.js moduloToMzml) */
  async toModulo(/** @type {any} */ r, /** @type {any} */ out, /** @type {any} */ T, /** @type {string} */ nm, /** @type {any} */ rb) {
    const M = window.LETTORI_MOD, mem = r.flex || BrukerD.taken(r).map(n => ({ name: r.name + "/" + BrukerD.member(r, n), blob: r.files[n] }));
    if (r.missing.length) out.errs.push([T("err.file.brukerNoBin", { name: r.name, file: r.missing[0] }), r.name]);
    else if (!mem.length) out.errs.push([T("err.file.brukerFtms"), r.name]);
    else if (!M) out.errs.push([T("err.file.notAccepted", { name: r.name }), r.name]);
    else if (rb && !rb.disabled && rb.nativeSamples) {
      // read as it is: the members are copied into OPFS and the engine reads them through the module of the family (lettore-esterno.js), no mzML in between
      try {
        if (await NATIVO.cachedOne(rb, mem, ST.files || [])) return;      // the same folder again (same members, its copy and index stored): its sample stays the one of the list
        const s = (await rb.nativeSamples(mem)).samples;
        out.files.push(NATIVO.sample(nm, NATIVO.key(r.name), mem, 0, s.length ? s[0].id : 1, false));
      } catch (e_) { const e = /** @type {Lanciato} */ (e_); out.errs.push([e.json ? I18N.err(e.json).message : e.message, r.name]); }
    }
    else if (NATIVO.cachedModulo(mem, ST.files || [])) return;      // the same folder again: its sample stays the one of the list
    else out.files.push(M.stand(nm, mem, 0, BrukerD.kind(r) === "ftms" ? "misc" : "bruker"));
  },
};

// A Bruker flex (MALDI) sample is a folder with any name: below it one folder for each spot (`0_B1`), run and spectrum, with `fid` and `acqus` (docs/agenti/bruker-flex.md).
// The same rule as `flexname.rs` of the engine and `folder.rs` of the readers.
const BrukerFlex = {
  /** the run `r` without the empty signal that an imaging run of an FT-ICR leaves beside its containers (docs/agenti/bruker-mcf.md) */
  filled: (/** @type {any} */ r) => ({ files: Object.fromEntries(Object.entries(r.files).filter(([k, f]) => !(BrukerD.LEGACY.includes(k) && f.size === 0))) }),
  /** the members of an imaging run of these instruments or of an FT-ICR, whose spectra are in `.mcf` containers: none when the run `r` has data of its own (its containers then hold results alone) */
  containers: (/** @type {any} */ r) => BrukerD.is(BrukerFlex.filled(r)) || !r.mcf.some((/** @type {File} */ f) => /^storage\.mcf_idx$/i.test(f.name)) ? null : r.mcf.map((/** @type {File} */ f) => ({ name: r.name + "/" + f.name, blob: f })),
  SPOT: /^\d+_[A-Z][A-Z\d]*\d$/,
  /** the sample folder of the spectrum folder `dir` («plate/mix/0_B1/1/1SRef/»): above the spot, the spot itself when nothing is above it, `dir` when there is no spot */
  root(/** @type {string} */ dir) {
    const p = dir.split("/").filter(Boolean), i = p.findIndex((s, k) => BrukerFlex.SPOT.test(s) && /^\d+$/.test(p[k + 1] || ""));
    return (i < 0 ? p : p.slice(0, Math.max(i, 1))).join("/") + "/";
  },
  /** the samples among the files (every spectrum with its parameters, as the members of the dataset), and the files outside them; the maker's results inside a sample are left */
  group(/** @type {File[]} */ files, /** @type {(f: File) => string} */ dirOf) {
    const acqu = new Set(files.filter(f => /^acqus?$/i.test(f.name)).map(dirOf)), roots = new Map();
    for (const f of files) if (/^fid$/i.test(f.name) && acqu.has(dirOf(f))) { const r = BrukerFlex.root(dirOf(f)); if (!roots.has(r)) roots.set(r, []); }
    if (!roots.size) return { runs: [], rest: files };
    const rest = [];
    for (const f of files) {
      const d = dirOf(f), parts = d.split("/");
      const root = parts.map((_, i) => parts.slice(0, i + 1).join("/") + "/").find(r => roots.has(r));
      if (!root) rest.push(f);
      else if (/^(fid|acqus?)$/i.test(f.name)) roots.get(root).push(f);
    }
    const runs = [...roots].map(([root, fs]) => {
      const name = root.split("/").filter(Boolean).pop() || "";
      return { name, root, files: {}, found: [], bruker: true, missing: [], flex: fs.map((/** @type {File} */ f) => ({ name: name + "/" + (dirOf(f) + f.name).slice(root.length), blob: f })) };
    });
    return { runs, rest };
  },
};

// A run of a Nu Instruments ICP-TOF is a folder with any name, one for each line of an image (docs/agenti/rare.md): the members its reader takes (`runfolder::nu`). The raw samples beside them (`1.raw`) are no Thermo file.
const NuTof = {
  is: (/** @type {string} */ rel) => /^(run\.info|integrated\.index|\d+\.integ)$/i.test(rel),
  members: (/** @type {any} */ r) => r.nu.some((/** @type {File} */ f) => /^integrated\.index$/i.test(f.name)) ? r.nu.map((/** @type {File} */ f) => ({ name: r.name + "/" + f.name, blob: f })) : null,
};

// A run of the ICP-MS ChemStation is a `.D` with `DATA01.ICP` (docs/agenti/agilent-icp.md); the tuning beside it is no data of the run.
const IcpChem = {
  is: (/** @type {string} */ rel) => /^data\d+\.icp$/i.test(rel),
  members: (/** @type {any} */ r) => r.icp.length ? r.icp.map((/** @type {File} */ f) => ({ name: r.name + "/" + f.name, blob: f })) : null,
};

// «1.5 MB»: the size of a file seen, in the notice of a folder that is not whole
const agSizeText = /** @type {(n: number) => string} */ n => n < 1024 ? n + " B" : n < 1048576 ? (n / 1024).toFixed(1) + " kB" : (n / 1048576).toFixed(1) + " MB";
// what the browser gave for a folder, as the notice lists it (the first 30 entries), so «incomplete copy» can be told from a bug
const agFoundText = /** @type {(r: { found: string[] }) => string} */ r => r.found.length ? r.found.slice(0, 30).join(", ") + (r.found.length > 30 ? ", ..." : "") : "-";
// the outer x.D of x.D/x.D is no run, whatever small file lies in it
const agOuter = /** @type {(r: { root: string, missing: string[] }, list: { root: string }[]) => boolean} */ (r, list) => r.missing.length > 0 && list.some(q => q !== r && q.root.startsWith(r.root));
// a folder of any name with the main file of a run (DATA.MS or MSD1.MS, the DATA01.ICP of an ICP-MS, a Bruker analysis.*, AcqData/MSScan.bin) is a run too (`runfolder::RUN_FILES`): { root, name: "x.D", rel } of the file
// `path` under one of the folders `bare`, else null
const agMain = /** @type {(path: string) => string | undefined} */ path => (/^(.+\/)(?:(?:data|msd1)\.ms|data01\.icp|analysis\.(?:tdf|tsf|baf|yep)|[^/]+\.(?:ms2spectrum|msframe)\.parquet|storage\.mcf_idx|integrated\.index|acqdata\/msscan\.bin)$/i.exec(path) || [])[1];
const agBare = /** @type {(path: string, bare: Set<string>) => { root: string, name: string, rel: string } | null} */ (path, bare) => {
  const root = [...bare].find(d => path.startsWith(d));
  return root ? { root, name: root.split("/").slice(-2)[0] + ".D", rel: path.slice(root.length) } : null;
};
// the first two bytes of the runs whose extension other programs use too: `.ms` of ChemStation (SIRIUS reads a text), `.dx` of OpenLab and of JCAMP-DX (OpenDX has another), Clarity, EZChrom, UNICORN (`foreign` of folder_cmd.rs);
// a file of the disk in the desktop app has no bytes here: its name tells
const agSigns = /** @type {Record<string, string[]>} */ ({ ms: ["\x012"], dx: ["PK", "##"], prm: ["Z\xa5"], asc: ["Ve"], res: ["\x11G", "PK"], result: ["\x11G", "PK"] });
const agForeignMs = async (/** @type {File} */ f) => {
  const ext = f.name.toLowerCase().split(".").pop() || "", signs = agSigns[ext];
  if (!signs) return false;
  const b = new Uint8Array(await f.slice(0, 2).arrayBuffer());
  return b.length < 2 ? ext === "ms" && !/(data|msd[1-4])\.ms$/i.test(f.name) : !signs.includes(String.fromCharCode(...b));
};

// a triple quadrupole of Bruker leaves its one `.xms` file in a `.d` folder: the file is the run, the rest of the folder says nothing of it (varian-xms.md)
const agXms = (/** @type {File} */ f) => /\.xms$/i.test(f.name);

const agDirOf = f => (typeof CartCarica !== "undefined" ? CartCarica.dir(f) : (f.webkitRelativePath || "").replace(/[^/]*$/, ""));

const agBatch = (() => {
  // BatchLog.csv is a hint about sibling runs only. Never open a path supplied by the log.
  /** @param {File} f @returns {Promise<string[]>} */
  async function loggedNames(f) {
    if (f.size > 2 * 1024 * 1024) return [];
    try {
      if (/^application\/x-mzlab-file;id=/.test(f.type)) {
        const rb = await window.MZLAB_RUST_READY;
        return JSON.parse((await rb.rpc({ op: "lr_agilent_batch", blob: f })).info);
      }
      const text = new TextDecoder("utf-8", { fatal: true }).decode(await f.arrayBuffer());
      const names = []; let col = -1, begin = 0, quoted = false;
      for (let i = 0; i <= text.length; i++) {
        if (text[i] === '"') quoted = !quoted;
        if (i < text.length && (quoted || text[i] !== "\n")) continue;
        const row = tableCells(text.slice(begin, i), ","); begin = i + 1;
        if (col < 0) { col = row.findIndex(v => v.trim().toLowerCase() === "file name"); continue; }
        const name = (row[col] || "").split(/[\\/]/).pop()?.trim();
        if (name && name.length > 2 && /\.d$/i.test(name)) names.push(name);
      }
      return names;
    } catch (_) { return []; } // an unreadable log never prevents opening the runs
  }

  /** In the naturally sorted list, replace only the slots of runs in this batch.
   * @param {any[]} runs @param {File[]} logs @returns {Promise<string[][]>} */
  async function batchOrder(runs, logs) {
    const batches = [];
    for (const log of logs) {
      const root = agDirOf(log), slots = [];
      for (const [i, r] of runs.entries()) if (!r.bruker && r.root === root + r.name + "/") slots.push(i);
      if (!slots.length) continue;
      const rank = new Map();
      for (const name of await loggedNames(log)) if (!rank.has(name.toLowerCase())) rank.set(name.toLowerCase(), rank.size);
      const group = slots.map(i => runs[i]);
      if (!group.some(r => rank.has(r.name.toLowerCase()))) continue;
      const pos = (/** @type {any} */ r) => rank.get(r.name.toLowerCase()) ?? rank.size;
      group.sort((a, b) => pos(a) - pos(b));
      const names = /** @type {string[]} */ ([]);
      group.forEach((r, i) => { runs[slots[i]] = r; r.batchNames = names; });
      batches.push(names);
    }
    return batches;
  }

  /** Keep manual rows and unrelated files in place. Only successful, newly named runs participate.
   * @param {string[]} rows @param {string[]} manual @param {string[][]} batches */
  function batchRows(rows, manual, batches) {
    const prior = new Set(manual), at = new Map(rows.map((n, i) => [n, i]));
    for (const batch of batches) {
      const names = batch.filter(n => at.has(n) && !prior.has(n));
      const slots = names.map(n => /** @type {number} */ (at.get(n))).sort((a, b) => a - b);
      names.forEach((n, i) => { rows[slots[i]] = n; });
    }
    return rows;
  }

  return {batchOrder, batchRows};
})();

// method folders *.m outside any .D run (the acquisition method of a GC/MS, e.g. «Geosmin and MIB method for scan.m»): their files are not data and not «ignored»; they are held
// here with their folder name, so the Method section can read them. { methods: [{ name, root, files: [File] }], rest }. Hidden files inside (.DS_Store) are dropped.
const agHeld = /** @type {{ name: string, root: string, files: File[] }[]} */ ([]);
function agGroupMethods(files) {
  const found = new Map(), rest = [];
  for (const f of files) {
    const parts = (agDirOf(f) + f.name).split("/"), i = parts.findIndex((p, k) => k < parts.length - 1 && /\.m$/i.test(p) && p.length > 2);
    if (i < 0) { rest.push(f); continue; }
    const root = parts.slice(0, i + 1).join("/") + "/", m = found.get(root) || { name: parts[i], root, files: [] };
    found.set(root, m);
    if (f.name[0] !== ".") m.files.push(f);
  }
  return { methods: [...found.values()], rest };
}

const AgilentD = (() => {
  // the files of a run that the engine takes, by the name of its argument; scan and peak are required unless there is a ChemStation file (data.ms, or MSD1.MS of an LC/MSD)
  const NEED = { scan: "AcqData/MSScan.bin", peak: "AcqData/MSPeak.bin", xsd: "AcqData/MSScan.xsd", ts: "AcqData/MSTS.xml", devices: "AcqData/Devices.xml", contents: "AcqData/Contents.xml", tree: "AcqData/MSTree2.bin", acqmeth: "acqmeth.txt", datams: "data.ms", datasim: "dataSim.ms", msd: "MSD1.MS", msd2: "MSD2.MS", msd3: "MSD3.MS", msd4: "MSD4.MS", profile: "AcqData/MSProfile.bin", masscal: "AcqData/MSMassCal.bin", defcal: "AcqData/DefaultMassCal.xml", acqxml: "AcqData/AcqMethod.xml", sampleinfo: "AcqData/sample_info.xml", sequence: "AcqData/sequence.xml" };
  // the small files beside AcqData that the reader keeps in the metadata (`OTHERS` of agilent/reader.rs), the detector files of a ChemStation run and the method of a GC triple quadrupole
  const OTHER = /^(AcqData\/([^/]+\.m\/qqqacqmethod\.xml|[^/]+)|AcqData-CumulativeAuditTrail\.xml|checksum\.xml|GC\.ini|PRE_POST\.INI|runstart\.txt|IndexedDataConverter\.log|ACQ\.M\/ACQ\.MS|MSACQINF\.REG|MSTS_XAddition\.xml|[^/]+\.(uv|ch))$/i, relOf = /** @type {(k: string) => string} */ k => /** @type {any} */ (NEED)[k] || k.slice(2);

  // where a file lies in a .D folder: { root: "a/b/x.D/", name: "x.D", rel: "AcqData/MSScan.bin" }, or null when no folder above it is called *.D. The innermost one is the run (x.D.zip extracted into a folder of its name)
  function locate(f) {
    const parts = (agDirOf(f) + f.name).split("/");
    const i = parts.findLastIndex((p, k) => k < parts.length - 1 && /\.d$/i.test(p) && p.length > 2);
    if (i < 0) return null;
    return { root: parts.slice(0, i + 1).join("/") + "/", name: parts[i], rel: parts.slice(i + 1).join("/") };
  }

  // the runs among the files, and the files that are not part of any .D folder. A run: { name, root, files: { scan, peak, ... }, missing: [names of required files not found; none when there is a data.ms, a MSD1.MS or a file of a detector] }
  function group(files) {
    const runs = new Map(), rest = [], one = new Set(files.filter(agXms).map(f => locate(f)?.root)), bare = new Set(files.filter(f => !locate(f)).flatMap(f => agMain(agDirOf(f) + f.name) || []));
    for (const f of files) {
      const loc = locate(f) || agBare(agDirOf(f) + f.name, bare);
      if (!loc || one.has(loc.root)) { if (!loc || agXms(f)) rest.push(f); continue; }
      const r = runs.get(loc.root) || { name: loc.name, root: loc.root, files: {}, mcf: [], nu: [], icp: [], baf: [], seen: new Set(), found: [] };
      runs.set(loc.root, r);
      r.seen.add(loc.rel.toLowerCase()); r.found.push(loc.rel + " (" + agSizeText(f.size) + ")");
      const hit = Object.entries({ ...NEED, ...BrukerD.BRUKER }).find(([, rel]) => rel.toLowerCase() === loc.rel.toLowerCase()); if (hit) r.files[hit[0]] = f; else if (BrukerD.MINI.test(loc.rel)) r.files["x:" + loc.rel] = f; else if (BrukerD.HYSTAR.test(loc.rel)) { if (!r.hystar || loc.rel < r.hystar) { r.files.hystar = f; r.hystar = loc.rel; } } else if (BrukerD.APEX.test(loc.rel)) { if (!r.apex || loc.rel < r.apex) { r.files.apex = f; r.apex = loc.rel; } } else if (/^[^/]+\.mcf(_idx)?$/i.test(loc.rel)) r.mcf.push(f); else if (NuTof.is(loc.rel)) r.nu.push(f); else if (IcpChem.is(loc.rel)) r.icp.push(f); else if (/^(?!extension\.baf$)[^./][^/]*\.baf$/i.test(loc.rel)) r.baf.push(f); else if ((OTHER.test(loc.rel) || BrukerD.LC.test(loc.rel)) && f.name[0] !== ".") r.files["x:" + loc.rel] = f;
    }
    for (const r of runs.values()) if (!r.files.baf && r.files.idx && r.baf.length === 1) r.files.baf = r.baf[0];   // a data file with another name than analysis.baf (`runfolder::renamed_baf`)
    const list = [...runs.values()].map(r => { const mcf = BrukerFlex.containers(r) || NuTof.members(r) || IcpChem.members(r); return mcf ? { name: r.name, root: r.root, files: {}, found: r.found, bruker: true, missing: [], flex: mcf } : { name: r.name, root: r.root, files: r.files, hystar: r.hystar, apex: r.apex, found: r.found, bruker: BrukerD.is(r), missing: BrukerD.is(r) ? BrukerD.missing(r) : r.files.datams || Object.keys(r.files).some(k => /^(msd|x:[^/]+\.(uv|ch)$)/i.test(k)) ? [] : ["scan", "peak"].filter(k => !r.files[k] && !(k === "peak" && r.files.profile)).map(k => NEED[k]) }; });
    const flex = BrukerFlex.group(rest, agDirOf);
    return { runs: [...list.filter(r => !agOuter(r, list)), ...flex.runs], rest: flex.rest };
  }

  // the notice of a folder that is not whole: one missing file is named, with both the list of what arrived is shown
  const lackKey = /** @type {(r: { missing: string[] }) => string} */ r => r.missing.length > 1 ? "err.file.notAgilentDList" : r.missing[0] === NEED.scan ? "err.file.agilentNoScan" : "err.file.agilentNoPeaks";

  // name of the mzML of a run: «x.D» → «x.mzML»; two runs of the same name in different folders take the name of the folder above (as cartella-carica.js does for equal names)
  function mzmlName(run, taken) {
    const base = plainName(run.name.replace(/\.d$/i, ""));
    const above = run.root.split("/").filter(Boolean).slice(0, -1).pop() || "";
    const seen = new Set(taken.map(n => n.toLowerCase()));
    let name = base + ".mzML";
    for (let i = 1; seen.has(name.toLowerCase()); i++) name = `${base} (${above || i}${above && i > 1 ? " " + i : ""}).mzML`;
    return name;
  }

  // ---- page part: converts the runs with the engine; resolves to the Files of mzML (a run that fails is a stand-in that the notice of the batch names)
  async function toMzml(runs) {
    const T = (k, p) => I18N.t(k, p), out = /** @type {{ files: File[], errs: any[] }} */ ({ files: [], errs: [] });
    if (!runs.length) return [];
    const rb = window.MZLAB_RUST_READY ? await window.MZLAB_RUST_READY : null;
    const taken = (ST.files || []).map(x => x.name);
    for (const r of runs) {
      const first = out.files.length;
      if (r.bruker) await BrukerD.toModulo(r, out, T, mzmlName(r, [...taken, ...out.files.map(f => f.name)]), rb);
      else if (r.missing.length) out.errs.push([T(lackKey(r), { name: r.name, count: r.found.length, found: agFoundText(r) }), r.name]);
      else if (!rb || rb.disabled || !rb.nativeSamples) out.errs.push([T("err.file.agilentNoEngine", { name: r.name }), r.name]);
      else {
        // the folder is read as it is: its files are the members; a run is one sample, an LC/MSD one has a sample for each signal
        const mem = Object.entries(r.files).map(([k, f]) => ({ name: r.name + "/" + relOf(k), blob: f }));
        try {
          const listed = async () => await rb.nativeSamples(mem); if (await NATIVO.cachedOne(rb, mem, ST.files || [], r.files.msd2 ? listed : undefined)) continue;      // the same .D again (same members, its copy and index stored): its sample stays the one of the list, no second row
          const s = (await listed()).samples, key = NATIVO.key(r.name), named = (/** @type {any} */ x) => mzmlName(s.length > 1 ? { name: x.name, root: r.root } : r, [...taken, ...out.files.map(f => f.name)]);
          (s.length ? s : [{ id: 1 }]).forEach((/** @type {any} */ x, /** @type {number} */ c) => out.files.push(NATIVO.sample(named(x), key, mem, c, x.id, false, s.length > 1 ? x.size : undefined)));
        } catch (e_) { const e = /** @type {Lanciato} */ (e_); const M = window.LETTORI_MOD, fam = M && e.json ? M.retriable(e.json.error || e.json.error_key) : ""; if (fam) { if (!NATIVO.cachedModulo(mem, ST.files || [])) out.files.push(M.stand(mzmlName(r, [...taken, ...out.files.map(f => f.name)]), mem, 0, fam)); } else out.errs.push([e.json ? I18N.err(e.json).message : e.message, r.name]); }   // a variant the engine refuses: the readers module tries it (shell.js moduloToMzml)
      }
      if (r.batchNames) for (const file of out.files.slice(first)) r.batchNames.push(file.name);
    }
    return [...out.files, ...out.errs.map(([msg, nm]) => CartCarica.failed(nm, msg))];
  }

  return { NEED, foreignMs: agForeignMs, BrukerD, BrukerFlex, locate, group, ...agBatch, groupMethods: agGroupMethods, held: agHeld, lackKey, mzmlName, toMzml };
})();
if (typeof module !== "undefined") module.exports = AgilentD;
