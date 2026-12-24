# mzLab

mzLab is free, open-source software (MIT license) for mass spectrometry data, made for research and teaching. It opens mzML files and the raw LC-MS and GC-MS files of Thermo, SCIEX, Agilent, Waters, Shimadzu and Bruker instruments without any vendor software or library. One engine, written in Rust, does all the calculation on your computer, and your files never leave it. The same engine runs in the web browser (WebAssembly, nothing to install), in a desktop app for macOS, Windows and Linux, and in the command-line tool `mzlab-cli`. Scripts call `mzlab-cli` directly, and AI assistants reach the same commands through its MCP server.

You can integrate MRM peaks and build calibration curves on triple-quadrupole data, screen high-resolution data without a target list, and search MS² spectra in free public spectral libraries, which mzLab filters and repacks, or in your own. The Ketcher editor built into mzLab draws molecules and transformation pathways, with the formula and mass under each structure and the Δm above each arrow. Each result shows its parameters, scores and errors, and each automatic choice is logged, so you can check it and decide.

Open it: <https://mzcommons.github.io/mzlab/> · Website: <https://mzcommons.github.io/mzlab/about/> · Download: [`DOWNLOAD.md`](DOWNLOAD.md) · Common questions: [`docs/manual/start/questions.md`](docs/manual/start/questions.md) · Cite: [10.5281/zenodo.24946752](https://doi.org/10.5281/zenodo.24946752)

What was tried for each file format, and what was compared with an independent converter, is in [`docs/reader-coverage.md`](docs/reader-coverage.md).

## Use

Open https://mzcommons.github.io/mzlab/ in a recent browser (Chrome, Edge, Firefox, Safari) on a computer or tablet. Nothing to install: the calculation runs inside the browser. The first visit downloads about 18 MB in all, most of it in the background while you work; after that it also works without internet. The reader modules for Waters, Shimadzu and Bruker files are downloaded the first time you open such a file, then kept for offline use. The site can be installed as an app (Chrome/Edge: "Install" in the address bar; Safari: Add to Dock or to the Home screen).

