# `serve`: command reference

The mzLab site on this computer, for a browser that cannot open it from a file.

Generated from `mzlab-cli commands --json serve`. Every command also has `--json` and `--help`; the [overview](reference.md) lists the families.

## `serve`

The mzLab site on this computer; runs until Ctrl+C.

```
mzlab-cli serve SITE_FOLDER [--port N] [--open] [--check]
```

| Argument | Kind | Required |
|---|---|---|
| `SITE_FOLDER` | value | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--port` | int | default: a free one |
| `--open` | bool | open the browser |
| `--check` | bool | exit 1 if changed |

Output: Text, schema `serve/1`.

Exit codes: 0 (ok), 2 (usage), 4 (input missing or unreadable), 6 (output write or external source failure).

See also: `mcp`.
