# `campaign`: command reference

Decisions saved for a measurement campaign.

Generated from `mzlab-cli commands --json campaign`. Every command also has `--json` and `--help`; the [overview](reference.md) lists the families.

## `campaign decide`

Save a Banco decision.

```
mzlab-cli campaign decide FOLDER --decision JSON|FILE|- [--dry-run]
```

| Argument | Kind | Required |
|---|---|---|
| `FOLDER` | value | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--decision` | path | decision JSON |
| `--dry-run` | bool | check only |

Output: JSON, schema `decision-saved/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable), 5 (selector not found), 6 (output write or external source failure).

See also: `table slots`.
