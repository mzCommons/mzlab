# `mol`: command reference

Structures: labels, checks, drawings and searches.

Generated from `mzlab-cli commands --json mol`. Every command also has `--json` and `--help`; the [overview](reference.md) lists the families.

## `mol label`

Formula, charge, masses.

```
mzlab-cli mol label REQUEST.json|-
```

| Argument | Kind | Required |
|---|---|---|
| `REQUEST.json` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--out` | path | output file |

Output: JSON, schema `label/1`.

Exit codes: 0 (ok), 2 (usage), 4 (input missing or unreadable), 6 (output write or external source failure).

## `mol anal`

Mass, mass %, isotopes.

```
mzlab-cli mol anal REQUEST.json|-
```

| Argument | Kind | Required |
|---|---|---|
| `REQUEST.json` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--out` | path | output file |

Output: JSON, schema `analysis/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable), 6 (output write or external source failure).

## `mol check`

Drawing faults.

```
mzlab-cli mol check REQUEST.json|-
```

| Argument | Kind | Required |
|---|---|---|
| `REQUEST.json` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--out` | path | output file |

Output: JSON, schema `check/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable), 6 (output write or external source failure).

## `mol cip`

R/S and E/Z of a drawing.

```
mzlab-cli mol cip REQUEST.json|-
```

| Argument | Kind | Required |
|---|---|---|
| `REQUEST.json` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--out` | path | output file |

Output: JSON, schema `cip/1`.

Exit codes: 0 (ok), 2 (usage), 4 (input missing or unreadable), 6 (output write or external source failure).

## `mol fukui`

Fukui indices.

```
mzlab-cli mol fukui REQUEST.json|-
```

| Argument | Kind | Required |
|---|---|---|
| `REQUEST.json` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--out` | path | output file |

Output: JSON, schema `fukui-fixed/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable), 6 (output write or external source failure).

## `mol measure`

LogP, TPSA, H-bonds, rotors.

```
mzlab-cli mol measure REQUEST.json|-
```

| Argument | Kind | Required |
|---|---|---|
| `REQUEST.json` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--out` | path | output file |

Output: JSON, schema `descriptors/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable), 6 (output write or external source failure).

## `mol parent`

Parent card.

```
mzlab-cli mol parent SPEC [--set NAME=VALUE...]
```

| Argument | Kind | Required |
|---|---|---|
| `SPEC` | value | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--set` | set | NAME=VALUE |
| `--card` | path | parent/1 card |
| `--ms2` | path | MS2 mzML |
| `--scan` | string | scan number |
| `--sample` | string | ids: 1,3,5 or 2-4 |
| `--out` | path | output file |

Output: Text, schema `parent/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable), 5 (selector not found), 6 (output write or external source failure).

See also: [`mol draw`](#mol-draw), `ion mz`, [`mol measure`](#mol-measure).

## `mol parent-ms2`

Card MS2 check.

```
mzlab-cli mol parent-ms2 FILE [--scan N] [--card CARD]
```

| Argument | Kind | Required |
|---|---|---|
| `FILE` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--scan` | string | scan number |
| `--card` | string | parent/1 card |
| `--sample` | string | ids: 1,3,5 or 2-4 |
| `--out` | path | output file |

Output: Text, schema `parentms2/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable), 5 (selector not found), 6 (output write or external source failure).

See also: [`mol parent`](#mol-parent), `spectrum get`.

## `mol hilite`

Evidence atom colors.

```
mzlab-cli mol hilite REQUEST.json|-
```

| Argument | Kind | Required |
|---|---|---|
| `REQUEST.json` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--out` | path | output file |

Output: JSON, schema `highlight/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable), 6 (output write or external source failure).

## `mol frag-atoms`

Atoms behind MS2 peaks.

```
mzlab-cli mol frag-atoms REQUEST.json|-
```

| Argument | Kind | Required |
|---|---|---|
| `REQUEST.json` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--out` | path | output file |

Output: JSON, schema `frag-atoms/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable), 6 (output write or external source failure).

## `mol biot`

BioTransformer list.

```
mzlab-cli mol biot SPEC|OUT.csv
```

| Argument | Kind | Required |
|---|---|---|
| `SPEC\|OUT.csv` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--out` | path | output file |

Output: Text. With `--json`: JSON.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable), 6 (output write or external source failure).

See also: `tp.generate`, [`mol parent`](#mol-parent), [`mol link`](#mol-link).

## `mol sel`

Masses, atoms, rings.

```
mzlab-cli mol sel REQUEST.json|-
```

| Argument | Kind | Required |
|---|---|---|
| `REQUEST.json` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--out` | path | output file |

