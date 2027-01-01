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
| `--out` | path | write there instead of the standard output |
| `--truth` | path | with --summary: paths and formulas expected ({nodes: [{path, formula}]}), counted in the summary |
| `--smiles` | string | written back in the JSON; with --structures, the structure that is cleaved |
| `--molfile` | path | the 2D structure of the molecule (a molfile), written back in the JSON for the drawings of the root and of the fragments |
| `--structures` | string | add to the JSON the key `structures`: the bonds of --smiles whose cleavage gives the m/z of the node nK of the graph (candidates, with the ppm and the peaks of its spectrum that the same piece explains); `all` = the key `structures_all`, those of every node of level 2 or more that has a cleavage |
| `--interpret` | bool | add to the JSON the key `interpretation`: for each arc the neutral loss (name, formula, exact mass, ppm, reason, confidence) and the activations that observed it (param interpret) |
| `--loss-ppm` | string | window of the loss match by mass, ppm of the precursor m/z (10) (param loss_ppm) |
| `--loss-groups` | bool | add to the JSON the key `loss_groups`: for each arc measured in an MS2 scan of the root (and its MS3 continuation) the competing functional groups and cited rules of its loss, as gas-loss/1, from formulas the loss did not choose; needs an adduct in --formula (param loss_groups) |
| `--rules` | bool | add to the JSON the key `rules`: the fragmentation rules of the table `fragrules/1` that the formulas alone decide (which rule explains the loss of an arc, even-electron check, trap cut-off, composite and stepped losses) and the evidence `regola` of the candidates (param rules) |
| `--cutoff-q` | string | q of the trap cut-off, fragments below q/0.908 of the precursor m/z are not observable in a trap CID (0.25) (param cutoff_q) |
| `--loss-tol-mda` | string | tolerance of a loss against a rule, mDa (3) (param loss_tol_mda) |
| `--breaks` | bool | add to the JSON the key `breaks`: the sets of atoms of --smiles (one or two bonds cut, a few hydrogens moved) that give the m/z of each node, the arcs they explain and the share of each spectrum's intensity explained (hypotheses, never an assignment) (param breaks) |
| `--h-max` | string | hydrogens moved at most beyond the plain cleavage, for --breaks (2) (param h_max) |
| `--max-bonds` | string | bonds cut at most, 1 or 2, for --breaks (2) (param max_bonds) |
| `--struct-ppm` | string | window of those cleavages and of --breaks, ppm (10) (param struct_ppm) |
| `--ppm-formula` | string | window of the sub-formulas, ppm (10) (param ppm_formula) |
| `--low-mz` | string | below this m/z the window may widen (150) (param low_mz) |
| `--wide-ppm` | string | the wider window, ppm (20), for a candidate with --min-evidence evidences (1) (params wide_ppm, min_evidence) |
| `--activation` | string | only the spectra of this activation (cid, hcd, ...) (param activation) |
| `--isotopes` | bool | keep the M+1 peaks as nodes (param isotopes) |
| `--pick` | set | the formula chosen for the node at MZ (repeatable) (param pick) |
| `--export` | string | the spectra of the tree as csv, mgf or msp text instead of the graph |
| `--clean` | bool | with --export: only the peaks a node of the graph explains |
| `--node` | string | with --export: nK = the spectra of which node nK of the graph is the precursor; msn:<id> or <id> = those of that node of the tree; all = all |
| `--figure` | list | with --out: also write the figures of the graph next to it (g.json → g.svg, g.html, g.png): svg, html (one file, no external resource, two views, data table) and png (only in a build with the cargo feature `png`) |
| `--view` | string | the view the figures open on: tree (default) or radial |
| `--budget-mb` | string | memory the spectra of one consensus may take, MB (default: the budget of this machine); over it the calm error.memoryBudget |

Output: JSON, schema `msn-graph/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable), 5 (selector not found), 6 (output write or external source failure).

See also: [`msn rules`](#msn-rules), `ion match`.

## `msn complete`

Add nodes.

```
mzlab-cli msn complete GRAPH.json [--out PATH]
```

| Argument | Kind | Required |
|---|---|---|
| `GRAPH.json` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--out` | path | output |

Output: JSON.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable), 6 (output write or external source failure).

## `msn compare`

Compare graphs.

```
mzlab-cli msn compare GRAPH.json GRAPH.json [--out PATH]
```

| Argument | Kind | Required |
|---|---|---|
| `GRAPH.json` | path | yes |
| `GRAPH.json` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--out` | path | output |

Output: JSON.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable), 6 (output write or external source failure).

## `msn figure`

Graph figure.

```
mzlab-cli msn figure GRAPH.json [--figure LIST] [--view tree|radial] [--out STEM]
```

| Argument | Kind | Required |
|---|---|---|
| `GRAPH.json` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--figure` | list | SVG file |
| `--view` | tree\|radial | what to show |
| `--out` | string | output |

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
| `--activation` | string | only the spectra of this activation (cid, hcd, ...) |
| `--smiles` | string | structure of the molecule, kept with the entry |
| `--molfile` | path | its 2D structure (a molfile), kept with the entry |
| `--precursor-tol` | string | nom\|Da\|Nppm |
| `--merge-energies` | bool | join energies |
| `--isotopes` | bool | keep the isotope peaks |
| `--pick` | set | fix the formula of one ion of the tree |
| `--ppm-formula` | string | window of the sub-formulas, ppm (10) |
| `--interpret` | bool | the entry also holds the neutral loss of each arc |
| `--rules` | bool | rules |
| `--breaks` | bool | the entry also holds the bonds of --smiles that give each node |
| `--loss-groups` | bool | the entry also holds the functional groups that may give each loss |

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
