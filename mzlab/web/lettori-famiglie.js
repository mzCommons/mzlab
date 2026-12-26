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
  // every open format: they share the mzML reader and writer, so they are one module; with them the MOBILion runs, on the HDF5 reader of mzMLb and mz5 (mobilion-mbi.md)
  aperti: { ext: [".mzml", ".mzml.gz", ".mzxml", ".mzdata", ".mzdata.xml", ".mzmlb", ".mz5", ".mbi", ".imzml", ".ibd", ".mzpeak", ".cdf", ".nc"], membri: [], errori: ["err.file.numpress", "err.file.zstd"], soloModulo: [".mzml.gz", ".mzxml", ".mzdata", ".mzdata.xml", ".mzmlb", ".mz5", ".mbi", ".imzml", ".ibd", ".mzpeak", ".cdf", ".nc"] },
  // with the runs of EZChrom Elite: every reader of a `.dat` is in this module, which tells them by the content (traces.md)
  thermo: { ext: [".raw", ".meth", ".dat", ".asc"], membri: [], errori: [], soloModulo: [".meth", ".dat", ".asc"] },
  // bruker before agilent: both are `.d` folders and `famigliaDi` takes the first family that matches, so the members `analysis.*` decide, never the extension
  // every Bruker run in one module: timsTOF, the older Q-TOF and FT-ICR (docs/agenti/bruker-baf.md), the ion traps (bruker-yep.md) and a sample of the flex series, a folder with any name told by the parameters beside each `fid`, or a `.d` with its containers (bruker-flex.md);
  // with them the ion-mobility runs of the PNNL instruments, one file read with the same SQLite reader (uimf.md), and the spectra of the SCIEX TOF/TOFs, which the SCIEX module could only read with 49 kB more (sciex-t2d.md); the triple quadrupoles, some sold by Varian before, one `.xms` file (varian-xms.md)
  bruker: { ext: [".uimf", ".t2d", ".xms", ".unt", ".u2"], membri: ["analysis.tdf", "analysis.tsf", "analysis.baf", "analysis.yep", "/acqu", "storage.mcf_idx"], errori: [], soloModulo: [".uimf", ".t2d", ".xms", ".unt", ".u2"] },
  agilent: { ext: [".d", ".ms", ".ch", ".uv", ".dx"], membri: ["acqdata/", ".d/"], errori: ["err.file.agilent", "err.file.agilentNoPeaks"], soloModulo: [".ms", ".ch", ".uv", ".dx"] },
  sciex: { ext: [".wiff", ".wiff.scan"], membri: [], errori: ["err.file.wiff", "err.file.wiffScanType"], soloModulo: [], sonda: true },
  waters: { ext: [".raw"], membri: ["/_func"], errori: [], soloModulo: [] },
  // the small formats rarely met, together (after `agilent`, which reads a `.dx` of OpenLab and of JCAMP-DX): the spectra written as labelled text, JCAMP-DX and the `.jpf` of JEOL (jcamp.md), and the traces Empower, Chromeleon, Clarity and UNICORN save (traces.md)
  misc: { ext: [".jpf", ".jdx", ".dx", ".jcamp", ".arw", ".cmbx", ".prm", ".res", ".result"], membri: [], errori: [], soloModulo: [".jpf", ".jdx", ".dx", ".jcamp", ".arw", ".cmbx", ".prm", ".res", ".result"] },
  shimadzu: { ext: [".qgd", ".lcd", ".gcd"], membri: [], errori: ["err.file.shimadzu"], soloModulo: [".qgd", ".lcd", ".gcd"] },
};
/** @type {any} */ (window).LETTORI_FAM = LETTORI_FAM;
export default LETTORI_FAM;
