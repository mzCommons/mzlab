# mzLab

mzLab is a free, open-source program for LC-MS and GC-MS data. It opens mzML files and the raw files of Thermo, SCIEX, Agilent, Waters, Shimadzu and Bruker instruments, with no vendor software. It runs in the browser, as a desktop app and from the command line. Your files stay on your computer.

**[Open mzLab](https://mzcommons.github.io/mzlab/)** · [Download](docs/users/download.md) · [Documentation](https://mzcommons.github.io/mzlab/docs/) · [Questions](docs/manual/start/questions.md) · [Discussions](https://github.com/mzCommons/mzlab/discussions)

![The Data view of mzLab: file list, total ion chromatogram and mass spectrum](docs/manual/img/data-overview.png)

## What it does

- **View**: chromatograms, spectra, MS², MRM transitions, UV traces and RT-*m/z* maps.
- **Quantify**: peak integration, calibration curves and tables for Excel.
- **Identify**: molecular formulas, isotope patterns and search in public or private spectral libraries.
- **Compare a series**: feature tables, blank subtraction and transformation products, in one workflow (Flow).
- **Draw**: molecules and pathways, with the formula and mass of each structure.
- **Automate**: `mzlab-cli` runs the same functions in scripts, and its [MCP server](docs/use-with-claude.md) makes them available to AI assistants.

Each result shows its parameters, scores and errors.

## Start

| Where | How |
|---|---|
| Browser | Open [mzcommons.github.io/mzlab](https://mzcommons.github.io/mzlab/) in Chrome, Edge, Firefox or Safari, on a computer or a tablet. After the first visit it also works offline. |
| Desktop app | [Download it](docs/users/download.md) for Windows, macOS or Linux. It opens large files faster. |
| Command line | [Download `mzlab-cli`](docs/users/download.md) and read [its guide](docs/manual/cli/index.md). |

Drop your files on the window, or choose "Try example files". The [first look at a run](docs/manual/guides/first-look.md) and the [MRM tutorial](docs/users/tutorial-mrm.md) go step by step.

## Files and checks

The [format list](docs/manual/files/formats.md) says what opens. The [reader coverage](docs/reader-coverage.md) says which instruments were tried and compared with an independent converter, and [what is validated](docs/users/validation.md) gives the check of each function. MRM areas, library searches and feature tables have not been compared with other programs on public data yet. Before you publish, compare a few values with your instrument software.

If mzLab cannot read your file, [offer it](docs/users/send-files.md). For a bug, open an [issue](https://github.com/mzCommons/mzlab/issues/new/choose).

## Cite

> Cristaudo, F. *mzLab: an open-source platform for mass spectrometry data analysis*. https://mzcommons.github.io/mzlab/. DOI: [10.5281/zenodo.24946752](https://doi.org/10.5281/zenodo.24946752)

This DOI always leads to the latest version. "Cite this repository" on GitHub gives APA and BibTeX.

## Develop

The engine is in Rust, compiled to WebAssembly for the browser. The interface is plain HTML and JavaScript. [CONTRIBUTING.md](.github/CONTRIBUTING.md) explains the folders, the tests and how to propose a change. The code is written with generative AI tools (Claude Code, Anthropic) under the direction of the author, and enters `main` only after the automated tests.

## License

[MIT](LICENSE). Third-party components keep their own licenses, listed in [THIRD-PARTY-LICENSES.md](docs/licenses/THIRD-PARTY-LICENSES.md). mzLab is research and teaching software, not a medical device, and is independent of every instrument maker: see the [legal notes](LEGAL.md).
