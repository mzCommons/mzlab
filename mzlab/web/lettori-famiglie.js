// @ts-strict
// The families of the readers modules (docs/agenti/readers-module.md): one .wasm per family in wasm-lettori/<family>/, loaded only when a file of the family arrives.
// `ext` = every extension the family reads (a test of crates/mzlab-lettori checks that the extensions of each reader are in its row), `membri` = names of the members of a dataset
// (lower case, a part of the path) that tell the family, `errori` = the keys of the engine's errors that send a sample to the module, `soloModulo` = the extensions only the module reads
// (the engine reads the others as they are): a file with one of these is taken by the module and is not refused as «cannot be opened». The errors a module raises itself reach the page
// as `{error_key, params}` and are shown through the catalogs (`err.file.netcdf4` for a netCDF-4 file; `err.file.rawVersion` and `err.file.rawTruncated` for `thermo`).
// `sonda` = the module looks at every file of the family before the engine (its `probe` answers «variant» for the instruments and experiments the engine does not read).
/** @typedef {{ ext: string[], membri: string[], errori: string[], soloModulo: string[], sonda?: boolean }} Famiglia */
/** @type {Record<string, Famiglia>} */
const LETTORI_FAM = {
  // every open format: they share the mzML reader and writer, so they are one module; with them the runs of MOBILion and TOFWERK, on the HDF5 reader of mzMLb and mz5 (mobilion-mbi.md, tofwerk.md)
  aperti: { ext: [".mzml", ".mzml.gz", ".mzxml", ".mzdata", ".mzdata.xml", ".mzmlb", ".mz5", ".mbi", ".h5", ".imzml", ".ibd", ".mzpeak", ".cdf", ".nc"], membri: [], errori: ["err.file.numpress", "err.file.zstd"], soloModulo: [".mzml.gz", ".mzxml", ".mzdata", ".mzdata.xml", ".mzmlb", ".mz5", ".mbi", ".h5", ".imzml", ".ibd", ".mzpeak", ".cdf", ".nc"] },
  thermo: { ext: [".raw", ".meth"], membri: [], errori: [], soloModulo: [".meth"] },
  // bruker before agilent: both are `.d` folders and `famigliaDi` takes the first family that matches, so the members `analysis.*` decide, never the extension
  // every Bruker run in one module: timsTOF, the older Q-TOF and FT-ICR (docs/agenti/bruker-baf.md), the ion traps (bruker-yep.md) and a sample of the flex series, a folder with any name told by the parameters beside each `fid`, or a `.d` with its containers (bruker-flex.md);
  // with them the ion-mobility runs of the PNNL instruments, one file read with the same SQLite reader (uimf.md), and the spectra of the SCIEX TOF/TOFs, which the SCIEX module could only read with 49 kB more (sciex-t2d.md); the triple quadrupoles, some sold by Varian before, one `.xms` file (varian-xms.md)
  bruker: { ext: [".uimf", ".t2d", ".xms"], membri: ["analysis.tdf", "analysis.tsf", "analysis.baf", "analysis.yep", "/acqu", "storage.mcf_idx"], errori: [], soloModulo: [".uimf", ".t2d", ".xms"] },
  agilent: { ext: [".d", ".ms"], membri: ["acqdata/", ".d/"], errori: ["err.file.agilent", "err.file.agilentNoPeaks"], soloModulo: [".ms"] },
  sciex: { ext: [".wiff", ".wiff.scan"], membri: [], errori: ["err.file.wiff", "err.file.wiffScanType"], soloModulo: [], sonda: true },
  waters: { ext: [".raw"], membri: ["/_func0"], errori: [], soloModulo: [] },
  // the small formats rarely met, together: the spectra written as labelled text, JCAMP-DX and the `.jpf` of JEOL (jcamp.md), the secondary ion mass spectrometers of IONTOF (iontof.md), and the instruments of rare.md.
  // It comes last but one: a `.bin` inside a `.d` or a `.raw` folder is of the folder. An `.xml` is taken only when it says it is a SHRIMP run (`variante` in lettori-modulo.js)
  misc: { ext: [".jpf", ".jdx", ".dx", ".jcamp", ".itm", ".ita", ".itmx", ".itax", ".epos", ".pos", ".rhit", ".mcd", ".im", ".sac", ".op", ".bin", ".xml"], membri: ["/integrated.index"], errori: [], soloModulo: [".jpf", ".jdx", ".dx", ".jcamp", ".itm", ".ita", ".itmx", ".itax", ".epos", ".pos", ".mcd", ".im", ".sac", ".op", ".bin"] },
  shimadzu: { ext: [".qgd", ".lcd"], membri: [], errori: ["err.file.shimadzu"], soloModulo: [".qgd", ".lcd"] },
};
/** @type {any} */ (window).LETTORI_FAM = LETTORI_FAM;
export default LETTORI_FAM;
