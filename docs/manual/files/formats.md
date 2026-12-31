# File formats

| Format | Files | How it opens |
|---|---|---|
| mzML | `.mzML`, `.mzML.gz` (also with MS-Numpress compression) | directly |
| Mass spectrometry images | `.imzML` with its `.ibd` | choose or drop the two files together: one spectrum for each pixel |
| Other open formats | `.mzXML`, `.mzData` (also named `.mzdata.xml`), netCDF `.cdf`, mzMLb, mz5, mzPeak | directly |
| Spectra as labelled text | `.jpf` and `.jsp` of JEOL MassCenter, JCAMP-DX `.jdx` and `.dx` with mass spectra, libraries included | directly |
| GRAMS | `.spc` with mass spectra, a chromatogram or a diode array | directly |
| GAML and AnIML | `.gaml`, `.animl` with mass spectra, chromatograms or a diode array | directly |
| mzDB | `.mzdb` | directly |
| Text spectra | `.mgf`, `.ms1`, `.ms2`, `.dta`, `.pkl`, two-column `.xy` or `.txt` | Open files directly, not folders. ZIP without a recognized run accepts MGF, MS1, MS2 and PKL. Separate DTA spectra with `=== "sample.dta" ===`, not blank lines. |
| G.A.S. GC-IMS | `.mea`, `.mea.gz` of the FlavourSpec: chromatograms only, since the instrument measures no mass | directly |
| Shimadzu Axima (MALDI) | the `.run`, `.raw` and `.cal` of a spectrum | open the three files together, or their folder |
| Thermo | `.raw` | directly, in the site and in the app |
| Thermo isotope-ratio instruments | `.dxf`, `.cf`, `.did`, `.caf` and `.scn` files of Isodat: one trace for each collector, with the peak table and the delta values of Isodat in the Method view | reader module, fetched when needed |
| Thermo ELEMENT ICP-MS | `.dat` files: one trace for each mass and detector | reader module, fetched when needed |
| PerkinElmer TotalChrom | `.raw` of a gas chromatograph (FID, TCD): the chromatogram | directly |
| SCIEX | `.wiff` with its `.wiff.scan` | directly; drop both files. Old QSTAR files are a single `.wiff`: drop it alone. A `.wiff` whose `.wiff.scan` is lost opens with its total trace and the detector traces, without spectra |
| SCIEX TOF/TOF | `.t2d` spectra of the 4700, 4800 and 5800 (MALDI) | reader module, fetched when needed |
| Agilent | `.D` folders (LC/MS, QqQ MRM, Q-TOF, 6560 ion mobility, ICP-MS, and ChemStation GC/MS through `DATA.MS`) | directly; drop the folder. For ICP-MS, drop the whole `.b` batch to use the run order in `BatchLog.csv`. |
| Waters | `.raw` folders | reader module, fetched when needed |
| Waters UNIFI and waters_connect | `.uep` packages exported with the raw data. Every injection of the package opens as its own run, with the lock mass correction already applied. Runs with ion mobility drift times are not read yet | reader module, fetched when needed |
| Shimadzu | `.qgd`, `.lcd`, `.gcd` | reader module, fetched when needed |
| Bruker | `.d` folders (timsTOF, TSF, `analysis.baf` of micrOTOF, maXis, impact, compact, apex and solariX, `ser` or `fid` of an FT-ICR without `analysis.baf`, `.mcf` files of an FT-ICR image, `analysis.yep` of the esquire, HCT and amaZon ion traps), and the miniTDF folders ProteoScape exports (`.parquet` tables with their `.bin` files) | reader module, fetched when needed |
| Bruker flex (MALDI) | the folder of a sample, with one folder for each spot (`fid` and `acqus`), or the `.d` folder of a flexImaging run (`.mcf` files) | reader module, fetched when needed |
| LECO Pegasus (GC and GCxGC time-of-flight) | `.peg` and `.smp` files of ChromaTOF. Older files hold integer masses, newer ones (ChromaTOF 5) hold profiles, which mzLab opens as peaks | reader module, fetched when needed |
| Bruker and Varian triple quadrupoles | `.xms` files of MS Workstation, tried with EVOQ instruments, also inside their `.d` folder | reader module, fetched when needed |
| Varian GC ion traps | `.sms` files of MS Workstation, full scan runs; MS/MS runs open without their precursor | reader module, fetched when needed |
| UIMF | `.uimf` files of the ion mobility instruments of PNNL | reader module, fetched when needed |
| MOBILion | `.mbi` files of the SLIM ion mobility instruments | reader module, fetched when needed |
| TOFWERK | `.h5` files written by TofDaq (icpTOF, PTR-TOF and other TOF instruments) | reader module, fetched when needed |
| Elementar and Isoprime isotope-ratio instruments | `.iarc` files of ionOS and IonVantage: each sample of the sequence with one trace for each collector. The delta values of the program are in the Method view | reader module, fetched when needed |
| IONTOF (TOF.SIMS and Orbitrap SIMS) | `.itm`, `.ita`, `.itmx` and `.itax` files of SurfaceLab | reader module, fetched when needed |
| Atom probes | `.epos`, `.pos` and `.RHIT` files | reader module, fetched when needed |
| ULVAC-PHI TRIFT | `.raw` of WinCadence, version 3.0 (TOF-SIMS): a spectrum for each pass over the surface | reader module, fetched when needed |
| MIBIscope | `.bin` files | reader module, fetched when needed |
| Hyperion and other imaging mass cytometers | `.mcd` files | reader module, fetched when needed |
| CAMECA NanoSIMS | `.im` images: one spectrum for each plane | reader module, fetched when needed |
| First JEOL AccuTOF (FastFlight digitizer) | `MsData.FFC` with `MsData.FFT`: open the two together, or their folder. The run has no mass calibration: without one mzLab reads only the total and base peak traces. Write `MsData.mzcal` beside them, with one line `channel m/z` for each of two or more known peaks. The Method view lists the channels of the strongest peaks. | reader module, fetched when needed |
| Pfeiffer Quadera | Open one `.qmp` for a trace per channel on its own clock. Ambiguous labels use channel IDs. Check truncated traces against the original export. | reader module, fetched when needed |
| Agilent ICP-MS ChemStation (7500 and older) | `.icp`, alone or in its `.d` folder: a trace for each mass in counts per second, or the spectra of a scan | reader module, fetched when needed |
| Hiden MASsoft | the `.dat`, `.scn`, `.exp` and `.env` of a run: a trace for each mass or gauge, a spectrum for each mass sweep | open the files together, or their folder |
| Pfeiffer Quadstar | `.sac` scans | reader module, fetched when needed |
| Advion expression CMS | `.datx`, also cut short: every whole scan as a profile, with polarity, source and tune settings | reader module, fetched when needed |
| SHRIMP | `.op` files, and the `.xml` runs of the newer program: traces only | reader module, fetched when needed |
| Nu Instruments ICP-TOF | the folder of a run, with `run.info`, `integrated.index` and `.integ` files | reader module, fetched when needed |
| Chromatography without mass spectra | `.gcd` and `.lcd` (Shimadzu), `.ch` and `.uv` files or their `.D` folder (Agilent ChemStation), `.dx` (Agilent OpenLab CDS 2, with its mass spectra when the `.MSScan.bin` and `.MSPeak.bin` files are beside it), `.unt` and `.u2` (Bruker HyStar), `.arw` (text of Waters Empower), `.cmbx` (Chromeleon backup, one sample for each injection, with its mass spectra when the backup holds the Thermo `.raw`), `.prm` (DataApex Clarity), `.dat` and its text `.dat.asc` (EZChrom Elite), `.res` and the exported `.zip` (UNICORN of the ÄKTA systems) | the traces of the detectors and, where the file has them, the UV spectra |
| Archives | `.zip` with files of the formats above | unpacked by the site; for the command line, unpack them first |

