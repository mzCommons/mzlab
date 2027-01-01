# `sample`: command reference

Sample names, roles, groups and designs.

Generated from `mzlab-cli commands --json sample`. Every command also has `--json` and `--help`; the [overview](reference.md) lists the families.

## `sample vars`

Names as variables.

```
mzlab-cli sample vars NAME...
```

| Argument | Kind | Required |
|---|---|---|
| `NAME...` | value | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--names` | path | one a line |
| `--pos` | string | also the manual variable of the N-th token (1 = first, -1 = last), cut at --sep (default "_-. ") |
| `--sep` | string | with --pos: the characters the names are cut at |
| `--has` | string | also the manual variable of terms: a file goes to the first term equal to one of its tokens |
| `--substring` | bool | with --has: the term may be inside a token (O2 then catches H2O2) |
| `--read` | bool | read |

Output: JSON.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 5 (selector not found).

## `sample group`

Name groups.

```
mzlab-cli sample group NAME...
```

| Argument | Kind | Required |
|---|---|---|
| `NAME...` | value | yes |

Output: JSON.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 5 (selector not found).

## `sample table`

Name table.

```
mzlab-cli sample table FILE... [--role R=W,..] [--text] [--out PATH]
```

| Argument | Kind | Required |
|---|---|---|
| `FILE...` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--role` | set | role |
| `--text` | bool | text table |
| `--out` | path | output |
| `--names` | path | one a line |

Output: JSON.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable), 5 (selector not found), 6 (output write or external source failure).

See also: [`sample import`](#sample-import), [`sample pair`](#sample-pair), [`sample design propose`](#sample-design-propose), `tp.dig_lr`.

## `sample roles`

Roles from names.

```
mzlab-cli sample roles (NAME... | --names FILE|-) [--candidates]
```

| Argument | Kind | Required |
|---|---|---|
| `NAME...` | value | no |

| Flag | Type | Meaning |
|---|---|---|
| `--names` | path | one a line |
| `--candidates` | bool | add unvalidated |

Output: JSON.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable), 5 (selector not found).

## `sample preview`

Name fields.

```
mzlab-cli sample preview (NAME... | --names FILE|-)
```

| Argument | Kind | Required |
|---|---|---|
| `NAME...` | value | no |

| Flag | Type | Meaning |
|---|---|---|
| `--names` | path | one a line |

Output: JSON.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable), 5 (selector not found).

## `sample removal`

Removal by reactor.

```
mzlab-cli sample removal INPUT.json [--json]
```

| Argument | Kind | Required |
|---|---|---|
| `INPUT.json` | path | yes |

Output: JSON.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable), 5 (selector not found).

## `sample import`

Roles from CSV.

```
mzlab-cli sample import META.csv FILE|DIR... [--dry-run]
```

| Argument | Kind | Required |
|---|---|---|
| `META.csv` | path | yes |
| `FILE\|DIR...` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--dry-run` | bool | check only |
| `--samples` | path | samples/1 file |
| `--add-columns` | bool | make a free column of each unknown header (number when every value is one, else text) in place of ignoring it |
| `--out` | path | output |

Output: JSON, schema `sample-import/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 3 (plan, schema or integrity), 4 (input missing or unreadable), 6 (output write or external source failure).

See also: [`sample table`](#sample-table), [`sample pair`](#sample-pair), `tp.dig_lr`.

## `sample export`

Metadata table.

```
mzlab-cli sample export S.json [--csv] [--out PATH]
```

| Argument | Kind | Required |
|---|---|---|
| `S.json` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--csv` | bool | CSV, not TSV |
| `--out` | path | output |

Output: JSON.

Exit codes: 0 (ok), 2 (usage), 3 (plan, schema or integrity), 4 (input missing or unreadable), 6 (output write or external source failure).

## `sample pair`

Sample pairs, roles.

```
mzlab-cli sample pair S.json (FILE... | --table T.mzfeat) [--role R=W,..]
```

| Argument | Kind | Required |
|---|---|---|
| `S.json` | path | yes |
| `FILE...` | path | no |

| Flag | Type | Meaning |
|---|---|---|
| `--table` | string | table |
| `--role` | set | role |

Output: JSON, schema `sample-pair/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 3 (plan, schema or integrity), 4 (input missing or unreadable).

See also: [`sample table`](#sample-table), [`sample import`](#sample-import), `tp.dig_lr`.

## `sample check`

Design conflicts.

```
mzlab-cli sample check S.json [FILE...]
```

| Argument | Kind | Required |
|---|---|---|
| `S.json` | path | yes |
| `FILE...` | path | no |

Output: JSON, schema `sample-check/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 3 (plan, schema or integrity), 4 (input missing or unreadable).

See also: [`sample table`](#sample-table), [`sample pair`](#sample-pair), [`sample design validate`](#sample-design-validate).

## `sample list`

Samples of a file.

```
mzlab-cli sample list FILE...
```

| Argument | Kind | Required |
|---|---|---|
| `FILE...` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--probe` | bool | scans read |

Output: JSON, schema `sample-list/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable), 8 (input still being written).

See also: [`sample select`](#sample-select), `file convert`, `file method`.

## `sample select`

LIST picks.

```
mzlab-cli sample select FILE (--default | --sample LIST)
```

| Argument | Kind | Required |
|---|---|---|
| `FILE` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--default` | bool | chooser ticks |
| `--sample` | list | ids: 1,3 or 2-4 |
| `--ranges` | bool | with --sample: also the byte ranges of every member that those samples need (`bytes`, `total`, `tag`, `members[].ranges`, `[start, end)`): what the site copies into OPFS, the head of the .wiff.scan, the chosen sections and what follows the indexed part; any other member whole (the same bytes as the site's `sample_ranges`) |
| `--budget-mb` | string | the memory budget for --default in MB (default 1024; 0 = the default) |

Output: JSON, schema `sample-select/1`.

Exit codes: 0 (ok), 2 (usage), 4 (input missing or unreadable), 5 (selector not found).

## `sample design propose`

Propose.

```
mzlab-cli sample design propose [FILE...] [--samples S.json] [--out PATH]
```

| Argument | Kind | Required |
|---|---|---|
| `FILE...` | path | no |

| Flag | Type | Meaning |
|---|---|---|
| `--samples` | path | samples/1 file |
| `--out` | path | output |

Output: JSON, schema `design_proposal/1`.

Exit codes: 0 (ok), 2 (usage), 3 (plan, schema or integrity), 4 (input missing or unreadable), 6 (output write or external source failure).

## `sample design validate`

Check.

```
mzlab-cli sample design validate D.json [--samples S.json]
```

| Argument | Kind | Required |
|---|---|---|
| `D.json` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--samples` | path | samples/1 file |

Output: JSON, schema `design_check/1`.

Exit codes: 0 (ok), 2 (usage), 3 (plan, schema or integrity), 4 (input missing or unreadable).

## `sample design canonical`

Canonical bytes.

```
mzlab-cli sample design canonical D.json [--out PATH]
```

| Argument | Kind | Required |
|---|---|---|
| `D.json` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--out` | path | output |

Output: JSON, schema `design_canonical/1`.

Exit codes: 0 (ok), 2 (usage), 3 (plan, schema or integrity), 4 (input missing or unreadable), 6 (output write or external source failure).
