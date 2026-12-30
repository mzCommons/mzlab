# Common questions

Short answers to the questions people ask before they open mzLab, each with the page that gives the detail. mzLab is free and open source (MIT license). It runs in the browser, as a desktop app and from the command line, and your files stay on your computer.

## How do I open a Thermo `.raw` file without Xcalibur?

Open [mzcommons.github.io/mzlab](https://mzcommons.github.io/mzlab/) in Chrome, Edge, Firefox or Safari on a computer or tablet and drag the `.raw` file onto the window. mzLab reads the file itself, so no Thermo software or library is needed. The same reader is in the desktop app and in `mzlab-cli` (`mzlab-cli file info run.raw --json`).

Which Thermo instruments were tried, and how each result compares with a converter's output: [reader coverage](https://github.com/mzCommons/mzlab/blob/main/docs/reader-coverage.md).

## How do I read a SCIEX `.wiff` file without Analyst?

Put the `.wiff` and its `.wiff.scan` file in the same folder and drag both onto the window. mzLab reads the file itself, so no SCIEX software is needed. If the `.wiff.scan` is lost, choose **Open without it**: you see the total trace and the detector traces, without spectra.

A very large SWATH run saved as profile is read as centroids, because an index of every profile point would fill the disk. The row of the file says it. **Download mzML** and `file convert` still write the profile.

Not every SCIEX file opens. The [reader coverage](https://github.com/mzCommons/mzlab/blob/main/docs/reader-coverage.md) table lists every public SCIEX file that was tried with its outcome, including the `.wiff2` files and several `.wiff` deposits that mzLab refuses. Check the Outcome column for your instrument first.

## Can it open GC-MS files?

Yes. An Agilent ChemStation GC/MS `.D` folder opens through its `DATA.MS` file, and Shimadzu GCMS `.qgd` files open through the Shimadzu reader. `DATA.MS` stores each m/z in steps of 0.05, so the masses are coarser than in the calibrated files of newer MassHunter folders. "Try example files" includes a GC-EI run, and the libraries window offers a GC-EI library. See [File formats](../files/formats.md) and [Spectral libraries](../hr/libraries.md).

## How do I convert vendor files to mzML?

Load the files and use "Save converted mzML", or from the command line:

```
mzlab-cli file convert run.raw --out converted
```

`--out` is the folder that receives the mzML files.

The site, the app and the command line write the same bytes, and every mzML is indexed. See [Convert to mzML](../files/convert.md).

## Is there free software for MRM quantitation?

mzLab integrates MRM peaks, builds calibration curves and writes a reproducible report. It shows the scores, errors and parameters behind each result. Step by step: [Quantify with MRM](../guides/quantify-mrm.md).

## How do I search MS² spectra in a spectral library?

Open "Libraries ▸ Spectral libraries" in the toolbar. You can download the libraries mzLab builds from free public sources or load your own MSP, MGF, JSON or MassBank files. Each result has its similarity scores and the number of matched peaks. See [Spectral libraries](../hr/libraries.md).

## Can an AI assistant use mzLab?

Yes. `mzlab-cli mcp` serves the mzLab commands as MCP tools for Claude Desktop and other assistants. It opens no network connection and writes only inside the folder you give it. See [AI assistants (MCP)](../cli/mcp.md).

## Can I view LC-MS data in a web browser without uploading it?

Yes. The calculation runs inside the browser, the page sends your files to no server, and it collects no visitor data. GitHub, which hosts the site, keeps its own request logs. Details: [Privacy](../about/privacy.md). The first visit downloads about 18 MB in all, most of it in the background; after that it also works offline.

## Which other programs do something similar?

A table with a link to each project: [similar projects](https://github.com/mzCommons/mzlab/blob/main/docs/similar-projects.md).

## How do I cite mzLab?

Concept DOI (all versions): [10.5281/zenodo.24946752](https://doi.org/10.5281/zenodo.24946752). The full reference: [How to cite](../about/cite.md).
