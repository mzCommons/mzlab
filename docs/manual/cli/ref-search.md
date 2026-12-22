# `search`: command reference

What a typed text is compatible with, as the search box answers it.

Generated from `mzlab-cli commands --json search`. Every command also has `--json` and `--help`; the [overview](reference.md) lists the families.

## `search`

Search box.

```
mzlab-cli search TEXT [--table FILE] [--set NAME=VALUE...]
```

| Argument | Kind | Required |
|---|---|---|
| `TEXT` | value | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--table` | path | feature table |
| `--set` | set | NAME=VALUE |
| `--spectrum` | path | peaks file |
| `--file` | string | MS2 file name |
| `--out` | path | output file |

Output: JSON, schema `search/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable).

See also: `ion match`, `ion mz`, `ion pattern`.

## `search commands`

Command search.

```
mzlab-cli search commands TEXT --items FILE|- [--recent ID,...]
```

| Argument | Kind | Required |
|---|---|---|
| `TEXT` | value | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--items` | path | commands JSON |
| `--recent` | string | ids, newest first |
| `--out` | path | output file |

Output: JSON, schema `cmd-fuzzy/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable).
