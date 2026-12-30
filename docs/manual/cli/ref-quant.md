# `quant`: command reference

Target lists integrated over a series of files.

Generated from `mzlab-cli commands --json quant`. Every command also has `--json` and `--help`; the [overview](reference.md) lists the families.

## `quant targets`

Targets per file.

```
mzlab-cli quant targets --targets FILE|- INPUT... [--da D] [--min-sn N] [--offset 0|DA|auto|auto:MZ[@RT]] [--blank-pattern GLOBS] [--standards GLOBS] [--rt-ref off|auto|ID[@RT]] [--sample LIST] [--set N=V...] [--log PATH] [--format csv|json] [--json] [--dry-run] [--out PATH] [--workers N]
```

| Argument | Kind | Required |
|---|---|---|
| `INPUT...` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--targets` | path | CSV or JSON |
| `--da` | string | Da |
| `--min-sn` | string | min S/N |
| `--offset` | string | m/z offset |
| `--blank-pattern` | string | blank globs |
| `--standards` | string | CSV id,conc or names |
| `--rt-ref` | string | rt-ref |
| `--sample` | list | ids: 1,3,5 or 2-4 |
| `--set` | set | NAME=VALUE |
| `--log` | path | log |
| `--format` | csv\|json | format |
| `--dry-run` | bool | check only |
| `--out` | path | output |
| `--workers` | string | files at once |
| `--ions` | bool | also in ions |
| `--scan-type` | string | scan-type |
| `--cache` | path | sources folder |

Output: Text, schema `quant-targets/1`.

Exit codes: 0 (ok), 2 (usage), 4 (input missing or unreadable), 6 (output write or external source failure).

See also: `trace xic`, [`quant union`](#quant-union), `raw xic`, `peak table`, `dad delay`.

## `quant union`

Series as targets.

```
mzlab-cli quant union TABLE.csv... ...
```

| Argument | Kind | Required |
|---|---|---|
| `TABLE.csv...` | path | yes |
| `......` | rest | no |

| Flag | Type | Meaning |
|---|---|---|
| `--da` | string | Da |
| `--rt-tol` | string | window, min |
| `--rt-warp` | off\|piecewise | RT map |
| `--rt-gap` | string | min |
| `--min-series` | string | in >=N series |
| `--pad` | string | widen, min |
| `--polarity` | string | polarity |
| `--origin` | on\|off | on adds an `origin` column (the series that hold the target, joined by `+`) to the list and `origin` and `origins` to --json (default off: the bytes of a run without it do not change) |
| `--states` | list | for an aligned table (datafile:<F>:feature_state columns): each file is a series of the rows in these states, default detected,filled (words detected, filled, targeted, estimated); logged in `choices` |
| `--blanks` | string | a feature table (.mzfeat) holding blank files, with --samples (its samples/1): the list gains the columns contaminant (yes, no, unknown), blank_fold, blank_value and rule of the inclusion list (`flow steps export.inclusion`); no row is removed |
| `--samples` | path | samples/1 file |
| `--set` | set | NAME=VALUE |
| `--out` | path | output |

Output: Text, schema `union/1`.

Exit codes: 0 (ok), 2 (usage), 3 (plan, schema or integrity), 4 (input missing or unreadable), 6 (output write or external source failure).

See also: [`quant targets`](#quant-targets), `features`.

## `quant ion-ratio`

Ion-ratio 2002/657.

```
mzlab-cli quant ion-ratio FILE... --standards NAMES [--targets LIST | --rt-tol MIN] [--json] [--out PATH]
```

| Argument | Kind | Required |
|---|---|---|
| `FILE...` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--standards` | string | CSV id,conc or names |
| `--targets` | list | CSV or JSON |
| `--rt-tol` | string | window, min |
| `--out` | path | output |

Output: Text. With `--json`: JSON.

Exit codes: 0 (ok), 2 (usage), 3 (plan, schema or integrity), 4 (input missing or unreadable), 5 (selector not found), 6 (output write or external source failure).

## `quant lipids`

Lipids by class.

```
mzlab-cli quant lipids FILE... --standards FILE [--polarity P] [--json] [--out PATH]
```

