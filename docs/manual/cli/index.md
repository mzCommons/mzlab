# mzlab-cli

`mzlab-cli` runs every function of mzLab from a terminal, with the same engine and the same results as the site and the app. People, scripts and AI agents use the same commands.

Download it from the [latest release](https://github.com/mzCommons/mzlab/releases/latest) (`mzlab-cli-<system>`). The desktop app carries the same program: `mzlab cli <command>` runs it with no window.

## The contract

- `--json` prints a JSON document with stable keys; each kind of document names its schema (`trace/1`, `spectrum/1`, `mzml-validation/1` and so on).
- Data go to stdout; progress and errors go to stderr.
- Exit codes are distinct and documented (table below).
- `--dry-run` or a check mode exists where a command would write something.
- `mzlab-cli commands --json` lists the commands. `commands file info --json` adds the flags, their types and an example for one of them, and `commands --find "WORDS"` finds the one for a task.
- `--cache DIR` keeps the indexes of large files between runs. The folder holds up to 4 GB: the indexes used longest ago are removed first. `MZLAB_CACHE_MAX_GB` changes the limit (0 removes it).

## Exit codes

| Code | Meaning |
|---|---|
| 0 | ok |
| 1 | data error; partial output |
| 2 | usage |
| 3 | plan, schema or integrity |
| 4 | input missing or unreadable |
| 5 | selector not found (sample, scan, id) |
| 6 | output write or external source failure |
| 7 | internal error (a bug: please report it) |
| 8 | input still being written |
| 9 | time limit |

## Command families

| Family | Examples | What for |
|---|---|---|
| `file` | `info`, `convert`, `mzpeak`, `validate`, `channels`, `method` | open, describe, convert and check files |
| `trace` | `chrom`, `xic`, `background` | chromatograms, XICs, background removal |
| `spectrum` | `get`, `list`, `compare`, `export` | spectra and their comparison |
| `peak` | `auto`, `auto-lr`, `area`, `noise`, `table` | integration and S/N |
| `features` | | feature tables over a series of files |
| `table` | `compare`, `kinetics` | work on feature tables |
| `quant` | `targets`, `ion-ratio`, `semi`, `carryover` | target lists, quantifier/qualifier ratios, semi-quantitative estimates, carry-over in the blanks |
| `flow` | `auto`, `batch`, `run`, `save`, `recipe` | multi-step plans; `flow auto FILE...` builds and runs one from the files |
| `ion` | `mz`, `pattern`, `formula`, `match`, `elements` | masses, isotope patterns, formulas |
| `msn` | `graph`, `lib search`, `rules` | MSn trees and libraries |
| `lib` | `default`, `find`, `manifest` | the spectral libraries on this computer |
| `method` | `check` | compare a method with a data file |
| `mol` | `check`, `label`, `draw`, `search` | structures |
| `sample` | `list`, `table`, `import` | sample names, roles and groups |
| `serve` | | serve an unzipped copy of the site to the browser of this computer only |
| `mcp` | | serve the commands to AI assistants |

Every command has `--help` with its flags, its output and its exit codes. The [command reference](reference.md) has one page per family. `flow` is not in it yet: use its `--help`.

## Examples

```
mzlab-cli file info run.mzML --json
mzlab-cli trace xic run.mzML --mz 301.1410 --ppm 5 --format csv > xic.csv
mzlab-cli ion pattern C15H10O5 "[M+H]+"
mzlab-cli file validate converted.mzML
```

The m/z and formula above are invented for the example.

## Citation

`mzlab-cli --version` and `--help` print the citation of mzLab. Please [cite it](../about/cite.md) when you use it in a publication.
