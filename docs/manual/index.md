# What mzLab does

mzLab is a free program for LC-MS data. It opens the files of triple-quadrupole instruments (Full Scan, product ion, MRM) and of high-resolution instruments (Orbitrap, Q-TOF), draws chromatograms, spectra and maps, integrates peaks and writes tables you can open in Excel. It runs in your browser, as a desktop app and from the command line. The same engine, written in Rust, does the calculation in all three.

Your files never leave your computer. The site sends them to no server: the browser reads them and computes everything locally.

![The Data view with an example Full Scan file: chromatogram, spectrum and the file list](img/data-overview.png)

## Three ways to run it

| | Where | Good for |
|---|---|---|
| Site | [mzcommons.github.io/mzlab](https://mzcommons.github.io/mzlab/) in Chrome, Edge, Firefox or Safari | Looking at data on any computer, with nothing to install |
| Desktop app | Mac, Windows, Linux | Large files, a native engine, working offline |
| `mzlab-cli` | Terminal, scripts, AI agents | Batches, reproducible runs, JSON output |

[Open mzLab](start/open.md) explains each one.

## Step by step

[The guides](guides/index.md) follow a whole job: [a first look at a run](guides/first-look.md), [finding a compound](guides/find-compound.md), [quantifying with MRM](guides/quantify-mrm.md), [high-resolution screening](guides/screening-hrms.md), [export and report](guides/export.md) and [the command line](guides/cli-run.md). [How mzLab is built](about/architecture.md) explains the engine behind the site, the app and the CLI.

## Everything it does

### Look at the data
- [Chromatograms](data/chromatograms.md): TIC and BPC of every file, overlaid or stacked, with smoothing, log scale and background correction.
- [Mass spectra](data/spectra.md): the spectrum of one scan or the average of a time range, MS1 and MS², overlay of files, background subtraction.
- [Extracted ions (XIC)](data/xic.md): the chromatogram of one m/z or of a formula with its adduct, in a unit window or in ppm.
- [MRM transitions](data/mrm.md): quantifier and qualifier traces of the MRM files.
- [Peak integration](data/integration.md): automatic and manual integration, S/N, calibration lines from the standards, tables exported to Excel (.xlsx).
- [Quality control of a series (QA/QC)](data/qaqc.md): RT, area and m/z error of a control ion in every file, sample/blank ratio. From the command line; the panel is not visible in the program yet.
- [RT-m/z map](data/map.md): every ion over time as an image, in 2D or 3D, with file subtraction and a feature table of the open files.
- [UV detector (DAD)](data/uv.md): total and single-wavelength traces, UV spectra, peak purity and the wavelength map.
- [Method and file details](data/method.md): acquisition method, scan header, scan list, instrument.

### High resolution
- [High-resolution files](hr/files.md): survey and fragmentation scans, ppm windows, large files read from disk.
- [Formulas and isotopes](hr/formulas.md): candidate elemental compositions for an m/z and simulated isotope patterns.
- [Spectral libraries](hr/libraries.md): search of every MS² of a file in MSP, MGF, JSON and MassBank libraries.
- [Series views](hr/series.md): feature table, blank subtraction, PCA, Kendrick mass defect, PFAS and the difference from the reference.
- [MS2 views](hr/ms2.md): MS² scans of one precursor, comparison of two MS² spectra, precursor tree and fragmentation graph.

### Tools
- [Search](tools/search.md) (Ctrl/⌘+K): a number, a formula, a command or a tool.
- [Calculator, adducts and losses](tools/calculator.md): from a formula to the m/z of its adducts, Δm between peaks.
- [Known contaminants](tools/contaminants.md): built-in lists and your own CSV suspect lists.
- [Periodic table](tools/periodic-table.md): exact masses and isotopic abundances.
- [Peptides](tools/peptide.md): masses, isotopes and fragments of a peptide with its modifications.
- [Peptide panels](tools/peptide-panel.md): peptides measured in SRM and PRM runs, against labelled standards.
- [Peptide search](tools/peptide-search.md): the peptides of a FASTA file in the MS2 spectra of a run, with error rates.
- [Glycopeptide search](tools/glycopeptide-search.md): N-glycopeptides, with the peptide, the composition and the site each judged on its own.
- [Proteins](tools/proteins.md): the proteins of several runs and how much of each there is in every one, without labels.
- [Peptides from DIA runs](tools/peptide-dia.md): the peptides of a spectral library or of a FASTA file in DIA and SWATH runs, with their areas.
- [Draw molecules](tools/draw.md): the Ketcher editor with formula and mass under each structure and Δm on each arrow.
- [Flow](start/workspace.md#flow): one table of signals from a series of files, or your own chain of steps.
- [Draw tools and side panel](tools/draw.md): [check and CIP](tools/draw-check.md), [substructure search](tools/draw-search.md), [cuts and mechanism](tools/draw-pieces.md), [reactivity](tools/draw-reactivity.md).

### Files
- [File formats](files/formats.md): mzML and other open formats, Thermo `.raw`, SCIEX `.wiff`, Agilent `.D`, Waters, Shimadzu and Bruker files.
- [Convert to mzML](files/convert.md): instrument files to indexed mzML, and an mzML validator.

### Command line and agents
- [mzlab-cli](cli/index.md): every function from a terminal, with `--json` output and stable exit codes.
- [Feature tables](cli/features.md): peak detection, alignment and gap filling over a series of files, written as CSV.
- [AI assistants (MCP)](cli/mcp.md): the same commands served to Claude Desktop and other assistants.

## How mzLab treats your results

mzLab shows the scores, mass errors and parameters behind each number and records every automatic choice it makes. A result with a low score stays in the list, with its score.

[Known limits](about/limits.md) says what has not been compared with other programs yet. If you publish results obtained with mzLab, please [cite it](about/cite.md).
