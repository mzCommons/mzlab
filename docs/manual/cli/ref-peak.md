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
| `--from` | number | start, min |
| `--to` | number | end, min |
| `--baseline` | zero\|edges\|line | mode |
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
| `--from` | number | start, min |
| `--to` | number | end, min |
| `--split` | drop\|valley | rule |
| `--set` | set | NAME=VALUE |
| `--area-unit` | s\|min | s = counts x s (default, as peak area), min = counts x min |

Output: JSON, schema `peak-auto-lr/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable).

See also: `quant targets`, [`peak table`](#peak-table), `chrom.transitions`.

## `peak noise`

One-ion noise floor, S/N.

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
| `--scan-type` | string | type |

Output: JSON, schema `noise-floor/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable).

See also: `trace xic`, `raw xic`, [`peak table`](#peak-table).

## `peak candidates`

Real-elution peaks.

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

## `peak qc`

Control ion along a series.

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
| `--roles` | string | file roles |
| `--ratio` | bool | over the blanks |
| `--thr` | string | least ratio |
| `--ms-level` | string | MS level (1) |
| `--sample` | list | ids: 1,3,5 or 2-4 |
| `--out` | path | output file |

Output: JSON, schema `qaqc/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 3 (plan, schema or integrity), 4 (input missing or unreadable), 5 (selector not found), 6 (output write or external source failure).

Exit 3 also means a file was read only in part: the answer is still whole (on stdout, or in the file given to `--out`, with the warning on stderr).

See also: [`peak table`](#peak-table), `raw masscal`, `quant targets`.

## `peak edges`

Peak limits.

```
mzlab-cli peak edges TRACE.csv|- --at MIN [--noise mad|rms|manual] [--set NAME=VALUE...]
```

| Argument | Kind | Required |
|---|---|---|
| `TRACE.csv` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--at` | number | RT, min |
| `--noise` | mad\|rms\|manual | method |
| `--set` | set | NAME=VALUE |
| `--ref` | string | ref columns |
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
| `--from` | number | start, min |
| `--to` | number | end, min |
| `--baseline` | zero\|edges\|line | mode |
| `--blank` | string | blank |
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
| `--end` | string | moving end, min |
| `--other` | string | fixed end, min |
| `--at` | number | RT, min |
| `--step` | string | points to move |
| `--min` | string | left border, min |
| `--max` | string | right border, min |

Output: JSON.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable).

## `peak split`

Split a peak at valleys.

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
| `--baseline` | zero\|edges\|line | mode |
| `--split` | string | rule |
| `--file` | string | file name |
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
| `--traces` | path | JSON |
| `--auto` | bool | engine peaks |
| `--windows` | path | JSON |
| `--with-table` | bool | --auto: add table |
| `--columns` | string | columns |
| `--max-shift` | number | shift, min |
| `--rt-ref` | string | RT reference |
| `--sums` | bool | after the windows of each channel a row sum with the sum of their areas |
| `--times` | path | a JSON object {"<sample>": MINUTES or null} that replaces the time point a sample's name carries (null = none); the others keep theirs |
| `--roles` | path | file roles |
| `--background` | string | background SPEC |
| `--ions` | bool | also in ions |
| `--scan-type` | string | type |
| `--set` | set | NAME=VALUE |
| `--out` | path | output file |
| `--shifts` | bool | instead of the table, where the FIRST window lands in the other samples, as JSON [{"file", "tr", "a", "b", "shift", "found_shift", "origin", "shape", "shape_points"}] (the bytes of the page's api/manfollow); found_shift = the shift the apex search found (null without a peak), also when --max-shift refused it (shift 0, origin too_far) |
| `--params` | path | numbers |

Output: Csv. With `--json`: JSON.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 3 (plan, schema or integrity), 4 (input missing or unreadable), 8 (input still being written).

See also: `chrom.transitions`, [`peak auto-lr`](#peak-auto-lr), `trace xic`, `quant.curve`.
