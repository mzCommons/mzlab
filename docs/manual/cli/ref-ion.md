# `ion`: command reference

Masses, isotope patterns and formulas.

Generated from `mzlab-cli commands --json ion`. Every command also has `--json` and `--help`; the [overview](reference.md) lists the families.

## `ion mz`

Ion m/z, shift.

```
mzlab-cli ion mz TEXT [--adduct A]
```

| Argument | Kind | Required |
|---|---|---|
| `TEXT` | value | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--adduct` | string | adduct or shift |
| `--out` | path | output |

Output: JSON, schema `ion_mz/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 6 (output write or external source failure).

## `ion ccs`

CCS or 1/K0.

```
mzlab-cli ion ccs MZ --set z=N,k0=V|ccs=A
```

| Argument | Kind | Required |
|---|---|---|
| `MZ` | value | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--set` | set | NAME=VALUE |
| `--out` | path | output |

Output: Text, schema `ccs/1`.

Exit codes: 0 (ok), 2 (usage), 6 (output write or external source failure).

## `ion peptide`

Peptide ions.

```
mzlab-cli ion peptide TEXT ...
```

| Argument | Kind | Required |
|---|---|---|
| `TEXT` | value | yes |
| `......` | rest | no |

| Flag | Type | Meaning |
|---|---|---|
| `--set` | set | NAME=VALUE |
| `--format` | json\|csv | format |
| `--out` | path | output |

Output: JSON, schema `peptide/1`.

Exit codes: 0 (ok), 2 (usage), 6 (output write or external source failure).

See also: [`ion pattern`](#ion-pattern), `spectrum get`, [`ion match`](#ion-match).

## `ion pattern`

Isotope pattern.

```
mzlab-cli ion pattern FORMULA ADDUCT [--mass MZ]
```

| Argument | Kind | Required |
|---|---|---|
| `FORMULA` | value | yes |
| `ADDUCT` | value | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--mass` | string | whole-ion m/z |
| `--out` | path | output |

Output: JSON, schema `ion_pattern/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 6 (output write or external source failure).

See also: `features.group`, [`ion mz`](#ion-mz).

## `ion simulate`

Synthetic isotope spectrum.

```
mzlab-cli ion simulate FILE.json|- [--out PATH]
```

| Argument | Kind | Required |
|---|---|---|
| `FILE.json` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--out` | path | output |

Output: JSON, schema `isotope-simulation/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable), 6 (output write or external source failure).

See also: [`ion pattern`](#ion-pattern), [`ion fit`](#ion-fit).

## `ion fit`

Pattern vs spectrum.

```
mzlab-cli ion fit SPEC.json|- [--set N=V,...]
```

| Argument | Kind | Required |
|---|---|---|
| `SPEC.json` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--set` | set | NAME=VALUE |

Output: JSON, schema `iso-fit/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable).

See also: [`ion pattern`](#ion-pattern), `spectrum get`, `raw isotopes`.

## `ion formula`

Formulas of an m/z.

```
mzlab-cli ion formula MZ
```

| Argument | Kind | Required |
|---|---|---|
| `MZ` | value | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--spectrum` | path | peaks file |
| `--ms2` | path | MS2 mzML |
| `--set` | set | NAME=VALUE |
| `--out` | path | output |

Output: JSON.

Exit codes: 0 (ok), 2 (usage), 4 (input missing or unreadable), 6 (output write or external source failure).

See also: [`ion pattern`](#ion-pattern), `raw isotopes`.

## `ion glycan`

Glycans of an m/z.

```
mzlab-cli ion glycan (MZ [--spectrum FILE|-] [--set N=V...] | --request F)
```

| Argument | Kind | Required |
|---|---|---|
| `MZ` | value | no |

| Flag | Type | Meaning |
|---|---|---|
| `--spectrum` | path | peaks file |
| `--set` | set | NAME=VALUE |
| `--request` | string | JSON |
| `--out` | path | output |

Output: JSON, schema `glycan/1`.

Exit codes: 0 (ok), 2 (usage), 4 (input missing or unreadable), 6 (output write or external source failure).

See also: [`ion formula`](#ion-formula), `ms2 annotate`.

## `ion read`

Reads text or rows.

```
mzlab-cli ion read TEXT [--set N=V...]
```

| Argument | Kind | Required |
|---|---|---|
| `TEXT` | value | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--set` | set | NAME=VALUE |
| `--out` | path | output |
| `--rows` | path | row ids |
| `--format` | json\|csv | format |

Output: JSON, schema `read/1`.

Exit codes: 0 (ok), 2 (usage), 4 (input missing or unreadable), 6 (output write or external source failure).

## `ion match`

What X may be.

```
mzlab-cli ion match X [--tables F --spectrum F|-] [--set hr=1 z=N]
```

| Argument | Kind | Required |
|---|---|---|
| `X` | value | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--tables` | string | JSON tables |
| `--spectrum` | string | peaks file |
| `--set` | set | NAME=VALUE |
| `--traces` | path | JSON |
| `--out` | path | output |

Output: JSON, schema `mz-match/1`.

Exit codes: 0 (ok), 2 (usage), 4 (input missing or unreadable), 6 (output write or external source failure).

See also: `features.group`, `features.companions`, [`ion mz`](#ion-mz).

## `ion elements`

Periodic table.

```
mzlab-cli ion elements
```

| Flag | Type | Meaning |
|---|---|---|
| `--out` | path | output |

Output: Text, schema `elements/1`.

Exit codes: 0 (ok), 2 (usage), 6 (output write or external source failure).
