# File formats

| Format | Files | How it opens |
|---|---|---|
| mzML | `.mzML`, `.mzML.gz` (also with MS-Numpress compression) | directly |
| Other open formats | `.mzXML`, `.mzData`, netCDF `.cdf`, mzMLb, mz5, mzPeak | directly |
| Thermo | `.raw` | directly, in the site and in the app |
| SCIEX | `.wiff` with its `.wiff.scan` | directly; drop both files. Old QSTAR files are a single `.wiff`: drop it alone |
| Agilent | `.D` folders (LC/MS, QqQ MRM, Q-TOF, 6560 ion mobility, and ChemStation GC/MS through `DATA.MS`) | directly; drop the folder |
| Waters | `.raw` folders | reader module, fetched when needed |
| Shimadzu | `.qgd`, `.lcd` | reader module, fetched when needed |
| Bruker | `.d` folders (timsTOF, TSF, `analysis.baf` of micrOTOF, maXis, impact, compact, apex and solariX, and `analysis.yep` of the esquire, HCT and amaZon ion traps) | reader module, fetched when needed |
| Bruker flex (MALDI) | the folder of a sample, with one folder for each spot (`fid` and `acqus`) | reader module, fetched when needed |
| UIMF | `.uimf` files of the ion mobility instruments of PNNL | reader module, fetched when needed |
| Archives | `.zip` with files of the formats above | unpacked by the site; for the command line, unpack them first |

mzLab does not read SCIEX `.wiff2`, Shimadzu `.lcdx`, or LECO `.peg` and `.smp`. Export those to mzML with the instrument software.

All readers are written in Rust for mzLab. They run in the browser and in the desktop app with the same code.

UV spectra (diode array) are read from SCIEX, Thermo, Waters, Shimadzu and mzML files, not yet from Agilent `.D` folders: see [UV detector](../data/uv.md).

## What has been checked

Reading a file is not yet proof that every number is right. The project keeps a public table of every instrument and acquisition tried on public files, and of which ones were compared with an independent converter: [reader coverage](https://github.com/mzCommons/mzlab/blob/main/docs/reader-coverage.md). Many files have been opened but not yet compared. Check your own results against the instrument software.

## Methods

The SCIEX `.dam`, Waters MassLynx `.EXP` and Shimadzu `.lcm` (triple quadrupole) methods can be loaded next to the data: their settings are shown and compared with what the file holds. See [Method and file details](../data/method.md).

Thermo `.meth` methods and `.sld` sequences open too. An Agilent `.m` method folder loads with "Load a .m folder" in the Method window; from the command line, `mzlab-cli method check METHOD.m FILE` compares it with a data file.

## Writing

mzLab writes mzML (indexed), Excel tables (.xlsx), CSV, figures (PNG, SVG, PDF) and its own `.mzfeat` feature tables. See [Convert to mzML](convert.md).
