# `msn`: command reference

MSn fragmentation graphs, the MSn library and fragmentation rules.

Generated from `mzlab-cli commands --json msn`. Every command also has `--json` and `--help`; the [overview](reference.md) lists the families.

## `msn graph`

Fragment graph.

```
mzlab-cli msn graph FILE.mzML [--formula ION] [--precursor-tol T] [--merge-energies] [--summary] [...]
```

| Argument | Kind | Required |
|---|---|---|
| `FILE.mzML` | path | yes |
| `......` | rest | no |

| Flag | Type | Meaning |
|---|---|---|
| `--formula` | string | formula |
| `--precursor-tol` | string | nom\|Da\|Nppm |
| `--merge-energies` | bool | join energies |
| `--summary` | bool | numbers only |
| `--out` | path | output |
| `--truth` | path | with --summary: paths and formulas expected ({nodes: [{path, formula}]}), counted in the summary |

Output: JSON, schema `msn-graph/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable), 5 (selector not found), 6 (output write or external source failure).

See also: [`msn rules`](#msn-rules), `ion match`.

## `msn complete`

Add nodes.

```
mzlab-cli msn complete GRAPH.json ...
```

| Argument | Kind | Required |
|---|---|---|
| `GRAPH.json` | path | yes |
| `......` | rest | no |

Output: JSON.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable), 6 (output write or external source failure).

## `msn compare`

Compare graphs.

```
mzlab-cli msn compare GRAPH.json GRAPH.json ...
```

| Argument | Kind | Required |
|---|---|---|
| `GRAPH.json` | path | yes |
| `GRAPH.json` | path | yes |
| `......` | rest | no |

Output: JSON.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable), 6 (output write or external source failure).

## `msn figure`

Graph figure.

```
mzlab-cli msn figure GRAPH.json ...
```

| Argument | Kind | Required |
|---|---|---|
| `GRAPH.json` | path | yes |
| `......` | rest | no |

Output: JSON, schema `msn-figures/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable), 6 (output write or external source failure).

## `msn lib add`

Add infusion.

```
mzlab-cli msn lib add LIB.json FILE.mzML --id ID --formula ION [--dry-run]
```

| Argument | Kind | Required |
|---|---|---|
| `LIB.json` | path | yes |
| `FILE.mzML` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--id` | string | step/channel id |
| `--formula` | string | formula |
| `--dry-run` | bool | check only |
| `--out` | path | output |

Output: JSON, schema `msn-lib-op/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable), 6 (output write or external source failure).

## `msn lib build`

Build.

```
mzlab-cli msn lib build MANIFEST.tsv [--dry-run]
```

| Argument | Kind | Required |
|---|---|---|
| `MANIFEST.tsv` | value | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--dry-run` | bool | check only |
| `--dir` | path | files folder |
| `--out` | path | output |

Output: JSON, schema `msn-lib-op/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable), 6 (output write or external source failure).

## `msn lib export`

Spectra.

```
mzlab-cli msn lib export LIB.json
```

| Argument | Kind | Required |
|---|---|---|
| `LIB.json` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--clean` | bool | explained only |
| `--all` | bool | every MS level |
| `--annotate` | bool | annotate peaks |
| `--format` | msp\|massbank | format |
| `--out` | path | output |

Output: Text, schema `msn-lib-export/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable), 6 (output write or external source failure).

## `msn lib search`

Tree search.

```
mzlab-cli msn lib search ...
```

| Argument | Kind | Required |
|---|---|---|
| `......` | rest | no |

| Flag | Type | Meaning |
|---|---|---|
| `--ppm` | string | ppm |
| `--tol` | string | 10ppm or 0.2da |
| `--min-evidence` | string | least evidence |
| `--top` | string | by net, 0 all |
| `--delta` | string | analogues to N Da |
| `--out` | path | output |

Output: JSON, schema `msn-search/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable), 6 (output write or external source failure).

## `msn rules`

Rules vs library.

```
mzlab-cli msn rules RECORD... [--rules] [--decoy SEED]
```

| Argument | Kind | Required |
|---|---|---|
| `RECORD...` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--rules` | bool | rules |
| `--decoy` | int | decoy |
| `--list` | path | list |
| `--smiles` | string | the structure of the record, instead of the one it holds; one record only |
| `--activation` | string | cid (trap type) or hcd (beam type), for a file that does not say (MSP) |
| `--groups` | bool | per loss of the precursor that a cited rule names: the rules with what the structure of the record says of each, and per group whether the structure has it and how many other ions of the spectrum point to it (the numbers behind `msn graph --loss-groups`) |
| `--out` | path | output |

Output: JSON, schema `msn-rules/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable), 6 (output write or external source failure).

## `msn rules sum`

Sum of msn-rules/1.

```
mzlab-cli msn rules sum DOC...
```

| Argument | Kind | Required |
|---|---|---|
| `DOC...` | value | yes |

Output: JSON, schema `msn-rules-sum/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable), 6 (output write or external source failure).

## `msn tree`

Precursor tree.

```
mzlab-cli msn tree FILE [--precursor-tol T] [--merge-energies] [--sample ID] [--out PATH]
```

| Argument | Kind | Required |
|---|---|---|
| `FILE` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--precursor-tol` | string | nom\|Da\|Nppm |
| `--merge-energies` | bool | join energies |
| `--sample` | string | ids: 1,3 or 2-4 |
| `--out` | path | output |

Output: JSON, schema `msn-tree/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable), 5 (selector not found), 6 (output write or external source failure).

See also: `spectrum list`, [`msn graph`](#msn-graph).
