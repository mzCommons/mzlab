# `peak`: command reference

Peak detection, limits, areas and signal-to-noise.

Generated from `mzlab-cli commands --json peak`. Every command also has `--json` and `--help`; the [overview](reference.md) lists the families.

## `peak auto`

HR peaks.

```
mzlab-cli peak auto TRACE.csv|- [--from MIN --to MIN] [--baseline zero|edges|line] [--set N=V...]
```

| Argument | Kind | Required |
|---|---|---|
| `TRACE.csv` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--from` | number | start |
| `--to` | number | end |
| `--baseline` | zero\|edges\|line | baseline |
| `--set` | set | NAME=VALUE |
| `--area-unit` | s\|min | s = counts x s (default, as peak area), min = counts x min (the old unit) |

Output: JSON, schema `peak-auto/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable).

See also: `features`, `features.detect`, [`peak auto-lr`](#peak-auto-lr).

## `peak auto-lr`

SIM/MRM peaks.

```
mzlab-cli peak auto-lr TRACE.csv|- [--from MIN --to MIN] [--split drop|valley] [--set N=V...]
```

| Argument | Kind | Required |
|---|---|---|
| `TRACE.csv` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--from` | number | start |
| `--to` | number | end |
| `--split` | drop\|valley | split |
| `--set` | set | NAME=VALUE |
| `--area-unit` | s\|min | s = counts x s (default, as peak area), min = counts x min |

Output: JSON, schema `peak-auto-lr/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable).

See also: `quant targets`, [`peak table`](#peak-table), `chrom.transitions`.

## `peak noise`

Noise floor, S/N.

```
mzlab-cli peak noise TRACE.csv|- [--rt A,B] [--set N=V...] [--ions] [--scan-type K]
```

| Argument | Kind | Required |
|---|---|---|
| `TRACE.csv` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--rt` | string | min: A,B or A |
| `--set` | set | NAME=VALUE |
| `--ions` | bool | also in ions |
| `--scan-type` | string | scan-type |

Output: JSON, schema `noise-floor/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable).

See also: `trace xic`, `raw xic`, [`peak table`](#peak-table).

## `peak candidates`

Real-elution peaks.

```
mzlab-cli peak candidates TRACE.csv|- [--set N=V...]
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

## `peak alkanes`

N-alkane series.

```
mzlab-cli peak alkanes FILE [--first N] [--method linear|log] [--t0 MIN] [--sample ID] [--out PATH]
```

| Argument | Kind | Required |
|---|---|---|
| `FILE` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--first` | int | first carbon |
| `--method` | linear\|log | index formula |
| `--t0` | number | dead time, min |
| `--sample` | string | ids: 1,3 or 2-4 |
| `--out` | path | output |

Output: JSON, schema `ri-ladder/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable), 5 (selector not found), 6 (output write or external source failure).

See also: [`peak table`](#peak-table), `spectrum match`.

## `peak qc`

Control ion.

```
mzlab-cli peak qc FILE... --mz M --rt MIN [--win MIN] [--ppm P | --da D] [--roles R,...] [--ratio] [--thr T] [--ms-level N] [--sample LIST] [--out PATH]
```

| Argument | Kind | Required |
|---|---|---|
| `FILE...` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--mz` | string | m/z |
| `--rt` | string | min: A,B or A |
| `--win` | string | half RT window |
| `--ppm` | string | ppm |
| `--da` | string | Da |
| `--roles` | string | roles |
| `--ratio` | bool | over the blanks |
| `--thr` | string | least ratio |
| `--ms-level` | string | MS level (1) |
| `--sample` | list | ids: 1,3 or 2-4 |
| `--out` | path | output |

Output: JSON, schema `qaqc/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 3 (plan, schema or integrity), 4 (input missing or unreadable), 5 (selector not found), 6 (output write or external source failure).

Exit 3 also means a file was read only in part: the answer is still whole (on stdout, or in the file given to `--out`, with the warning on stderr).

See also: [`peak table`](#peak-table), `raw masscal`, `quant targets`.

## `peak edges`

Peak limits.

```
mzlab-cli peak edges TRACE.csv|- --at MIN [--noise mad|rms|manual] [--set N=V...]
```

| Argument | Kind | Required |
|---|---|---|
| `TRACE.csv` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--at` | number | RT |
| `--noise` | mad\|rms\|manual | noise |
| `--set` | set | NAME=VALUE |
| `--ref` | string | ref columns |
| `--mrm` | bool | the trace is an MRM transition |

Output: JSON.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable).

