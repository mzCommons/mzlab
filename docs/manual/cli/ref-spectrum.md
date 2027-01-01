# `spectrum`: command reference

Single spectra, their comparison and export.

Generated from `mzlab-cli commands --json spectrum`. Every command also has `--json` and `--help`; the [overview](reference.md) lists the families.

## `spectrum get`

One spectrum.

```
mzlab-cli spectrum get FILE (--rt MIN | --rt A,B | --scan NO) [--ms-level N] [--id CHANNEL] [--sample ID] [--sum] [--fill-ms T] [--minus FILE] [--minus-sample ID] [--minus-rt A,B] [--bin nominal|0.1 [--mz-offset OFF]] [--deconvolve] [--format json|csv] [--out PATH]
```

| Argument | Kind | Required |
|---|---|---|
| `FILE` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--rt` | string | min: A,B or A |
| `--scan` | string | scan |
| `--ms-level` | string | MS level (1) |
| `--id` | string | step/channel id |
| `--sample` | string | ids: 1,3 or 2-4 |
| `--sum` | bool | sum |
| `--fill-ms` | string | time, ms |
| `--minus` | path | blank file |
| `--minus-sample` | string | blank |
| `--minus-rt` | string | blank RT, min |
| `--bin` | string | bin |
| `--mz-offset` | string | Da\|auto:MZ[@RT] |
| `--deconvolve` | bool | z to mass |
| `--format` | json\|csv | format |
| `--out` | path | output |
| `--precursor` | string | precursor |
| `--polarity` | string | polarity |
| `--peak` | string | auto: window apex |
| `--set` | set | NAME=VALUE |
| `--profile` | bool | one scan: add `profile` {mz, intensity}, the profile points a Thermo .raw keeps beside its centroids (null if none) |

Output: JSON, schema `spectrum/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable), 5 (selector not found), 6 (output write or external source failure).

See also: [`spectrum list`](#spectrum-list), `raw xic`, `spectra.centroid`.

## `spectrum compare`

MS2 cosine.

```
mzlab-cli spectrum compare FILE [FILE_B] (--a-rt MIN|A,B | --a-scan NO) (--b-rt MIN|A,B | --b-scan NO) [--a-precursor MZ] [--b-precursor MZ] [--a-mz-offset OFF] [--b-mz-offset OFF] [--set tol=DA]
```

| Argument | Kind | Required |
|---|---|---|
| `FILE` | path | yes |
| `FILE_B` | path | no |

| Flag | Type | Meaning |
|---|---|---|
| `--a-rt` | string | A: min or A,B |
| `--a-scan` | string | a-scan |
| `--b-rt` | string | B: min or A,B |
| `--b-scan` | string | b-scan |
| `--a-precursor` | string | a-precursor |
| `--b-precursor` | string | b-precursor |
| `--a-mz-offset` | string | A: DA\|auto:MZ |
| `--b-mz-offset` | string | B: DA\|auto:MZ |
| `--set` | set | NAME=VALUE |
| `--a-sample` | string | A: sample id |
| `--b-sample` | string | B: sample id |
| `--ms-level` | string | MS level (1) |
| `--polarity` | string | polarity |
| `--out` | path | output |

Output: JSON, schema `spectrum-compare/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable), 5 (selector not found), 6 (output write or external source failure).

See also: [`spectrum get`](#spectrum-get), [`spectrum list`](#spectrum-list), `spectra.match`.

## `spectrum residual`

MS2 minus reference.

```
mzlab-cli spectrum residual FILE [FILE_B] (--a-rt MIN|A,B | --a-scan NO) (--b-rt MIN|A,B | --b-scan NO) [--a-precursor MZ] [--b-precursor MZ] [--set N=V]
```

| Argument | Kind | Required |
|---|---|---|
| `FILE` | path | yes |
| `FILE_B` | path | no |

| Flag | Type | Meaning |
|---|---|---|
| `--a-rt` | string | A: min or A,B |
| `--a-scan` | string | a-scan |
| `--b-rt` | string | B: min or A,B |
| `--b-scan` | string | b-scan |
| `--a-precursor` | string | a-precursor |
| `--b-precursor` | string | b-precursor |
| `--set` | set | NAME=VALUE |
| `--a-mz-offset` | string | A: DA\|auto:MZ |
| `--b-mz-offset` | string | B: DA\|auto:MZ |
| `--a-sample` | string | A: sample id |
| `--b-sample` | string | B: sample id |
| `--ms-level` | string | MS level (1) |
| `--polarity` | string | polarity |
| `--out` | path | output |

Output: JSON, schema `residual/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable), 5 (selector not found), 6 (output write or external source failure).

See also: [`spectrum compare`](#spectrum-compare), [`spectrum get`](#spectrum-get), `spectra.match`.

## `spectrum match`

MS2 library match.

```
mzlab-cli spectrum match FILE (--rt MIN | --scan NO) --lib PATH... [--set tol=10,tol_unit=ppm,frag_da=0.01,top=15,analogs=false]
```

| Argument | Kind | Required |
|---|---|---|
| `FILE` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--rt` | string | min: A,B or A |
| `--scan` | string | scan |
| `--lib` | path | .mzlib or folder |
| `--set` | set | NAME=VALUE |
| `--precursor` | string | precursor |
| `--ms-level` | string | MS level (1) |
| `--sample` | string | ids: 1,3 or 2-4 |
| `--polarity` | string | polarity |
| `--mode` | exact\|analog | exact (default): the identity window; analog: only spectra of a shifted precursor, ranked by the modified cosine, each with `delta_formula` |
| `--contaminants` | path | the site's `static/contaminanti/chiavi.json` (contaminants/1): a compound in it carries `contaminant` {classes, level}; nothing is hidden or reordered. `--set contaminant_entropy_min=N` (default 0.75) and `contaminant_peaks_min=N` (default 3) set the cut of `level`; analog and EI searches give no level |
| `--blank` | path | blank |
| `--alkanes` | path | series or run |
| `--out` | path | output |
| `--spectrum` | path | peaks file |

Output: JSON, schema `libmatch/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable), 5 (selector not found), 6 (output write or external source failure).

