# `ms2`: command reference

Formulas of the peaks of an MS2 spectrum and the losses against a reference.

Generated from `mzlab-cli commands --json ms2`. Every command also has `--json` and `--help`; the [overview](reference.md) lists the families.

## `ms2 annotate`

MS2 peak formulas.

```
mzlab-cli ms2 annotate (FORMULA --spectrum FILE|- [--adduct A] | --request F)
```

| Argument | Kind | Required |
|---|---|---|
| `FORMULA` | value | no |

| Flag | Type | Meaning |
|---|---|---|
| `--spectrum` | path | peaks file |
| `--adduct` | string | adduct/shift |
| `--request` | string | request |
| `--tol` | string | tolerance (default: the one of --res; else the one of the analyzer: FTMS 5 ppm, TOFMS and ASTMS 10 ppm, ITMS, TQMS, SQMS and QQQ 300 mDa; else 5 ppm) |
| `--unit` | ppm\|mda | ppm (default) or mda, the unit of --tol |
| `--res` | hr\|lr | hr (5 ppm) or lr (300 mDa): the tolerance when --tol is not given |
| `--analyzer` | string | the analyzer of the spectrum, as `mzlab-cli spectrum get` names it (default: the one in the spectrum/1 document of --spectrum) |
| `--max` | string | candidates per peak, 1 to 20 (5) |
| `--elements` | string | limits on the fragments, `C:1-20,N:0-2,Cl:0` (a fragment never has more atoms than the precursor) |
| `--dbe` | string | DBE window of the fragment ions (-0.5,100); SF5- and OSF5- pass 2 below it |
| `--ee` | all\|even\|odd | electron parity of the fragments: all (default), even or odd |
| `--sn` | string | a peak under N x the median intensity is noise (0 = off) |
| `--minrel` | string | a peak under P % of the base peak is noise (0 = off) |
| `--ref` | string | the reference of the losses: precursor (default), index=I (the I-th peak, from 0) or mz=X (the nearest peak within 0.5 Da) |
| `--ref-formula` | string | the ion formula of the reference when it is a peak (default: its best candidate) |
| `--tag` | string | written back in the answer as a string |
| `--out` | path | write there instead of the standard output |

Output: JSON, schema `ms2-annot/1`.

Exit codes: 0 (ok), 2 (usage), 4 (input missing or unreadable), 6 (output write or external source failure).

## `ms2 checks`

Purity.

```
mzlab-cli ms2 checks (MZ --ms1 FILE|- | --request F)
```

| Argument | Kind | Required |
|---|---|---|
| `MZ` | value | no |

| Flag | Type | Meaning |
|---|---|---|
| `--ms1` | path | ms1 |
| `--request` | string | request |
| `--out` | path | output |

Output: JSON, schema `querychecks/1`.

Exit codes: 0 (ok), 2 (usage), 4 (input missing or unreadable), 6 (output write or external source failure).
