# `search`: command reference

What a typed text is compatible with, as the search box answers it.

Generated from `mzlab-cli commands --json search`. Every command also has `--json` and `--help`; the [overview](reference.md) lists the families.

## `search`

Search box.

```
mzlab-cli search TEXT [--table FILE] [--set N=V...]
```

| Argument | Kind | Required |
|---|---|---|
| `TEXT` | value | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--table` | path | table |
| `--set` | set | NAME=VALUE |
| `--spectrum` | path | peaks file |
| `--file` | string | file |
| `--out` | path | output |

Output: JSON, schema `search/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable).

See also: `ion match`, `ion mz`, `ion pattern`.

## `search commands`

Command search.

```
mzlab-cli search commands TEXT --items FILE|- [--recent IDS]
```

| Argument | Kind | Required |
|---|---|---|
| `TEXT` | value | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--items` | path | commands JSON |
| `--recent` | string | newest first |
| `--out` | path | output |

Output: JSON, schema `cmd-fuzzy/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable).

## `search peptides`

Peptides of a FASTA in MS2.

```
mzlab-cli search peptides FILE --fasta F ...
```

| Argument | Kind | Required |
|---|---|---|
| `FILE` | path | yes |
| `......` | rest | no |

| Flag | Type | Meaning |
|---|---|---|
| `--fasta` | string | proteins |
| `--set` | set | NAME=VALUE |
| `--threads` | int | threads |
| `--sample` | string | ids: 1,3,5 or 2-4 |
| `--format` | json\|csv | format |
| `--out` | path | output |

Output: JSON, schema `peptide-search/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable), 5 (selector not found), 6 (output write or external source failure).

See also: `ion peptide`, `spectrum list`, `file convert`.

## `search glycopeptides`

N-glycopeptides in MS2.

```
mzlab-cli search glycopeptides FILE --fasta F ...
```

| Argument | Kind | Required |
|---|---|---|
| `FILE` | path | yes |
| `......` | rest | no |

| Flag | Type | Meaning |
|---|---|---|
| `--fasta` | string | proteins |
| `--glycans` | string | human, mammal or FILE |
| `--set` | set | NAME=VALUE |
| `--threads` | int | threads |
| `--sample` | string | ids: 1,3,5 or 2-4 |
| `--format` | json\|csv | format |
| `--out` | path | output |

Output: JSON, schema `glycopeptide-search/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable), 5 (selector not found), 6 (output write or external source failure).

See also: [`search peptides`](#search-peptides), `ion glycan`, `spectrum list`.
