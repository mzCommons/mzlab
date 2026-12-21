# `msn`: command reference

MSn fragmentation graphs, the MSn library and fragmentation rules.

Generated from `mzlab-cli commands --json msn`. Every command also has `--json` and `--help`; the [overview](reference.md) lists the families.

## `msn graph`

MSn infusion fragment graph.

```
mzlab-cli msn graph FILE.mzML [--formula ION] [--summary] [...]
```

| Argument | Kind | Required |
|---|---|---|
| `FILE.mzML` | path | yes |
| `......` | rest | no |

| Flag | Type | Meaning |
|---|---|---|
| `--formula` | string | start ion formula |
| `--summary` | bool | numbers only |
| `--out` | path | output file |
| `--truth` | path | with --summary: paths and formulas expected ({nodes: [{path, formula}]}), counted in the summary |

Output: JSON, schema `msn-graph/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable), 5 (selector not found), 6 (output write or external source failure).

See also: [`msn rules`](#msn-rules), `ion match`.

## `msn complete`

Graph plus missing nodes.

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

Two graphs side by side.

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

Figure of a graph.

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

Add infusion to library.

```
mzlab-cli msn lib add LIB.json FILE.mzML --id ID --formula ION [--dry-run]
```

| Argument | Kind | Required |
|---|---|---|
| `LIB.json` | path | yes |
| `FILE.mzML` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--id` | string | step or channel id |
| `--formula` | string | start ion formula |
| `--dry-run` | bool | check only |
| `--out` | path | output file |

Output: JSON, schema `msn-lib-op/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable), 6 (output write or external source failure).

## `msn lib build`

Build the MSn library.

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
| `--out` | path | output file |

Output: JSON, schema `msn-lib-op/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable), 6 (output write or external source failure).

## `msn lib export`

Export library spectra.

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
| `--annotate` | bool | annotate the peaks |
| `--format` | msp\|massbank | see usage line |
| `--out` | path | output file |

Output: Text, schema `msn-lib-export/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable), 6 (output write or external source failure).

## `msn lib search`

Search the tree library.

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
| `--top` | string | bins kept by net, 0 all |
| `--delta` | string | analogues up to N Da |
| `--out` | path | output file |

Output: JSON, schema `msn-search/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable), 6 (output write or external source failure).

## `msn rules`

Fragment rules vs library.

```
mzlab-cli msn rules RECORD... [--rules] [--decoy SEED]
```

| Argument | Kind | Required |
|---|---|---|
| `RECORD...` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--rules` | bool | use the rules |
| `--decoy` | int | decoy seed |
| `--list` | path | list names |
| `--smiles` | string | the structure, when the record has none (one record) |
| `--activation` | string | cid (trap type) or hcd (beam type), for a file that does not say (MSP) |
| `--out` | path | output file |

Output: JSON, schema `msn-rules/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable), 6 (output write or external source failure).

## `msn rules sum`

Msn-rules/1 documents summed.

```
mzlab-cli msn rules sum DOC...
```

| Argument | Kind | Required |
|---|---|---|
| `DOC...` | value | yes |

Output: JSON, schema `msn-rules-sum/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable), 6 (output write or external source failure).
