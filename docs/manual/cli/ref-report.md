# `report`: command reference

An anonymous error report to paste into a bug report; sends nothing.

Generated from `mzlab-cli commands --json report`. Every command also has `--json` and `--help`; the [overview](reference.md) lists the families.

## `report`

Anonymous error report.

```
mzlab-cli report [--note TEXT] [--json]
```

| Flag | Type | Meaning |
|---|---|---|
| `--note` | string | note text |

Output: Text, schema `report/1`.

Exit codes: 0 (ok), 2 (usage).
