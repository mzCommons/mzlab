# `layout`: command reference

A saved arrangement of the Data panels.

Generated from `mzlab-cli commands --json layout`. Every command also has `--json` and `--help`; the [overview](reference.md) lists the families.

## `layout check`

Check.

```
mzlab-cli layout check FILE [--data FILE...] [--out PATH]
```

| Argument | Kind | Required |
|---|---|---|
| `FILE` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--data` | path | data |
| `--out` | path | output |

Output: JSON.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 3 (plan, schema or integrity), 4 (input missing or unreadable), 6 (output write or external source failure).

## `layout render`

Panels as CSV.

```
mzlab-cli layout render FILE.json FILE... --out PATH [--dry-run]
```

| Argument | Kind | Required |
|---|---|---|
| `FILE.json` | path | yes |
| `FILE...` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--out` | path | output |
| `--dry-run` | bool | check only |

Output: JSON, schema `layout_render/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 3 (plan, schema or integrity), 4 (input missing or unreadable), 6 (output write or external source failure).
