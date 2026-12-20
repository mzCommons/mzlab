# `quant`: command reference

Target lists integrated over a series of files.

Generated from `mzlab-cli commands --json quant`. Every command also has `--json` and `--help`; the [overview](reference.md) lists the families.

## `quant targets`

Targets integrated per file.

```
mzlab-cli quant targets --targets FILE|- INPUT... [--da D] [--min-sn N] [--offset 0|DA|auto|auto:MZ[@RT]] [--blank-pattern GLOBS] [--rt-ref off|auto|ID[@RT]] [--sample LIST] [--set NAME=VALUE...] [--log PATH] [--format csv|json] [--json] [--dry-run] [--out PATH] [--workers N]
```

| Argument | Kind | Required |
|---|---|---|
| `INPUT...` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--targets` | path | targets CSV or JSON |
| `--da` | string | tolerance, Da |
| `--min-sn` | string | min S/N |
| `--offset` | string | m/z offset |
| `--blank-pattern` | string | blank name globs |
| `--rt-ref` | string | RT ref: off, auto, id |
| `--sample` | list | ids: 1,3,5 or 2-4 |
| `--set` | set | NAME=VALUE |
| `--log` | path | log file |
| `--format` | csv\|json | see usage line |
| `--dry-run` | bool | check only |
| `--out` | path | output file |
| `--workers` | string | files at once |
| `--ions` | bool | also in ions |
| `--scan-type` | string | scan type |
| `--cache` | path | sources folder |

Output: Text, schema `quant-targets/1`.

Exit codes: 0 (ok), 2 (usage), 4 (input missing or unreadable), 6 (output write or external source failure).

See also: `trace xic`, [`quant union`](#quant-union), `raw xic`, `peak table`, `dad delay`.

## `quant union`

Series tables as one target list.

```
mzlab-cli quant union TABLE.csv... [--da D] [--rt-tol MIN] [--rt-warp off|piecewise] [--rt-gap MIN] [--min-series N] [--pad MIN] [--polarity +|-] [--set NAME=VALUE...] [--json] [--out PATH]
```

| Argument | Kind | Required |
|---|---|---|
| `TABLE.csv...` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--da` | string | tolerance, Da |
| `--rt-tol` | string | RT window, min |
| `--rt-warp` | off\|piecewise | RT map: off\|piecewise |
| `--rt-gap` | string | max RT gap, min |
| `--min-series` | string | targets in >=N series |
| `--pad` | string | widen windows, min |
| `--polarity` | string | + or - |
| `--set` | set | NAME=VALUE |
| `--out` | path | output file |
| `--origin` | on\|off | on adds an `origin` column (the series that hold the target, joined by `+`) to the list and `origin` and `origins` to --json (default off: the bytes of a run without it do not change) |
| `--states` | list | for an aligned table (datafile:<F>:feature_state columns): each file is a series of the rows in these states, default detected,filled (words detected, filled, targeted, estimated); logged in `choices` |
| `--blanks` | string | a feature table (.mzfeat) holding blank files, with --samples (its samples/1): the list gains the columns contaminant (yes, no, unknown), blank_fold, blank_value and rule of the inclusion list (`flow steps export.inclusion`); no row is removed |
| `--samples` | path | samples/1 file |

Output: Text, schema `union/1`.

Exit codes: 0 (ok), 2 (usage), 3 (plan, schema or integrity), 4 (input missing or unreadable), 6 (output write or external source failure).

See also: [`quant targets`](#quant-targets), `features`.

## `quant ion-ratio`

Historic ion-ratio check: the bands of Decision 2002/657/EC (±20, 25, 30, 50 % by relative intensity) and a fixed ±30 %. It is not the ±40 % relative deviation of Regulation (EU) 2021/808, and it does not show that a method complies.

```
mzlab-cli quant ion-ratio FILE.mzML... --standards NAMES [--rt-tol MIN] [--json] [--out PATH]
```

| Argument | Kind | Required |
|---|---|---|
| `FILE.mzML...` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--standards` | string | CSV id,conc |
| `--rt-tol` | string | RT window, min |
| `--out` | path | output file |

Output: Text. With `--json`: JSON.

Exit codes: 0 (ok), 2 (usage), 3 (plan, schema or integrity), 4 (input missing or unreadable), 6 (output write or external source failure).

## `quant semi`

Semi-quantitative estimate.

```
mzlab-cli quant semi TABLE.mzfeat --standards FILE [--unit TEXT] [--dry-run] [--json] [--out PATH]
```

| Argument | Kind | Required |
|---|---|---|
| `TABLE.mzfeat` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--standards` | path | CSV id,conc |
| `--unit` | string | concentration label |
| `--dry-run` | bool | check only |
| `--out` | path | output file |

Output: Csv. With `--json`: JSON.

Exit codes: 0 (ok), 2 (usage), 3 (plan, schema or integrity), 4 (input missing or unreadable), 6 (output write or external source failure).

## `quant carryover`

Carry-over.

```
mzlab-cli quant carryover CSV --samples FILE [--set NAME=VALUE] [--dry-run] [--out PATH]
```

| Argument | Kind | Required |
|---|---|---|
| `CSV` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--samples` | path | samples/1 file |
| `--set` | set | NAME=VALUE |
| `--dry-run` | bool | check only |
| `--out` | path | output file |

Output: CSV by default. `--json` returns `carryover/1`. `--dry-run` returns `carryover-plan/1`.

Exit codes: 0 (ok), 2 (usage), 3 (plan, schema or integrity), 4 (input missing or unreadable), 6 (output write or external source failure).

See also: [`quant targets`](#quant-targets), `peak table`, `sample table`.
