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
  // every open format: they share the mzML reader and writer, so they are one module; with them the runs of MOBILion, TOFWERK and Elementar, on the HDF5 reader of mzMLb and mz5 (mobilion-mbi.md, tofwerk.md, iarc.md)
  aperti: { ext: [".mzml", ".mzml.gz", ".mzxml", ".mzxml.gz", ".mzdata", ".mzdata.xml", ".mzmlb", ".mz5", ".mbi", ".h5", ".iarc", ".imzml", ".ibd", ".mzpeak", ".cdf", ".nc"], membri: [], errori: ["err.file.numpress", "err.file.zstd"], soloModulo: [".mzml.gz", ".mzxml", ".mzxml.gz", ".mzdata", ".mzdata.xml", ".mzmlb", ".mz5", ".mbi", ".h5", ".iarc", ".imzml", ".ibd", ".mzpeak", ".cdf", ".nc"] },
  // with the runs of EZChrom Elite and of the ELEMENT instruments (element-dat.md): every reader of a `.dat` is in this module, which tells them by the content (traces.md); with the backups of Chromeleon, which hold the `.raw` of a mass spectrometer
  thermo: { ext: [".raw", ".meth", ".dat", ".asc", ".cmbx"], membri: [], errori: [], soloModulo: [".meth", ".dat", ".asc", ".cmbx"] },
  // bruker before agilent: both are `.d` folders and `famigliaDi` takes the first family that matches, so the members `analysis.*` decide, never the extension
  // every Bruker run in one module: timsTOF, the older Q-TOF and FT-ICR (docs/agenti/bruker-baf.md), the ion traps (bruker-yep.md) and a sample of the flex series, a folder with any name told by the parameters beside each `fid`, or a `.d` with its containers (bruker-flex.md);
  // with them the ion-mobility runs of the PNNL instruments, one file read with the same SQLite reader (uimf.md), and the spectra of the SCIEX TOF/TOFs, which the SCIEX module could only read with 49 kB more (sciex-t2d.md); the triple quadrupoles, some sold by Varian before, one `.xms` file (varian-xms.md), and the ion traps of Varian, one `.sms` file (varian-sms.md)
  bruker: { ext: [".uimf", ".t2d", ".xms", ".sms", ".unt", ".u2"], membri: ["analysis.tdf", "analysis.tsf", "analysis.baf", "analysis.yep", ".ms2spectrum.parquet", ".msframe.parquet", "/acqu", "storage.mcf_idx"], errori: [], soloModulo: [".uimf", ".t2d", ".xms", ".sms", ".unt", ".u2"] },
  // the small formats rarely met, together: the spectra written as labelled text, JCAMP-DX and the `.jpf` and `.jsp` of JEOL (jcamp.md), others (small-formats.md), the secondary ion mass spectrometers of IONTOF (iontof.md) and the instruments of rare.md; before agilent: the signal of an FT-ICR
  // (bruker-ftms.md) is in a `.d` folder. `ext` leaves out the `.dx`, which `agilent` reads whether it is of OpenLab or JCAMP-DX: the first family with the extension takes a file
  // an `.xml` is taken only when it says it is a SHRIMP run (`variante` in lettori-modulo.js)
  misc: { ext: [".peg", ".smp", ".uep", ".jpf", ".jsp", ".jdx", ".jcamp", ".spc", ".gaml", ".animl", ".mea", ".mea.gz", ".qmp", ".ffc", ".mzdb", ".run", ".trift", ".mgf", ".ms1", ".ms2", ".dta", ".pkl", ".xy", ".txt", ".itm", ".ita", ".itmx", ".itax", ".epos", ".pos", ".rhit", ".mcd", ".im", ".sac", ".datx", ".icp", ".op", ".bin", ".xml"], membri: ["/apexacquisition.method", "/integrated.index", "/data01.icp"], errori: [], soloModulo: [".peg", ".smp", ".uep", ".jpf", ".jsp", ".jdx", ".dx", ".jcamp", ".spc", ".gaml", ".animl", ".mea", ".mea.gz", ".qmp", ".ffc", ".mzdb", ".run", ".trift", ".mgf", ".ms1", ".ms2", ".dta", ".pkl", ".xy", ".txt", ".itm", ".ita", ".itmx", ".itax", ".epos", ".pos", ".rhit", ".mcd", ".im", ".sac", ".icp", ".datx", ".op", ".bin"] },
  // the runs of an LC without mass spectra that Empower, Clarity and UNICORN save (traces.md), and the traces of an isotope-ratio instrument (isodat.md); a `.raw` of TotalChrom gets the ending `.penx` from its first bytes (`openFormats`), because by its name it is a Thermo `.raw`
  traces: { ext: [".arw", ".prm", ".res", ".result", ".dxf", ".cf", ".did", ".caf", ".scn", ".penx"], membri: [], errori: [], soloModulo: [".arw", ".prm", ".res", ".result", ".dxf", ".cf", ".did", ".caf", ".scn", ".penx"] },
  agilent: { ext: [".d", ".ms", ".ch", ".uv", ".dx"], membri: ["acqdata/", ".d/", ".msscan.bin", ".mspeak.bin"], errori: ["err.file.agilent", "err.file.agilentNoPeaks"], soloModulo: [".ms", ".ch", ".uv", ".dx"] },
  sciex: { ext: [".wiff", ".wiff.scan"], membri: [], errori: ["err.file.wiff", "err.file.wiffScanType"], soloModulo: [], sonda: true },
  waters: { ext: [".raw"], membri: ["/_func0", "/_functns.inf"], errori: [], soloModulo: [] },
  shimadzu: { ext: [".qgd", ".lcd", ".gcd"], membri: [], errori: ["err.file.shimadzu"], soloModulo: [".qgd", ".lcd", ".gcd"] },
};
/** @type {any} */ (window).LETTORI_FAM = LETTORI_FAM;
export default LETTORI_FAM;