## `spectrum export`

Export.

```
mzlab-cli spectrum export FILE [--format mgf|msp|massbank|sirius]
```

| Argument | Kind | Required |
|---|---|---|
| `FILE` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--format` | mgf\|msp\|massbank\|sirius | format |
| `--rt` | string | min: A,B or A |
| `--precursor` | string | precursor |
| `--scan` | string | scan |
| `--ms-level` | string | MS level (1) |
| `--sample` | string | ids: 1,3 or 2-4 |
| `--polarity` | string | polarity |
| `--adduct` | string | adduct/shift |
| `--set` | set | NAME=VALUE |
| `--out` | path | output |
| `--spectrum` | path | peaks file |
| `--options` | bool | the spectrum-export-options/1 document (always JSON): formats, adducts, and the MassBank instrument type the analyzers of FILE suggest |

Output: Text. With `--json`: JSON.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable).

## `spectrum list`

Scan list.

```
mzlab-cli spectrum list FILE [--ms-level N] [--id CHANNEL] [--node ID] [--precursor-tol T] [--merge-energies] [--sample ID] [--format json|csv] [--out PATH]
```

| Argument | Kind | Required |
|---|---|---|
| `FILE` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--ms-level` | string | MS level (1) |
| `--id` | string | step/channel id |
| `--node` | string | full MSn path |
| `--precursor-tol` | string | nom\|Da\|Nppm |
| `--merge-energies` | bool | join energies |
| `--sample` | string | ids: 1,3 or 2-4 |
| `--format` | json\|csv | format |
| `--out` | path | output |

Output: JSON, schema `scanlist/1`.

Exit codes: 0 (ok), 2 (usage), 4 (input missing or unreadable), 5 (selector not found), 6 (output write or external source failure).

## `spectrum injections`

FIA injections.

```
mzlab-cli spectrum injections FILE [--ms-level N] [--precursor MZ] [--sample ID] [--out PATH]
```

| Argument | Kind | Required |
|---|---|---|
| `FILE` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--ms-level` | string | MS level (1) |
| `--precursor` | string | precursor |
| `--sample` | string | ids: 1,3 or 2-4 |
| `--out` | path | output |

Output: JSON, schema `spectrum-injections/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable), 5 (selector not found), 6 (output write or external source failure).

See also: [`spectrum ions`](#spectrum-ions), [`spectrum get`](#spectrum-get), `file info`.

## `spectrum ions`

Mean ions.

```
mzlab-cli spectrum ions FILE [--rt A,B | --injection N] [--ms-level N] [--precursor MZ] [--min-rel PCT] [--sample ID] [--format json|csv] [--out PATH]
```

| Argument | Kind | Required |
|---|---|---|
| `FILE` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--rt` | string | min: A,B or A |
| `--injection` | string | plug number |
| `--ms-level` | string | MS level (1) |
| `--precursor` | string | precursor |
| `--min-rel` | string | lowest % |
| `--sample` | string | ids: 1,3 or 2-4 |
| `--format` | json\|csv | format |
| `--out` | path | output |
| `--minus-rt` | string | blank RT, min |

Output: JSON, schema `spectrum-ions/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable), 5 (selector not found), 6 (output write or external source failure).

See also: [`spectrum get`](#spectrum-get), `ion match`, `features`.

## `spectrum header`

Scan header.

```
mzlab-cli spectrum header FILE (--scan NO | --rt MIN) [--ms-level N] [--id CHANNEL] [--sample ID] [--resolutions] [--out PATH]
```

| Argument | Kind | Required |
|---|---|---|
| `FILE` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--scan` | string | scan |
| `--rt` | string | min: A,B or A |
| `--ms-level` | string | MS level (1) |
| `--id` | string | step/channel id |
| `--sample` | string | ids: 1,3 or 2-4 |
| `--resolutions` | bool | resolutions |
| `--out` | path | output |

Output: JSON, schema `scaninfo/1`.

Exit codes: 0 (ok), 2 (usage), 4 (input missing or unreadable), 5 (selector not found), 6 (output write or external source failure).

See also: [`spectrum get`](#spectrum-get), [`spectrum list`](#spectrum-list), `raw info`.

## `spectrum dda-window`

MS2 in a window.

```
mzlab-cli spectrum dda-window FILE --from MIN --to MIN
```

| Argument | Kind | Required |
|---|---|---|
| `FILE` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--from` | number | start |
| `--to` | number | end |
| `--set` | set | NAME=VALUE |
| `--out` | path | output |

Output: JSON.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable).

## `spectrum link`

Link MS2.

```
mzlab-cli spectrum link DECISIONS --row N --file F --precursor MZ [--unlink]
```

| Argument | Kind | Required |
|---|---|---|
| `DECISIONS` | value | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--row` | string | row |
| `--file` | string | file |
| `--precursor` | string | precursor |
| `--unlink` | bool | unlink |
| `--ce` | string | CE, eV |
| `--rt` | string | min: A,B or A |
| `--note` | string | note |
| `--out` | path | output |

Output: JSON, schema `ms2links/1`.

Exit codes: 0 (ok), 2 (usage), 4 (input missing or unreadable), 6 (output write or external source failure).

See also: `features.ms2_link`.
