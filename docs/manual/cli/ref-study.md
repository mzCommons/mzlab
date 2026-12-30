# `study`: command reference

Several analyses of the same study joined by sample.

Generated from `mzlab-cli commands --json study`. Every command also has `--json` and `--help`; the [overview](reference.md) lists the families.

## `study sheet`

Sample sheet.

```
mzlab-cli study sheet TABLE...
```

| Argument | Kind | Required |
|---|---|---|
| `TABLE...` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--out` | path | output |

Output: Csv.

Exit codes: 0 (ok), 2 (usage), 3 (plan, schema or integrity), 4 (input missing or unreadable), 6 (output write or external source failure).

## `study join`

Join by sample.

```
mzlab-cli study join TABLE... --samples CSV [--json]
```

| Argument | Kind | Required |
|---|---|---|
| `TABLE...` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--samples` | string | samples/1 file |
| `--out` | path | output |

Output: CSV, schema `study/1`.

Exit codes: 0 (ok), 2 (usage), 3 (plan, schema or integrity), 4 (input missing or unreadable), 6 (output write or external source failure).

## `study links`

Unvalidated pairs.

```
mzlab-cli study links TABLE... --samples CSV [--json]
```

| Argument | Kind | Required |
|---|---|---|
| `TABLE...` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--samples` | string | samples/1 file |
| `--adjust` | list | batch,group,subject |
| `--alpha` | string | false discovery rate |
| `--min-samples` | string | shared samples |
| `--permutations` | string | shuffles |
| `--seed` | string | of the shuffles |
| `--out` | path | output |

Output: CSV, schema `study/1`.

Exit codes: 0 (ok), 2 (usage), 3 (plan, schema or integrity), 4 (input missing or unreadable), 6 (output write or external source failure).
