# `lib`: command reference

Spectral libraries: which packages to download for your files, and a lookup across installed libraries.

Generated from `mzlab-cli commands --json lib`. Every command also has `--json` and `--help`; the [overview](reference.md) lists the families.

## `lib default`

Default packages.

```
mzlab-cli lib default [FILE...] --catalog PATH|URL
```

| Argument | Kind | Required |
|---|---|---|
| `FILE...` | path | no |

| Flag | Type | Meaning |
|---|---|---|
| `--catalog` | path | file or https |
| `--dry-run` | bool | check only |
| `--out` | path | output |

Output: JSON, schema `lib-default/1`.

Exit codes: 0 (ok), 2 (usage), 3 (plan, schema or integrity), 4 (input missing or unreadable), 6 (output write or external source failure).

Exit 3 also means a file was read only in part: the answer is still whole (on stdout, or in the file given to `--out`, with the warning on stderr).

## `lib edit`

Check, fix MSP.

```
mzlab-cli lib edit FILE.msp [--out PATH]
```

| Argument | Kind | Required |
|---|---|---|
| `FILE.msp` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--out` | path | output |
| `--fix` | bool | the corrections that leave no doubt: peak order and count, decimal commas, a missing polarity (from the adduct), a missing precursor (from formula and adduct) |
| `--duplicates` | bool | leave out a record that repeats a better one: same compound (InChIKey, else name), adduct, polarity, collision energy and precursor, and a like spectrum |
| `--similarity` | string | the least entropy similarity of two duplicates, 0 to 1 (default 0.95) |
| `--edit` | set | set a field of record R (its number in `rows`); an empty V removes it. Fields: name, precursor, adduct, polarity, ce, rt, formula, inchikey, smiles, instrument, comment |
| `--drop` | string | leave these records out |
| `--polarity` | positive\|negative | keep only the records of this polarity |
| `--name` | string | keep only the records with this text in the name |
| `--adduct` | string | keep only the records with this adduct; repeat it for more |
| `--mz` | string | keep only the records with a precursor in this range |
| `--need` | string | keep only the records that have a value in all these fields |
| `--min-peaks` | string | keep only the records with at least N peaks |
| `--min-rel` | string | leave out the peaks below PCT % of the strongest |
| `--max-peaks` | string | keep the N strongest peaks |
| `--plan` | path | the same as JSON (`mzlab-cli schema show msp-edit-1.json`); the options given beside it win |
| `--rows` | string | the rows to list: all (default), issues, changed, removed, none |
| `--limit` | string | list N rows at most (default all) |

Output: JSON, schema `msp-edit/1`.

Exit codes: 0 (ok), 2 (usage), 4 (input missing or unreadable), 6 (output write or external source failure).

See also: [`lib find`](#lib-find), `spectrum export`, `spectrum match`.

## `lib find`

Library lookup.

```
mzlab-cli lib find ...
```

| Argument | Kind | Required |
|---|---|---|
| `......` | rest | no |

| Flag | Type | Meaning |
|---|---|---|
| `--by` | auto\|name\|formula\|inchikey\|mz | search field |
| `--exact` | bool | whole name |
| `--ppm` | string | ppm |
| `--limit` | string | rows (50) |
| `--out` | path | output |

Output: JSON, schema `lib-find/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable).

## `lib import`

Index mixed libraries.

```
mzlab-cli lib import FILE... --dir OUTPUT_DIR
```

| Argument | Kind | Required |
|---|---|---|
| `FILE...` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--dir` | path | files folder |

Output: JSON, schema `lib-import/1`.

Exit codes: 0 (ok), 2 (usage), 4 (input missing or unreadable), 6 (output write or external source failure).

## `lib manifest`

Library list.

```
mzlab-cli lib manifest ...
```

| Argument | Kind | Required |
|---|---|---|
| `......` | rest | no |

| Flag | Type | Meaning |
|---|---|---|
| `--pol` | pos\|neg | pos or neg |
| `--against` | path | against |
| `--out` | path | output |

Output: JSON, schema `lib-manifest/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable).

## `lib sources`

Public libraries.

```
mzlab-cli lib sources
```

Output: JSON, schema `lib-sources/1`.

Exit codes: 0 (ok), 2 (usage).
