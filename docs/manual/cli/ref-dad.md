# `dad`: command reference

UV (diode array) data: spectra, traces and their link to the MS.

Generated from `mzlab-cli commands --json dad`. Every command also has `--json` and `--help`; the [overview](reference.md) lists the families.

## `dad subtract`

DAD matrix A minus B.

```
mzlab-cli dad subtract FILE ...
```

| Argument | Kind | Required |
|---|---|---|
| `FILE` | path | yes |
| `......` | rest | no |

| Flag | Type | Meaning |
|---|---|---|
| `--view` | report\|map\|spectrum\|trace | what to show |
| `--scale` | string | blank scale |
| `--shift` | string | estimate the shift of B from the two total traces (cross-correlation, refined below one step); the answer's `sub.align` gives it with its correlation, search range and window, and stderr logs it. A number is minutes: B is read at t - shift (positive moves B later) |
| `--rt` | string | min: A,B or A |
| `--nm` | string | wavelength(s), nm |

Output: JSON.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable), 5 (selector not found).

## `dad spectrum`

UV spectrum at a time.

```
mzlab-cli dad spectrum FILE ...
```

| Argument | Kind | Required |
|---|---|---|
| `FILE` | path | yes |
| `......` | rest | no |

| Flag | Type | Meaning |
|---|---|---|
| `--rt` | string | min: A,B or A |
| `--minus` | string | blank to subtract |
| `--scale` | string | blank scale |
| `--shift` | string | estimate the shift of B from the two total traces (cross-correlation, refined below one step); the answer's `sub.align` gives it with its correlation, search range and window, and stderr logs it. A number is minutes: B is read at t - shift (positive moves B later) |

Output: JSON.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable), 5 (selector not found).

## `dad trace`

UV trace at a wavelength.

```
mzlab-cli dad trace FILE ...
```

| Argument | Kind | Required |
|---|---|---|
| `FILE` | path | yes |
| `......` | rest | no |

| Flag | Type | Meaning |
|---|---|---|
| `--nm` | string | wavelength(s), nm |
| `--minus` | string | blank to subtract |
| `--scale` | string | blank scale |
| `--shift` | string | estimate the shift of B from the two total traces (cross-correlation, refined below one step); the answer's `sub.align` gives it with its correlation, search range and window, and stderr logs it. A number is minutes: B is read at t - shift (positive moves B later) |
| `--format` | json\|csv | see usage line |

Output: JSON.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable), 5 (selector not found).

## `dad ms-at`

MS linked to a DAD time.

```
mzlab-cli dad ms-at FILE ...
```

| Argument | Kind | Required |
|---|---|---|
| `FILE` | path | yes |
| `......` | rest | no |

| Flag | Type | Meaning |
|---|---|---|
| `--rt` | string | min: A,B or A |
| `--offset` | string | m/z offset |
| `--level` | string | MS level |

Output: JSON.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable), 5 (selector not found).

## `dad delay`

DAD-to-MS delay.

```
mzlab-cli dad delay FILE ...
```

| Argument | Kind | Required |
|---|---|---|
| `FILE` | path | yes |
| `......` | rest | no |

Output: JSON, schema `dad-delay/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable), 5 (selector not found).

See also: [`dad peaks`](#dad-peaks), [`dad ms-at`](#dad-ms-at), `file convert`.

## `dad peaks`

UV peaks.

```
mzlab-cli dad peaks FILE ...
```

| Argument | Kind | Required |
|---|---|---|
| `FILE` | path | yes |
| `......` | rest | no |

| Flag | Type | Meaning |
|---|---|---|
| `--nm` | string | wavelength(s), nm |
| `--top` | string | by net, 0 all |
| `--offset` | string | m/z offset |
| `--level` | string | MS level |
| `--format` | json\|csv | see usage line |

Output: JSON.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable), 5 (selector not found).

## `dad purity`

UV peak purity.

```
mzlab-cli dad purity FILE --rt START,END ...
```

| Argument | Kind | Required |
|---|---|---|
| `FILE` | path | yes |
| `......` | rest | no |

| Flag | Type | Meaning |
|---|---|---|
| `--rt` | string | min: A,B or A |
| `--nm` | string | wavelength(s), nm |
| `--set` | set | NAME=VALUE |

Output: JSON, schema `dad-purity/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable), 5 (selector not found).

See also: [`dad peaks`](#dad-peaks), [`dad spectrum`](#dad-spectrum), [`dad delay`](#dad-delay).
