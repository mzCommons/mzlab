# `schema`: command reference

The JSON Schema of every output document.

Generated from `mzlab-cli commands --json schema`. Every command also has `--json` and `--help`; the [overview](reference.md) lists the families.

## `schema`

JSON Schema NAME or the list.

```
mzlab-cli schema [--list | NAME]
```

| Argument | Kind | Required |
|---|---|---|
| `NAME` | value | no |

| Flag | Type | Meaning |
|---|---|---|
| `--list` | bool | list |

Output: JSON, schema `schemas/1`.

Exit codes: 0 (ok), 2 (usage), 5 (selector not found).