See also: [`peak area`](#peak-area), [`peak auto-lr`](#peak-auto-lr), [`peak table`](#peak-table).

## `peak area`

One peak.

```
mzlab-cli peak area TRACE.csv|- --from MIN --to MIN [--baseline zero|edges|line] [--blank B.csv...] [--set N=V...]
```

| Argument | Kind | Required |
|---|---|---|
| `TRACE.csv` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--from` | number | start |
| `--to` | number | end |
| `--baseline` | zero\|edges\|line | baseline |
| `--blank` | string | blank |
| `--set` | set | NAME=VALUE |

Output: JSON.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable).

See also: [`peak table`](#peak-table).

## `peak window`

Dragged window end.

```
mzlab-cli peak window TRACE.csv|- --end MIN --other MIN (--at MIN | --step N)
```

| Argument | Kind | Required |
|---|---|---|
| `TRACE.csv` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--end` | string | moving end, min |
| `--other` | string | fixed end, min |
| `--at` | number | RT |
| `--step` | string | points |
| `--min` | string | left border, min |
| `--max` | string | right border, min |

Output: JSON.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable).

## `peak split`

Split at valleys.

```
mzlab-cli peak split FILE... --tr J --a MIN --b MIN [--baseline zero|edges|line] [--split auto|MIN,...]
```

| Argument | Kind | Required |
|---|---|---|
| `FILE...` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--tr` | string | tr |
| `--a` | string | start, min |
| `--b` | string | end, min |
| `--baseline` | zero\|edges\|line | baseline |
| `--split` | string | split |
| `--file` | string | file |
| `--line` | string | baseline T0,Y0,T1,Y1 |
| `--depth` | string | depth, fraction |
| `--label` | string | tmt6, itraq8, silac:K8+R10, name |
| `--out` | path | output |

Output: Text.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable).

## `peak table`

Peaks of many files (.xlsx).

```
mzlab-cli peak table (FILE... | --traces PATH...) (--auto | --windows PATH) [--with-table] [--columns sn,fig,quality,state,auto] [--max-shift MIN] [--rt-ref MZ@RT[:S]] [--json] [--out FILE]
```

| Argument | Kind | Required |
|---|---|---|
| `FILE...` | path | no |

| Flag | Type | Meaning |
|---|---|---|
| `--traces` | path | traces |
| `--auto` | bool | engine peaks |
| `--windows` | path | windows |
| `--with-table` | bool | --auto: add table |
| `--columns` | string | columns |
| `--max-shift` | number | shift |
| `--rt-ref` | string | rt-ref |
| `--out` | path | output |
| `--sums` | bool | after the windows of each channel a row sum with the sum of their areas |
| `--times` | path | a JSON object {"<sample>": MINUTES or null} that replaces the time point a sample's name carries (null = none); the others keep theirs |
| `--roles` | path | roles |
| `--alkanes` | path | series or run |
| `--background` | string | SPEC |
| `--ions` | bool | also in ions |
| `--scan-type` | string | scan-type |
| `--set` | set | NAME=VALUE |
| `--shifts` | bool | instead of the table, where the FIRST window lands in the other samples, as JSON [{"file", "tr", "a", "b", "shift", "found_shift", "origin", "shape", "shape_points", "line"}] (the bytes of the page's api/manfollow); found_shift = the shift the apex search found (null without a peak), also when --max-shift refused it (shift 0, origin too_far) |
| `--params` | path | params |

Output: Csv. With `--json`: JSON.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 3 (plan, schema or integrity), 4 (input missing or unreadable), 6 (output write or external source failure), 8 (input still being written).

See also: `chrom.transitions`, [`peak auto-lr`](#peak-auto-lr), `trace xic`, `quant.curve`.
