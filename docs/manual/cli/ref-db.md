# `db`: command reference

Reference lists and in-silico candidates.

Generated from `mzlab-cli commands --json db`. Every command also has `--json` and `--help`; the [overview](reference.md) lists the families.

## `db normative build`

EU, US lists.

```
mzlab-cli db normative build --cache DIR --out DIR
```

| Flag | Type | Meaning |
|---|---|---|
| `--cache` | path | sources folder |
| `--out` | path | output |
| `--only` | string | build these lists only (the others keep their files) |
| `--update-pins` | bool | write the SHA-256 of what was read into sources.json (without it a changed source stops the build) |
| `--no-resolve` | bool | read the entries and count them, no structures (a check of the readers) |
| `--allow-large` | bool | accept downloads above 90 MB (PubChem and SusDat files) |
| `--sources` | path | default OUT/sources.json |
| `--overrides` | path | default OUT/overrides.tsv (list_id;entry_ref;cas;inchikey;reason) |

Output: Text, schema `normative-build/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 3 (plan, schema or integrity), 4 (input missing or unreadable), 6 (output write or external source failure).

## `db normative pack`

Pack lists.

```
mzlab-cli db normative pack ...
```

| Argument | Kind | Required |
|---|---|---|
| `......` | rest | no |

Output: Text.

Exit codes: 0 (ok), 2 (usage), 4 (input missing or unreadable), 6 (output write or external source failure).

## `db normative listings`

Regulatory lists.

```
mzlab-cli db normative listings ...
```

| Argument | Kind | Required |
|---|---|---|
| `......` | rest | no |

Output: Text.

Exit codes: 0 (ok), 2 (usage), 4 (input missing or unreadable).

## `db normative import-official`

Official lists.

```
mzlab-cli db normative import-official ...
```

| Argument | Kind | Required |
|---|---|---|
| `......` | rest | no |

Output: Text.

Exit codes: 0 (ok), 2 (usage), 3 (plan, schema or integrity), 4 (input missing or unreadable), 6 (output write or external source failure).

## `db insilico pack`

In-silico list.

```
mzlab-cli db insilico pack CSV OUT
```

| Argument | Kind | Required |
|---|---|---|
| `CSV` | path | yes |
| `OUT` | path | yes |

Output: Text, schema `insilico/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable), 6 (output write or external source failure).

## `db ref-list`

Reference-ion CSV.

```
mzlab-cli db ref-list FILE.csv [--name N] [--match X]
```

| Argument | Kind | Required |
|---|---|---|
| `FILE.csv` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--name` | string | name or sample |
| `--match` | string | list compatible |
| `--set` | set | NAME=VALUE |
| `--out` | path | output |
| `--builtin` | bool | list the contaminant lists that ship with mzLab (reflist-builtin/1: id, name, source, license, version, date, ions, compounds, calibration); tables that cannot be reproduced come under "links"; with --list ID the ions of that list; no CSV file is needed |

Output: JSON, schema `reflist/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 3 (plan, schema or integrity), 4 (input missing or unreadable).
