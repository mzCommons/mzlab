# `file`: command reference

Open, describe, convert and check files.

Generated from `mzlab-cli commands --json file`. Every command also has `--json` and `--help`; the [overview](reference.md) lists the families.

## `file list`

Folder contents.

```
mzlab-cli file list DIR [--out PATH]
```

| Argument | Kind | Required |
|---|---|---|
| `DIR` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--out` | path | output |

Output: Text, schema `folder/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable), 6 (output write or external source failure).

See also: [`file inventory`](#file-inventory), [`file info`](#file-info), `sample list`.

## `file info`

Samples, channels.

```
mzlab-cli file info FILE... [--sample LIST] [--out PATH]
```

| Argument | Kind | Required |
|---|---|---|
| `FILE...` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--sample` | list | ids: 1,3 or 2-4 |
| `--out` | path | output |

Output: JSON, schema `file_info/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 3 (plan, schema or integrity), 4 (input missing or unreadable), 5 (selector not found), 6 (output write or external source failure).

Exit 3 also means a file was read only in part: the answer is still whole (on stdout, or in the file given to `--out`, with the warning on stderr).

See also: [`file channels`](#file-channels), [`file list`](#file-list), [`file method`](#file-method).

## `file index`

Build index cache.

```
mzlab-cli file index FILE... [--sample ID] [--out PATH] [--threads N]
```

| Argument | Kind | Required |
|---|---|---|
| `FILE...` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--sample` | string | ids: 1,3 or 2-4 |
| `--out` | path | output |
| `--threads` | int | threads |

Output: JSON, schema `index-build/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable), 5 (selector not found), 6 (output write or external source failure).

## `file inventory`

WIFF contents.

```
mzlab-cli file inventory FILE.wiff... [--full]
```

| Argument | Kind | Required |
|---|---|---|
| `FILE.wiff...` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--full` | bool | parts, SHA-256 |
| `--out` | path | output |

Output: JSON.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 3 (plan, schema or integrity), 4 (input missing or unreadable).

See also: [`file list`](#file-list), `sample list`.

## `file verify`

Equals sources?.

```
mzlab-cli file verify OUT.wiff --against SRC.wiff...
```

| Argument | Kind | Required |
|---|---|---|
| `OUT.wiff` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--against` | path | against |
| `--out` | path | output |

Output: JSON.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 3 (plan, schema or integrity), 4 (input missing or unreadable).

## `file items`

Page view.

```
mzlab-cli file items FILE [--sample ID] [--no-points] [--out PATH]
```

| Argument | Kind | Required |
|---|---|---|
| `FILE` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--sample` | string | ids: 1,3 or 2-4 |
| `--no-points` | bool | no-points |
| `--out` | path | output |

Output: JSON, schema `items/1`.

Exit codes: 0 (ok), 2 (usage), 4 (input missing or unreadable), 5 (selector not found), 6 (output write or external source failure).

## `file method`

Precursor, CE, DP, Q1.

```
mzlab-cli file method FILE [--sample LIST] [--peaks] [--out PATH]
```

| Argument | Kind | Required |
|---|---|---|
| `FILE` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--sample` | list | ids: 1,3 or 2-4 |
| `--peaks` | bool | vendor |
| `--out` | path | output |
| `--sequence` | path | add run_order (run_order/1): the row of this run (by file name) in a Thermo sequence, the nearest blank and standard before and after it (roles from the row names), and the injection volume or instrument method the row plans differently from what the run recorded |

Output: JSON, schema `file_method/1`.

Exit codes: 0 (ok), 2 (usage), 4 (input missing or unreadable), 5 (selector not found), 6 (output write or external source failure).

See also: [`file items`](#file-items), [`file info`](#file-info), `sample list`.

## `file sequence`

Thermo sequence.

```
mzlab-cli file sequence FILE.sld [--out PATH]
```

| Argument | Kind | Required |
|---|---|---|
| `FILE.sld` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--out` | path | output |

Output: JSON, schema `sequence/1`.

Exit codes: 0 (ok), 2 (usage), 4 (input missing or unreadable), 6 (output write or external source failure).

See also: [`file info`](#file-info), [`file method`](#file-method), [`file list`](#file-list).

## `file functions`

Lock mass or MS2.

```
mzlab-cli file functions FILE [--sample ID] [--out PATH]
```

| Argument | Kind | Required |
|---|---|---|
| `FILE` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--sample` | string | ids: 1,3 or 2-4 |
| `--out` | path | output |
| `--function` | set | Waters: 2=lock\|ms1\|ms2 |

Output: JSON, schema `functions/1`.

Exit codes: 0 (ok), 2 (usage), 4 (input missing or unreadable), 5 (selector not found), 6 (output write or external source failure).

See also: [`file items`](#file-items), [`file channels`](#file-channels), `flow auto`.

## `file channels`

Channels.

```
mzlab-cli file channels FILE [--sample LIST] [--out PATH]
```

| Argument | Kind | Required |
|---|---|---|
| `FILE` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--sample` | list | ids: 1,3 or 2-4 |
| `--out` | path | output |

Output: JSON, schema `channels/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 3 (plan, schema or integrity), 4 (input missing or unreadable), 5 (selector not found), 6 (output write or external source failure).

See also: `trace chrom`, `peak table`.

## `file pair`

SCIEX companion.

```
mzlab-cli file pair FILE...
```

| Argument | Kind | Required |
|---|---|---|
| `FILE...` | path | yes |

Output: Text. With `--json`: JSON.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage).

## `file validate`

Validity.

```
mzlab-cli file validate FILE.mzML...
```

| Argument | Kind | Required |
|---|---|---|
| `FILE.mzML...` | path | yes |

Output: Text, schema `mzml-validation/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable).

## `file pack`

Split into parts.

```
mzlab-cli file pack PATH... --out DIR [--part-size SIZE] [--name NAME] [--dry-run] [--force]
```

| Argument | Kind | Required |
|---|---|---|
| `PATH...` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--out` | path | output |
| `--part-size` | string | 25MB |
| `--name` | string | name or sample |
| `--dry-run` | bool | check only |
| `--force` | bool | force |

Output: Text, schema `pack-run/1`.

Exit codes: 0 (ok), 2 (usage), 3 (plan, schema or integrity), 4 (input missing or unreadable), 6 (output write or external source failure), 8 (input still being written).

## `file unpack`

Rebuild files.

```
mzlab-cli file unpack MANIFEST --out DIR [--parts DIR] [--dry-run] [--force]
```

| Argument | Kind | Required |
|---|---|---|
| `MANIFEST` | value | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--out` | path | output |
| `--parts` | path | parts |
| `--dry-run` | bool | check only |
| `--force` | bool | force |

Output: Text, schema `unpack-run/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 3 (plan, schema or integrity), 4 (input missing or unreadable), 6 (output write or external source failure).

## `file check-pack`

Parts to resend.

```
mzlab-cli file check-pack MANIFEST [--parts DIR]
```

| Argument | Kind | Required |
|---|---|---|
| `MANIFEST` | value | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--parts` | path | parts |

Output: Text, schema `verify-pack/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 3 (plan, schema or integrity), 4 (input missing or unreadable).

## `file convert`

Files to mzML.

```
mzlab-cli file convert INPUT... --out DIR [--name file|sample] [...]
```

| Argument | Kind | Required |
|---|---|---|
| `INPUT...` | path | yes |
| `......` | rest | no |

| Flag | Type | Meaning |
|---|---|---|
| `--out` | path | output |
| `--name` | file\|sample | name or sample |
| `--sample` | list | ids: 1,3 or 2-4 |
| `--compression` | string | standard (zlib level 2, default), smallest (zlib and MS-Numpress) or none (uncompressed): the short form of the two options below |
| `--zlib` | string | zlib level, 0-9 |
| `--numpress` | bool | MS-Numpress |
| `--keep-origin` | bool | keep the folder, computer and user names of the file in the mzML; default: the file name only |
| `--peaks` | string | the peaks written: file (those of the file, default; a profile file keeps its points and the run warns), profile (the points of the profile) or mzlab (centroids of mzLab) |
| `--spectrum` | string | peaks file |
| `--dad-delay` | string | moves the UV (DAD/PDA) traces onto the MS clock, MS time = UV time + D: auto (the `dad delay` estimate; 0 and a warning when no UV peak matches the TIC) or signed minutes. Off by default (times as acquired, same bytes). Logged on stderr, as `dad_delay` {min, source, peaks, corr, warnings} in the --report and in the run of the mzML (userParam `mzLab dad delay`) |
| `--workers` | string | files at once |
| `--report` | path | features-report/1 |
| `--dry-run` | bool | check only |
| `--fresh` | bool | converts every file again; without it a file already converted from the same bytes, with the same parameters and the same program is not converted again |
| `--msconvert` | path | for a .wiff2 without .wiff and .wiff.scan: the msconvert of ProteoWizard you installed, which converts it (default: MZLAB_MSCONVERT, the PATH, the Windows install folders, else on Mac and Linux a ProteoWizard Docker image already pulled); mzLab does not read .wiff2 and ships no converter |
| `--set` | set | NAME=VALUE |

Output: Text, schema `convert/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 3 (plan, schema or integrity), 4 (input missing or unreadable), 5 (selector not found), 6 (output write or external source failure).

See also: `sample list`, `sample select`, [`file validate`](#file-validate), `convert.mzml`, `dad delay`.

## `file mzpeak`

Files to mzPeak.

```
mzlab-cli file mzpeak INPUT... --out DIR [--force] [...]
```

| Argument | Kind | Required |
|---|---|---|
| `INPUT...` | path | yes |
| `......` | rest | no |

| Flag | Type | Meaning |
|---|---|---|
| `--out` | path | output |
| `--force` | bool | force |
| `--sample` | list | ids: 1,3 or 2-4 |
| `--name` | file\|sample | name or sample |
| `--peaks` | string | the peaks written: file (default), profile or mzlab (centroids of mzLab) |
| `--spectrum` | string | peaks file |
| `--dad-delay` | string | moves the UV traces onto the MS clock: auto or signed minutes |
| `--workers` | string | files at once |
| `--keep-origin` | bool | keeps the folder, computer and user names of the file |
| `--dry-run` | bool | check only |

Output: Text, schema `mzpeak-write/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 3 (plan, schema or integrity), 4 (input missing or unreadable), 5 (selector not found), 6 (output write or external source failure).

See also: [`file convert`](#file-convert), [`file validate`](#file-validate), [`file info`](#file-info).

## `file mgf`

MS/MS spectra to MGF.

```
mzlab-cli file mgf INPUT... --out DIR [--force] [...]
```

| Argument | Kind | Required |
|---|---|---|
| `INPUT...` | path | yes |
| `......` | rest | no |

| Flag | Type | Meaning |
|---|---|---|
| `--out` | path | output |
| `--force` | bool | force |
| `--sample` | list | ids: 1,3 or 2-4 |
| `--name` | file\|sample | name or sample |
| `--peaks` | string | the peaks written: file (default), profile or mzlab (centroids of mzLab) |
| `--spectrum` | string | peaks file |
| `--dad-delay` | string | moves the UV traces onto the MS clock: auto or signed minutes (MGF holds no UV) |
| `--workers` | string | files at once |
| `--keep-origin` | bool | keeps the folder, computer and user names of the file |
| `--dry-run` | bool | check only |

Output: Text, schema `mgf-write/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 3 (plan, schema or integrity), 4 (input missing or unreadable), 5 (selector not found), 6 (output write or external source failure).

See also: [`file convert`](#file-convert), `spectrum export`, `spectra.ms2`.

## `file mzml`

MzML again, new index.

```
mzlab-cli file mzml INPUT... --out DIR [--force] [...]
```

| Argument | Kind | Required |
|---|---|---|
| `INPUT...` | path | yes |
| `......` | rest | no |

| Flag | Type | Meaning |
|---|---|---|
| `--out` | path | output |
| `--force` | bool | force |
| `--dry-run` | bool | check only |

Output: Text, schema `mzml-write/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 3 (plan, schema or integrity), 4 (input missing or unreadable), 6 (output write or external source failure).

See also: [`file validate`](#file-validate), [`file convert`](#file-convert), [`file info`](#file-info).

## `file figure`

Frozen figure.

```
mzlab-cli file figure INPUT --format pdf|svg|pptx|tiff [--width W --height H --dpi N] --out PATH [--json]
```

| Argument | Kind | Required |
|---|---|---|
| `INPUT` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--format` | pdf\|svg\|pptx\|tiff | format |
| `--width` | string | px |
| `--height` | string | px |
| `--dpi` | string | dpi |
| `--out` | path | output |

Output: Text, schema `figure-export/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable), 6 (output write or external source failure).

See also: `spectrum export`, `trace chrom`.

## `file unzip`

Unzip MS files.

```
mzlab-cli file unzip FILE.zip --out DIR [--dry-run] [--force]
```

| Argument | Kind | Required |
|---|---|---|
| `FILE.zip` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--out` | path | output |
| `--dry-run` | bool | check only |
| `--force` | bool | force |
| `--max-bytes` | string | the most the kept files may inflate to; default 64GiB; K, M, G (KB, MB, GB) are decimal, KiB, MiB, GiB binary. Without it, files that inflate to more than 4 GiB and 250 times their packed size are refused |

Output: Text, schema `unzip-run/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 3 (plan, schema or integrity), 4 (input missing or unreadable), 6 (output write or external source failure).

## `file fetch`

Public files.

```
mzlab-cli file fetch LINK (--dry-run | --out DIR) [--in FILE] [--file NAME] [--all] [--force]
```

| Argument | Kind | Required |
|---|---|---|
| `LINK` | value | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--dry-run` | bool | check only |
| `--out` | path | output |
| `--in` | path | files, folders |
| `--file` | string | file |
| `--all` | bool | every MS level |
| `--force` | bool | force |

Output: Text, schema `public-files/1`.

Exit codes: 0 (ok), 2 (usage), 3 (plan, schema or integrity), 4 (input missing or unreadable), 5 (selector not found), 6 (output write or external source failure).
