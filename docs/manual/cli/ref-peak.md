# `peak`: command reference

Peak detection, limits, areas and signal-to-noise.

Generated from `mzlab-cli commands --json peak`. Every command also has `--json` and `--help`; the [overview](reference.md) lists the families.

## `peak auto`

Every high-resolution peak.

```
mzlab-cli peak auto TRACE.csv|- [--from MIN --to MIN] [--baseline zero|edges|line] [--set NAME=VALUE...]
```

| Argument | Kind | Required |
|---|---|---|
| `TRACE.csv` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--from` | number | window start, min |
| `--to` | number | window end, min |
| `--baseline` | zero\|edges\|line | baseline mode |
| `--set` | set | NAME=VALUE |
| `--area-unit` | s\|min | s = counts x s (default, as peak area), min = counts x min (the old unit) |

Output: JSON, schema `peak-auto/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable).

See also: `features`, `features.detect`, [`peak auto-lr`](#peak-auto-lr).

## `peak auto-lr`

Peaks of a SIM/MRM trace.

```
mzlab-cli peak auto-lr TRACE.csv|- [--from MIN --to MIN] [--split drop|valley] [--set NAME=VALUE...]
```

| Argument | Kind | Required |
|---|---|---|
| `TRACE.csv` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--from` | number | window start, min |
| `--to` | number | window end, min |
| `--split` | drop\|valley | split rule |
| `--set` | set | NAME=VALUE |
| `--area-unit` | s\|min | s = counts x s (default, as peak area), min = counts x min |

Output: JSON, schema `peak-auto-lr/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable).

See also: `quant targets`, [`peak table`](#peak-table), `chrom.transitions`.

## `peak noise`

One-ion noise floor, peak S/N.

```
mzlab-cli peak noise TRACE.csv|- [--rt A,B] [--set NAME=VALUE...] [--ions] [--scan-type K]
```

| Argument | Kind | Required |
|---|---|---|
| `TRACE.csv` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--rt` | string | min: A,B or A |
| `--set` | set | NAME=VALUE |
| `--ions` | bool | also in ions |
| `--scan-type` | string | scan type |

Output: JSON, schema `noise-floor/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable).

See also: `trace xic`, `raw xic`, [`peak table`](#peak-table).

## `peak candidates`

Peaks a real elution supports.

```
mzlab-cli peak candidates TRACE.csv|- [--set NAME=VALUE...]
```

| Argument | Kind | Required |
|---|---|---|
| `TRACE.csv` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--set` | set | NAME=VALUE |

Output: JSON, schema `trace-candidates/1`.

Exit codes: 0 (ok), 2 (usage), 4 (input missing or unreadable).

See also: [`peak noise`](#peak-noise), [`peak auto`](#peak-auto), `trace xic`.

## `peak edges`

Peak limits; click=1 guarded.

```
mzlab-cli peak edges TRACE.csv|- --at MIN [--noise mad|rms|manual] [--set NAME=VALUE...]
```

| Argument | Kind | Required |
|---|---|---|
| `TRACE.csv` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--at` | number | RT, min |
| `--noise` | mad\|rms\|manual | noise method |
| `--set` | set | NAME=VALUE |
| `--ref` | string | reference columns |
| `--mrm` | bool | the trace is an MRM transition |

Output: JSON.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable).

See also: [`peak area`](#peak-area), [`peak auto-lr`](#peak-auto-lr), [`peak table`](#peak-table).

## `peak area`

One peak; blanks ratio.

```
mzlab-cli peak area TRACE.csv|- --from MIN --to MIN [--baseline zero|edges|line] [--blank B.csv...] [--set NAME=VALUE...]
```

| Argument | Kind | Required |
|---|---|---|
| `TRACE.csv` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--from` | number | window start, min |
| `--to` | number | window end, min |
| `--baseline` | zero\|edges\|line | baseline mode |
| `--blank` | string | blank columns or trace |
| `--set` | set | NAME=VALUE |

Output: JSON.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable).

See also: [`peak table`](#peak-table).

## `peak window`

Dragged window end.

```
mzlab-cli peak window TRACE.csv|- --end MIN --other MIN [--at MIN] [--step N]
```

| Argument | Kind | Required |
|---|---|---|
| `TRACE.csv` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--end` | string | the moving end, min |
| `--other` | string | the fixed end, min |
| `--at` | number | RT, min |
| `--step` | string | points to move by |
| `--min` | string | left border, min |
| `--max` | string | right border, min |

Output: JSON.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable).

## `peak split`

One peak split at its valleys.

```
mzlab-cli peak split FILE... --tr J --a MIN --b MIN [--baseline zero|edges|line] [--split auto|MIN,...]
```

| Argument | Kind | Required |
|---|---|---|
| `FILE...` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--tr` | string | transition index |
| `--a` | string | start, min |
| `--b` | string | end, min |
| `--baseline` | zero\|edges\|line | baseline mode |
| `--split` | string | split rule |
| `--file` | string | MS2 file name |
| `--line` | string | baseline T0,Y0,T1,Y1 |
| `--depth` | string | valley depth, fraction |
| `--label` | string | the name of the window (column 4, label, of the table) |
| `--out` | path | output file |

Output: Text.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable).

## `peak table`

Peaks of many files.

```
mzlab-cli peak table (FILE... | --traces PATH...) (--auto | --windows PATH) [--with-table] [--columns sn,fig,quality,state,auto] [--max-shift MIN] [--rt-ref MZ@RT[:S]] [--json]
```

| Argument | Kind | Required |
|---|---|---|
| `FILE...` | path | no |

| Flag | Type | Meaning |
|---|---|---|
| `--traces` | path | traces JSON |
| `--auto` | bool | engine peaks, as JSON |
| `--windows` | path | windows JSON |
| `--with-table` | bool | with --auto: add table |
| `--columns` | string | sn,fig,quality,state,auto |
| `--max-shift` | number | max shift, min |
| `--rt-ref` | string | RT ref: off, auto, id |
| `--sums` | bool | after the windows of each channel a row sum with the sum of their areas |
| `--times` | path | a JSON object {"<sample>": MINUTES or null} that replaces the time point a sample's name carries (null = none); the others keep theirs |
| `--roles` | path | JSON file roles |
| `--background` | string | background SPEC |
| `--ions` | bool | also in ions |
| `--scan-type` | string | scan type |
| `--set` | set | NAME=VALUE |
| `--out` | path | output file |
| `--shifts` | bool | instead of the table, where the FIRST window lands in the other samples, as JSON [{"file", "tr", "a", "b", "shift", "found_shift", "origin", "shape", "shape_points"}] (the bytes of the page's api/manfollow); found_shift = the shift the apex search found (null without a peak), also when --max-shift refused it (shift 0, origin too_far) |
| `--params` | path | Pipeline numbers |

Output: Csv. With `--json`: JSON.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable), 8 (input still being written).

See also: `chrom.transitions`, [`peak auto-lr`](#peak-auto-lr), `trace xic`, `quant.curve`.
