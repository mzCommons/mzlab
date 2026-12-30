# Command reference

One page per command family, generated from the command table of `mzlab-cli`, so it matches the program you run. `mzlab-cli commands --json` prints the same table for scripts.

## Options of every command

| Flag | Type | Meaning |
|---|---|---|
| `--json` | bool | JSON on stdout |
| `--cache` | path | index cache (MZLAB_CACHE); not db normative |
| `--max-runtime` | string | limit: 90s, 20m |
| `--function` | string | Waters: 2=lock\|ms1\|ms2 |
| `--lock-mass` | string | off: measured m/z |
| `--help` | bool | usage |

## Exit codes

| Code | Meaning |
|---|---|
| 0 | ok |
| 1 | data error; partial output |
| 2 | usage |
| 3 | plan, schema or integrity |
| 4 | input missing or unreadable |
| 5 | selector not found |
| 6 | output write or external source failure |
| 7 | internal error (a bug) |
| 8 | input still being written |
| 9 | time limit |

## Families

| Family | Commands | What for |
|---|---|---|
| [`features`](ref-features.md) | 1 | The non-targeted feature table of a series of files. |
| [`table`](ref-table.md) | 18 | Work on feature tables. |
| [`quant`](ref-quant.md) | 9 | Target lists integrated over a series of files. |
| [`estimate`](ref-estimate.md) | 1 | Detection parameters estimated from the data. |
| [`study`](ref-study.md) | 3 | Several analyses of the same study joined by sample. |
| [`campaign`](ref-campaign.md) | 1 | Decisions saved for a measurement campaign. |
| [`file`](ref-file.md) | 21 | Open, describe, convert and check files. |
| [`raw`](ref-raw.md) | 13 | Questions about high-resolution raw data: masses, isotopes, windows. |
| [`sample`](ref-sample.md) | 13 | Sample names, roles, groups and designs. |
| [`trace`](ref-trace.md) | 7 | Chromatograms, extracted ion chromatograms and background traces. |
| [`dad`](ref-dad.md) | 7 | UV (diode array) data: spectra, traces and their link to the MS. |
| [`spectrum`](ref-spectrum.md) | 11 | Single spectra, their comparison and export. |
| [`lib`](ref-lib.md) | 5 | Spectral libraries: which packages to download for your files, and a lookup across installed libraries. |
| [`layout`](ref-layout.md) | 2 | A saved arrangement of the Data panels. |
| [`method`](ref-method.md) | 1 | An acquisition method against a data file. |
| [`peak`](ref-peak.md) | 10 | Peak detection, limits, areas and signal-to-noise. |
| [`msn`](ref-msn.md) | 11 | MSn fragmentation graphs, the MSn library and fragmentation rules. |
| [`ion`](ref-ion.md) | 11 | Masses, isotope patterns and formulas. |
| [`ms2`](ref-ms2.md) | 2 | Formulas of the peaks of an MS2 spectrum and the losses against a reference. |
| [`search`](ref-search.md) | 4 | What a typed text is compatible with, as the search box answers it. |
| [`mol`](ref-mol.md) | 22 | Structures: labels, checks, drawings and searches. |
| [`db`](ref-db.md) | 6 | Reference lists and in-silico candidates. |
| [`sirius`](ref-sirius.md) | 2 | Spectra handed to the SIRIUS that is open on this computer. |
| [`completions`](ref-completions.md) | 3 | Shell completion scripts. |
| [`commands`](ref-commands.md) | 1 | The list of every command, for people and for AI agents. |
| [`schema`](ref-schema.md) | 1 | The JSON Schema of every output document. |
| [`licenses`](ref-licenses.md) | 1 | The licenses of the libraries mzLab is built with. |
| [`report`](ref-report.md) | 1 | An anonymous error report to paste into a bug report; sends nothing. |
| [`mcp`](ref-mcp.md) | 1 | Serves the commands to AI assistants. |
| [`serve`](ref-serve.md) | 1 | The mzLab site on this computer, for a browser that cannot open it from a file. |
