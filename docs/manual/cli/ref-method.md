# `method`: command reference

An acquisition method against a data file.

Generated from `mzlab-cli commands --json method`. Every command also has `--json` and `--help`; the [overview](reference.md) lists the families.

## `method check`

A method (.dam, .meth or a .m folder) against a data file.

```
mzlab-cli method check METHOD FILE [--sample ID] [--out PATH]
```

| Argument | Kind | Required |
|---|---|---|
| `METHOD` | value | yes |
| `FILE` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--sample` | string | ids: 1,3,5 or 2-4 |
| `--out` | path | output file |

Output: JSON, schema `method_check/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable), 5 (selector not found), 6 (output write or external source failure).
