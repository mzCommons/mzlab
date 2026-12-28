# `trace`: command reference

Chromatograms, extracted ion chromatograms and background traces.

Generated from `mzlab-cli commands --json trace`. Every command also has `--json` and `--help`; the [overview](reference.md) lists the families.

## `trace chrom`

Channel trace.

```
mzlab-cli trace chrom FILE --id ID [--sample ID] [--rt A,B] [--n N] [--format json|csv] [--out PATH]
```

| Argument | Kind | Required |
|---|---|---|
| `FILE` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--id` | string | step or channel id |
| `--sample` | string | ids: 1,3,5 or 2-4 |
| `--rt` | string | min: A,B or A |
| `--n` | string | points per extreme |
| `--format` | json\|csv | format |
| `--out` | path | output file |
| `--whole` | bool | every point, no cap |
| `--background` | string | background SPEC |
| `--with-mz` | bool | bpc: base-peak m/z |

Output: JSON, schema `trace/1`.

Exit codes: 0 (ok), 2 (usage), 4 (input missing or unreadable), 5 (selector not found), 6 (output write or external source failure).

See also: `file channels`, `peak table`, [`trace xic`](#trace-xic).

## `trace xic`

XICs.

```
mzlab-cli trace xic FILE (--mz M[,M..] | --sweep LO:HI:STEP) [--ppm P | --da D | --tol T] [--smooth 3|5] [--rt A,B] [--n N] [--ms-level N] [--polarity +|-] [--sample ID] [--format json|csv] [--out PATH] [--ions] [--scan-type K] [--set NAME=VALUE...] [--dry-run]
```

| Argument | Kind | Required |
|---|---|---|
| `FILE` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--mz` | string | m/z |
| `--sweep` | string | --tol is STEP/2 |
| `--ppm` | string | ppm |
| `--da` | string | Da |
| `--tol` | string | 10ppm or 0.2da |
| `--smooth` | string | points |
| `--rt` | string | min: A,B or A |
| `--n` | string | points per extreme |
| `--ms-level` | string | MS level (1) |
| `--polarity` | string | polarity |
| `--sample` | string | ids: 1,3,5 or 2-4 |
| `--format` | json\|csv | format |
| `--out` | path | output file |
| `--ions` | bool | also in ions |
| `--scan-type` | string | scan-type |
| `--set` | set | NAME=VALUE |
| `--dry-run` | bool | check only |
| `--whole` | bool | every point, no cap |
| `--id` | string | step or channel id |
| `--mz-offset` | string | Da, or auto:MZ[@RT] |
| `--rt-ref` | string | RT reference |
| `--background` | string | background SPEC |

Output: JSON, schema `trace/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable), 5 (selector not found), 6 (output write or external source failure).

See also: `peak table`, [`trace chrom`](#trace-chrom), `chrom.transitions`, `raw xic`, `quant targets`, `peak noise`.

## `trace background`

Background trace.

```
mzlab-cli trace background FILE [--sample ID] [--set NAME=VALUE...]
```

| Argument | Kind | Required |
|---|---|---|
| `FILE` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--sample` | string | ids: 1,3,5 or 2-4 |
| `--set` | set | NAME=VALUE |
| `--blank` | path | blank |
| `--blank-sample` | string | blank's sample |
| `--out` | path | output file |

Output: JSON.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable), 5 (selector not found).

## `trace mobility`

Mobility map.

```
mzlab-cli trace mobility FILE ...
```

| Argument | Kind | Required |
|---|---|---|
| `FILE` | path | yes |
| `......` | rest | no |

| Flag | Type | Meaning |
|---|---|---|
| `--rt` | string | min: A,B or A |
| `--mz` | string | m/z |
| `--da` | string | Da |
| `--ppm` | string | ppm |
| `--band` | string | mobility A,B |
| `--mz-range` | string | m/z range |
| `--set` | set | NAME=VALUE |
| `--ms-level` | string | MS level (1) |
| `--polarity` | string | polarity |
| `--sample` | string | ids: 1,3,5 or 2-4 |
| `--format` | json\|csv | format |
| `--out` | path | output file |

Output: JSON, schema `mobility-map/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable), 5 (selector not found).

See also: [`trace xic`](#trace-xic), `spectrum get`, `file info`.

## `trace image`

Ion image.

```
mzlab-cli trace image FILE [--format json|csv|png] [--out PATH] ...
```

| Argument | Kind | Required |
|---|---|---|
| `FILE` | path | yes |
| `......` | rest | no |

| Flag | Type | Meaning |
|---|---|---|
| `--format` | json\|csv\|png | format |
| `--out` | path | output file |
| `--mz` | string | m/z |
| `--da` | string | Da |
| `--ppm` | string | ppm |
| `--id` | string | step or channel id |
| `--norm` | none\|tic | none (default) or tic: each scan divided by its total ion current (MRM: by the sum of its transitions) |
| `--z` | string | the section of an image of several (3D), default the first |
| `--ms-level` | string | MS level (1) |
| `--precursor` | string | m/z |
| `--polarity` | string | polarity |
| `--sample` | string | ids: 1,3,5 or 2-4 |

Output: JSON, schema `ion-image/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable), 5 (selector not found), 6 (output write or external source failure).

See also: [`trace xic`](#trace-xic), `spectrum get`, `file info`.

## `trace tic-ion`

Ion of a TIC peak.

```
mzlab-cli trace tic-ion FILE --rt MIN ...
```

| Argument | Kind | Required |
|---|---|---|
| `FILE` | path | yes |
| `......` | rest | no |

| Flag | Type | Meaning |
|---|---|---|
| `--rt` | string | min: A,B or A |
| `--ms-level` | string | MS level (1) |
| `--polarity` | string | polarity |
| `--set` | set | NAME=VALUE |
| `--sample` | string | ids: 1,3,5 or 2-4 |
| `--out` | path | output file |

Output: JSON, schema `tic-ion/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable), 5 (selector not found).

See also: [`trace xic`](#trace-xic), `spectrum get`, `peak candidates`.

## `trace cascade`

Strong m/z traces.

```
mzlab-cli trace cascade FILE [--sample ID] [--set NAME=VALUE...] [--figure PATH] [--out PATH]
```

| Argument | Kind | Required |
|---|---|---|
| `FILE` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--sample` | string | ids: 1,3,5 or 2-4 |
| `--set` | set | NAME=VALUE |
| `--figure` | path | SVG file |
| `--out` | path | output file |

Output: JSON.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable), 5 (selector not found), 6 (output write or external source failure).
