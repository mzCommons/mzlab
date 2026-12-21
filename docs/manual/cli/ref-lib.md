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
| `--out` | path | output file |

Output: JSON, schema `lib-default/1`.

Exit codes: 0 (ok), 2 (usage), 3 (plan, schema or integrity), 4 (input missing or unreadable), 6 (output write or external source failure).

Exit 3 also means a file was read only in part: the answer is still whole (on stdout, or in the file given to `--out`, with the warning on stderr).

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
| `--limit` | string | max rows (50) |
| `--out` | path | output file |

Output: JSON, schema `lib-find/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable).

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
| `--against` | path | sources to compare |
| `--out` | path | output file |

Output: JSON, schema `lib-manifest/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable).