| Argument | Kind | Required |
|---|---|---|
| `FILE...` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--standards` | path | CSV id,conc or names |
| `--polarity` | string | polarity |
| `--out` | path | output |

Output: CSV, schema `lipid-amounts/1`.

Exit codes: 0 (ok), 2 (usage), 3 (plan, schema or integrity), 4 (input missing or unreadable), 6 (output write or external source failure).

## `quant semi`

Semi-quantitation.

```
mzlab-cli quant semi TABLE.mzfeat --standards FILE [--unit TEXT] [--dry-run] [--json] [--out PATH]
```

| Argument | Kind | Required |
|---|---|---|
| `TABLE.mzfeat` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--standards` | path | CSV id,conc or names |
| `--unit` | string | conc. label |
| `--dry-run` | bool | check only |
| `--out` | path | output |

Output: Csv. With `--json`: JSON.

Exit codes: 0 (ok), 2 (usage), 3 (plan, schema or integrity), 4 (input missing or unreadable), 6 (output write or external source failure).

## `quant dia`

DIA peptides.

```
mzlab-cli quant dia FILE... (--library L | --fasta F) ...
```

| Argument | Kind | Required |
|---|---|---|
| `FILE...` | path | yes |
| `......` | rest | no |

| Flag | Type | Meaning |
|---|---|---|
| `--library` | string | transitions |
| `--fasta` | string | proteins |
| `--set` | set | NAME=VALUE |
| `--sample` | list | ids: 1,3,5 or 2-4 |
| `--threads` | int | threads |
| `--format` | json\|csv | format |
| `--out` | path | output |

Output: Text, schema `peptide-dia/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable), 5 (selector not found), 6 (output write or external source failure).

See also: `search peptides`, [`quant proteins`](#quant-proteins), [`quant peptides`](#quant-peptides).

## `quant peptides`

SRM, PRM peptides.

```
mzlab-cli quant peptides --targets LIST FILE... ...
```

| Argument | Kind | Required |
|---|---|---|
| `FILE...` | path | yes |
| `......` | rest | no |

| Flag | Type | Meaning |
|---|---|---|
| `--targets` | list | CSV or JSON |
| `--standards` | list | CSV id,conc or names |
| `--sample` | list | ids: 1,3,5 or 2-4 |
| `--set` | set | NAME=VALUE |
| `--format` | json\|csv | format |
| `--out` | path | output |

Output: Text, schema `peptide-panel/1`.

Exit codes: 0 (ok), 2 (usage), 4 (input missing or unreadable), 5 (selector not found), 6 (output write or external source failure).

See also: `ion peptide`, [`quant targets`](#quant-targets), [`quant ion-ratio`](#quant-ion-ratio).

## `quant proteins`

Protein amounts.

```
mzlab-cli quant proteins FILE... --fasta F ...
```

| Argument | Kind | Required |
|---|---|---|
| `FILE...` | path | yes |
| `......` | rest | no |

| Flag | Type | Meaning |
|---|---|---|
| `--fasta` | string | proteins |
| `--set` | set | NAME=VALUE |
| `--label` | string | a name, or tmt6, itraq8, silac:K8+R10 |
| `--design` | string | channels and samples, CSV |
| `--impurities` | string | reagent lot, CSV |
| `--sample` | list | ids: 1,3,5 or 2-4 |
| `--threads` | int | threads |
| `--format` | json\|csv | format |
| `--out` | path | output |
| `--mzid` | path | mzIdentML |
| `--mztab` | path | mzTab |

Output: Text, schema `protein-quant/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable), 5 (selector not found), 6 (output write or external source failure).

See also: `search peptides`, [`quant peptides`](#quant-peptides), `ion peptide`.

## `quant carryover`

Carry-over.

```
mzlab-cli quant carryover CSV --samples FILE [--set N=V] [--dry-run] [--out PATH]
```

| Argument | Kind | Required |
|---|---|---|
| `CSV` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--samples` | path | samples/1 file |
| `--set` | set | NAME=VALUE |
| `--dry-run` | bool | check only |
| `--out` | path | output |

Output: CSV by default. `--json` returns `carryover/1`. `--dry-run` returns `carryover-plan/1`.

Exit codes: 0 (ok), 2 (usage), 3 (plan, schema or integrity), 4 (input missing or unreadable), 6 (output write or external source failure).

See also: [`quant targets`](#quant-targets), `peak table`, `sample table`.