- For a first installation, choose the [latest stable release](https://github.com/mzCommons/mzlab/releases/latest). [Find the desktop app or CLI for your computer](DOWNLOAD.md), then [verify the file and open the app](DOWNLOAD.md#check-the-download-optional).
- Testing changes from `main`? The [preview builds](DOWNLOAD.md#preview-builds) use a separate download page and change between releases.
- Your files never leave your computer: the page sends them to no server and collects no visitor data (GitHub, which hosts the site, keeps its own request logs: [`docs/users/privacy.md`](docs/users/privacy.md)). Session, drawings and progress stay in the browser's storage and are restored when you reopen the page (same computer, same browser).
- Drag the `.mzML` files (and, if you like, the method `.dam`) onto any part of the window, or use "Load more files"; check times and types in the file table. With no files: "Try example files".
- Thermo `.raw`, SCIEX `.wiff` (with its `.wiff.scan`) and Agilent `.D` folders also open directly, in the site and in the desktop app. Waters (`.raw` folders), Shimadzu (`.qgd`/`.lcd`) and Bruker (`.d` folders: timsTOF, TSF, BAF; MALDI samples of the flex series) files are read by dedicated native Rust reader modules (`crates/mzlab-lettori/`), fetched on demand in the browser or built into the desktop app. [`docs/reader-coverage.md`](docs/reader-coverage.md) lists the instruments and acquisitions tried on public files, and which ones were compared with an independent converter. Most have been opened but not compared yet: if yours is one of them, compare a few m/z and areas with the instrument software. [`docs/users/validation.md`](docs/users/validation.md) lists how each function was checked.
- AI agents and scripts: every function is also in the command line, `mzlab-cli` (`--json` output, stable exit codes). `mzlab-cli mcp` serves the same commands as MCP tools for Claude Desktop and other assistants without a shell ([`docs/agenti/mcp.md`](docs/agenti/mcp.md)); no app is needed: [use mzLab from Claude in 5 minutes](docs/use-with-claude.md). Multi-step plans (Flow) run from the command line with `mzlab-cli flow`, and in the Flow view of the site and the app.
- New to MRM quantification? A [15-minute tutorial](docs/users/tutorial-mrm.md) walks through it on the example files, in the browser and from the command line.
- Work in a QTRAP lab? A [30-minute trial](docs/users/trial.md) and a report form help us find what does not work yet.
- Questions and ideas: [GitHub Discussions](https://github.com/mzCommons/mzlab/discussions). A file mzLab cannot read: [offer it](docs/users/send-files.md) so the next version can. Bugs: [issues](https://github.com/mzCommons/mzlab/issues/new/choose).
- Data, Flow and Drawing need a computer or a tablet: they are not supported on smartphones. The interface is English only.

## The tabs

- Data: chromatograms (TIC, BPC, XIC, MRM), spectra, RT×m/z map, separate Full Scan / MS2 / MRM tabs, high-resolution files (Orbitrap, Q-TOF) and DDA; peak integration with a table exportable to Excel (.xlsx), calibration lines from the standards, background correction, m/z calculator, periodic table, adducts, neutral losses, comparison of MS2 with spectral libraries.
- Flow: chains of steps that run on your files, such as building a feature table or looking for transformation products, with ready-made templates.
- Drawing: Ketcher chemical editor for molecules, fragments and transformation pathways, with formula and mass under each structure and Δm above each arrow; the visible tools are chosen in "Editor tools"; export to PNG, JPEG, SVG, MOL, SDF and .ket.
- The "i" at the top opens the information.

## Development

Everything needed by whoever modifies the program (rules, architecture, tests, decisions taken) is in [`AGENTS.md`](AGENTS.md) (core) and in [`docs/agenti/`](docs/agenti/) (one file per area). Using the static site or running the tests needs no compilation (classic JavaScript and ES modules, Python for the test suite). The Rust engine (`crates/`) is compiled to WebAssembly for the web and to a native binary for the desktop version and the parity tests. Before a pull request, `python3 tools/pre_pr.py` runs the fast checks; `python3 tools/verifica.py` runs all of them (JS syntax, pytest, browser tests with Playwright); the site is built with `python3 tools/build_site.py` and is published automatically on every push to `main`.

Repository layout:

| Folder | What it holds |
|---|---|
| `crates/` | The Rust engine: core, file readers, CLI, desktop app, WebAssembly builds |
| `mzlab/` | The web interface (plain HTML and JavaScript in `mzlab/web/`) and the Python reference used only by tests |
| `TP_Mine/`, `flow/` | Web modules for transformation products and for multi-step plans (Flow) |
| `data/regulatory/` | Regulatory substance lists with their sources |
| `mzlab/proxy/` | Cloudflare Worker of the optional AI assistant demo |
| `tests/`, `tests_e2e/`, `fuzz/` | Python tests, browser tests (Playwright), fuzz targets |
| `tools/`, `docs/`, `vendor/` | Development tools, documentation, vendored third-party code |

## Use of artificial intelligence

The code, the tests and the technical documentation are developed with the assistance of generative AI tools (Claude Code, Anthropic), directed by the author; commits written with that assistance list it as co-author. What enters `main` is decided by the maintainer, and only after the mandatory automated tests. The program has an optional assistant (`crates/mzlab-llm`). It is off by default and sends a request only after you turn it on in Settings and give consent. All the calculation happens in the browser (or in the desktop app) with the rules written in the code.

## Licenses and credits

The code is under the MIT license (`LICENSE`). Third-party material, each with its own license (texts in [`THIRD-PARTY-LICENSES.md`](THIRD-PARTY-LICENSES.md), also copied into the site):

- Ketcher 3.18.0 (EPAM Systems), Apache-2.0: `mzlab/web/vendor/ketcher/`, https://github.com/epam/ketcher
- OpenChemLib JS 9.25.1 (Zakodium / Actelion), BSD-3-Clause: `mzlab/web/vendor/openchemlib.js`, https://github.com/cheminfo/openchemlib-js
- Example files (`mzlab/web/esempi/`): laboratory example files of the project, CC0 1.0; the GC example `GC-EI.mzML` is a cut of Zenodo record 10.5281/zenodo.8312045, CC BY 4.0 (see `THIRD-PARTY-LICENSES.md`). The HRMS pair are cuts of the author's own series (full series: Zenodo 10.5281/zenodo.22798554).
- Element masses and abundances (`mzlab/web/elements.js`, a data table generated by `tools/generate_elements.py`; the calculations are done by the Rust engine): masses from OpenChemLib, atomic weights from Ketcher, IUPAC abundances.

## How to cite

Tool and AI-agent users: `mzlab-cli --version` and `--help` print the same citation reminder.

If you use mzLab in a publication or a report, cite the software with the data of [`CITATION.cff`](CITATION.cff) (GitHub's "Cite this repository" button formats it):

> Cristaudo, F. *mzLab: an open-source platform for mass spectrometry data analysis*. https://mzcommons.github.io/mzlab/ (code: https://github.com/mzCommons/mzlab, MIT license). DOI: [10.5281/zenodo.24946752](https://doi.org/10.5281/zenodo.24946752) (concept DOI: it always points to the latest version; Zenodo lists the DOI of each version).

## Known limits

- MRM areas, library searches and feature tables have not been compared with other programs on public data yet ([what is validated](docs/users/validation.md)). Before you publish, compare a few values with your instrument software.
- At unit resolution, different compounds can have the same m/z. Confirm a name with a standard.
- Tested thoroughly with Chromium; Firefox and Safari only with the essential automated tests.

## Intended use, warranty and trademarks

mzLab is research and teaching software, provided as is without warranty (MIT license); it is not a medical device and not meant for diagnostic or clinical decisions. It is independent and not affiliated with or endorsed by any instrument maker or software company; product and company names are trademarks of their owners, used only to say which files and programs mzLab works with. Readers contain no vendor code or library. Details: [`LEGAL.md`](LEGAL.md).
