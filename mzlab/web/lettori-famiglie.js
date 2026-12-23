// @ts-strict
// The families of the readers modules (docs/agenti/readers-module.md): one .wasm per family in wasm-lettori/<family>/, loaded only when a file of the family arrives.
// `ext` = every extension the family reads (a test of crates/mzlab-lettori checks that the extensions of each reader are in its row), `membri` = names of the members of a dataset
// (lower case, a part of the path) that tell the family, `errori` = the keys of the engine's errors that send a sample to the module, `soloModulo` = the extensions only the module reads
// (the engine reads the others as they are): a file with one of these is taken by the module and is not refused as «cannot be opened». The errors a module raises itself reach the page
// as `{error_key, params}` and are shown through the catalogs (`err.file.netcdf4` for the family `andi`; `err.file.rawVersion` and `err.file.rawTruncated` for `thermo`).
// `sonda` = the module looks at every file of the family before the engine (its `probe` answers «variant» for the instruments and experiments the engine does not read).
/** @typedef {{ ext: string[], membri: string[], errori: string[], soloModulo: string[], sonda?: boolean }} Famiglia */
/** @type {Record<string, Famiglia>} */
const LETTORI_FAM = {
  aperti: { ext: [".mzml", ".mzml.gz"], membri: [], errori: ["err.file.numpress", "err.file.zstd"], soloModulo: [".mzml.gz"] },
  mzxml: { ext: [".mzxml", ".mzdata"], membri: [], errori: [], soloModulo: [".mzxml", ".mzdata"] },
  hdf5: { ext: [".mzmlb", ".mz5"], membri: [], errori: [], soloModulo: [".mzmlb", ".mz5"] },
  mzpeak: { ext: [".mzpeak"], membri: [], errori: [], soloModulo: [".mzpeak"] },
  // the ion-mobility runs of the PNNL instruments, one SQLite file each (docs/agenti/uimf.md)
  uimf: { ext: [".uimf"], membri: [], errori: [], soloModulo: [".uimf"] },
  andi: { ext: [".cdf", ".nc"], membri: [], errori: [], soloModulo: [".cdf", ".nc"] },
  thermo: { ext: [".raw", ".meth"], membri: [], errori: [], soloModulo: [".meth"] },
  // bruker before agilent: both are `.d` folders and `famigliaDi` takes the first family that matches, so the members `analysis.*` decide, never the extension
  bruker: { ext: [], membri: ["analysis.tdf", "analysis.tsf"], errori: [], soloModulo: [] },
  // the older Q-TOF and FT-ICR runs of the same maker: rare beside the timsTOF, a module of their own (docs/agenti/bruker-baf.md)
  brukerbaf: { ext: [], membri: ["analysis.baf"], errori: [], soloModulo: [] },
  // the ion traps of the same maker (docs/agenti/bruker-yep.md)
  brukeryep: { ext: [], membri: ["analysis.yep"], errori: [], soloModulo: [] },
  agilent: { ext: [".d"], membri: ["acqdata/", ".d/"], errori: ["err.file.agilent", "err.file.agilentNoPeaks"], soloModulo: [] },
  sciex: { ext: [".wiff", ".wiff.scan"], membri: [], errori: ["err.file.wiff", "err.file.wiffScanType"], soloModulo: [], sonda: true },
  waters: { ext: [".raw"], membri: ["_func001.dat"], errori: [], soloModulo: [] },
  shimadzu: { ext: [".qgd", ".lcd"], membri: [], errori: ["err.file.shimadzu"], soloModulo: [".qgd", ".lcd"] },
  // a sample of the Bruker flex series: a folder with any name, told by the parameters beside each `fid` (docs/agenti/bruker-flex.md)
  brukerflex: { ext: [], membri: ["/acqu"], errori: [], soloModulo: [] },
};
/** @type {any} */ (window).LETTORI_FAM = LETTORI_FAM;
export default LETTORI_FAM;
