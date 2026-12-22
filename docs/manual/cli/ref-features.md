# `features`: command reference

The non-targeted feature table of a series of files.

Generated from `mzlab-cli commands --json features`. Every command also has `--json` and `--help`; the [overview](reference.md) lists the families.

## `features`

Non-targeted feature table.

```
mzlab-cli features FILE... [--sample LIST] [--centroid auto|on|off] [--mz-offset OFFSET] [--rt-ref MZ@RT[:S]] [--report PATH] [--dry-run] [--out PATH] [--notes PATH] [--preset auto|pos|neg | --params FILE.json]
```

| Argument | Kind | Required |
|---|---|---|
| `FILE...` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--sample` | list | ids: 1,3,5 or 2-4 |
| `--centroid` | auto\|on\|off | profile scans |
| `--mz-offset` | string | Da, or auto:MZ[@RT] |
| `--rt-ref` | string | RT reference |
| `--report` | path | features-report/1 |
| `--dry-run` | bool | check only |
| `--out` | path | output file |
| `--notes` | path | features-notes/1 |
| `--preset` | auto\|pos\|neg | polarity preset (default auto) |
| `--params` | path | Pipeline numbers |

Output: Csv.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable), 5 (selector not found), 6 (output write or external source failure).

See also: `features.table`, `features.gapfill`, `features.detect`, `estimate`, `flow run`.