mzLab does not read SCIEX `.wiff2` or Shimadzu `.lcdx`. Export those to mzML with the instrument software. A `.HITS` of an atom probe holds no masses: save the run as `.RHIT` or `.epos`. A Thermo Qtegra `.imexp` is encrypted: export the LabBook as CSV from Qtegra.

A Bruker, Agilent or Waters folder that lost its `.d` or `.raw` when it was renamed opens as well: mzLab knows it by the files inside. When the folder also holds a converted copy of the run (an exported `.mzXML`, for example) or a file of another program (an `.mgf`, an `.h5`), mzLab reads the run, not that file.

All readers are written in Rust for mzLab. They run in the browser and in the desktop app with the same code.

UV spectra (diode array) are read from SCIEX, Thermo, Waters, Shimadzu, Agilent ChemStation, Bruker HyStar, Empower text and mzML files, not yet from Agilent MassHunter folders: see [UV detector](../data/uv.md).

A run with no mass spectra, only the traces of a detector such as UV or FID, opens on the chromatogram of that detector. It can be opened together with runs of a mass spectrometer.

## What has been checked

The [reader coverage](https://github.com/mzCommons/mzlab/blob/main/docs/reader-coverage.md) table lists every instrument and acquisition tried on public files, and which ones were compared with an independent converter. If yours was opened but not compared, check a few m/z and areas against the instrument software.

## Methods

The SCIEX `.dam`, Waters MassLynx `.EXP` and Shimadzu `.lcm` (triple quadrupole) methods can be loaded next to the data: their settings are shown and compared with what the file holds. See [Method and file details](../data/method.md).

Thermo `.meth` methods and `.sld` sequences open too. An Agilent `.m` method folder loads with "Load a .m folder" in the Method window; from the command line, `mzlab-cli method check METHOD.m FILE` compares it with a data file.

## Writing

mzLab writes mzML (indexed), Excel tables (.xlsx), CSV, figures (PNG, SVG, PowerPoint) and its own `.mzfeat` feature tables. See [Convert to mzML](convert.md).