Output: JSON, schema `selection/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable), 6 (output write or external source failure).

## `mol ecosar`

ECOSAR input, results.

```
mzlab-cli mol ecosar STRUCTURES.csv [--read OUT.csv] [--table T.csv]
```

| Argument | Kind | Required |
|---|---|---|
| `STRUCTURES.csv` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--read` | string | result file |
| `--table` | string | feature table |
| `--out` | path | output file |
| `--id` | string | step or channel id |

Output: Text. With `--json`: JSON.

Exit codes: 0 (ok), 2 (usage), 4 (input missing or unreadable), 6 (output write or external source failure).

See also: [`mol parent`](#mol-parent), `table row`, [`mol biot`](#mol-biot).

## `mol baseline`

Floor of aquatic toxicity.

```
mzlab-cli mol baseline STRUCTURES.csv [--table T.csv]
```

| Argument | Kind | Required |
|---|---|---|
| `STRUCTURES.csv` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--table` | string | feature table |
| `--id` | string | step or channel id |
| `--out` | path | output file |

Output: Text, schema `baseline/1`.

Exit codes: 0 (ok), 2 (usage), 4 (input missing or unreadable), 6 (output write or external source failure).

## `mol link`

Database URLs.

```
mzlab-cli mol link REQUEST.json|-
```

| Argument | Kind | Required |
|---|---|---|
| `REQUEST.json` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--out` | path | output file |

Output: JSON, schema `link/1`.

Exit codes: 0 (ok), 2 (usage), 4 (input missing or unreadable), 6 (output write or external source failure).

## `mol draw`

Drawing formats.

```
mzlab-cli mol draw SPEC [--format molfile|scene|ket|cdxml|svg|png] [--set NAME=VALUE...]
```

| Argument | Kind | Required |
|---|---|---|
| `SPEC` | value | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--format` | molfile\|scene\|ket\|cdxml\|svg\|png | format |
| `--set` | set | NAME=VALUE |
| `--out` | path | output file |

Output: Text. With `--json`: JSON.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable), 5 (selector not found), 6 (output write or external source failure).

See also: `structure.render`, `tp.network`, [`mol export`](#mol-export).

## `mol export`

.mol or .sdf file.

```
mzlab-cli mol export MOLFILE|-
```

| Argument | Kind | Required |
|---|---|---|
| `MOLFILE` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--set` | set | NAME=VALUE |
| `--out` | path | output file |

Output: Text.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable), 6 (output write or external source failure).

## `mol open`

Editor text of a file.

```
mzlab-cli mol open FILE|- [--check]
```

| Argument | Kind | Required |
|---|---|---|
| `FILE` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--check` | bool | exit 1 if changed |
| `--out` | path | output file |

Output: JSON, schema `open/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable), 6 (output write or external source failure).

## `mol cut`

Bond-cut pieces.

```
mzlab-cli mol cut MOLFILE|- --set bonds=A-B[,...] [--set NAME=VALUE...]
```

| Argument | Kind | Required |
|---|---|---|
| `MOLFILE` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--set` | set | NAME=VALUE |
| `--out` | path | output file |

Output: JSON, schema `cut/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable), 6 (output write or external source failure).

## `mol mech`

Arrow check.

```
mzlab-cli mol mech REQUEST.json|-
```

| Argument | Kind | Required |
|---|---|---|
| `REQUEST.json` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--out` | path | output file |

Output: JSON, schema `mechanism/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable), 6 (output write or external source failure).

## `mol find`

Find a compound.

```
mzlab-cli mol find QUERY [--db FILE]
```

| Argument | Kind | Required |
|---|---|---|
| `QUERY` | value | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--db` | path | catalog CSV |
| `--user` | path | molecules/1 or CSV |
| `--set` | set | NAME=VALUE |
| `--out` | path | output file |

Output: JSON, schema `mol-find/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable), 6 (output write or external source failure).

See also: [`mol search`](#mol-search), `ion mz`, [`mol label`](#mol-label).

## `mol search`

Substructures.

```
mzlab-cli mol search --sub QUERY TARGET...
```

| Argument | Kind | Required |
|---|---|---|
| `TARGET...` | value | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--sub` | string | substructure |
| `--set` | set | NAME=VALUE |
| `--out` | path | output file |
| `--db` | list | catalog CSV |

Output: JSON.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable), 6 (output write or external source failure).
