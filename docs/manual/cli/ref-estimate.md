# `estimate`: command reference

Detection parameters estimated from the data.

Generated from `mzlab-cli commands --json estimate`. Every command also has `--json` and `--help`; the [overview](reference.md) lists the families.

## `estimate`

Parameters from data.

```
mzlab-cli estimate FILE... [--axis da|ppm] [--polarity +|-] [--emit-set PLAN.json] [--json] [--out PATH]
```

| Argument | Kind | Required |
|---|---|---|
| `FILE...` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--axis` | da\|ppm | m/z axis: da\|ppm |
| `--polarity` | string | + or - |
| `--emit-set` | path | plan instances |
| `--out` | path | output file |
| `--sample` | string | ids: 1,3,5 or 2-4 |
| `--samples` | path | samples/1 file |
| `--band-width` | string | width of the m/z bands of the blank level (default 50) |
| `--moved` | string | RT shift that counts as drift (default 0.1) |
| `--search` | string | RT window of the anchor search (default 1) |
| `--optimize` | bool | try a small grid of floor, min_height, tolerance and peak points around the measured values on a subset of the files; every trial is scored and printed (estimate-opt/1 with --json), the best as --set lines; nothing is applied |
| `--files` | string | --optimize: files in the subset (default 4: the first blank, the first QC, the rest evenly spread) |
| `--budget` | int | size budget |
| `--weights` | set | --optimize: weights of the score components rows, shape, iso, blank, cv (default all 1; 0 leaves one out), as shape=2,blank=0.5 |

Output: Text, schema `estimate/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 3 (plan, schema or integrity), 4 (input missing or unreadable), 5 (selector not found), 6 (output write or external source failure).

See also: `flow defaults`, `features`, `flow run`.
