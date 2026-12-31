# `table`: command reference

Work on feature tables.

Generated from `mzlab-cli commands --json table`. Every command also has `--json` and `--help`; the [overview](reference.md) lists the families.

## `table check`

Check handwritten assignments.

```
mzlab-cli table check FILE|- [--ppm P] [--out PATH]
```

| Argument | Kind | Required |
|---|---|---|
| `FILE` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--ppm` | string | ppm |
| `--out` | path | output |

Output: JSON.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable), 6 (output write or external source failure).

See also: `ion mz`, `mol find`.

## `table compare`

Vs reference.

```
mzlab-cli table compare TABLE [--ref SEL] [--blank SEL] [--samples S.json] [--quantity area|height] [--factor F] [--pseudocount auto|noise|median|N] [--index LIST] [--format json|csv] [--json] [--dry-run] [--out PATH]
```

| Argument | Kind | Required |
|---|---|---|
| `TABLE` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--ref` | string | ref columns |
| `--blank` | string | blank |
| `--samples` | path | samples/1 file |
| `--quantity` | area\|height | quantity |
| `--factor` | string | min ratio |
| `--pseudocount` | string | rule or number |
| `--index` | list | .mzidx folder |
| `--format` | json\|csv | format |
| `--dry-run` | bool | check only |
| `--out` | path | output |
| `--response-band` | string | a file whose response (median of its persistent ions over their series median) is under B or over 1/B is named in `warnings` (default 0.5); evidence only, nothing is normalized |

Output: Text, schema `compare/1`.

Exit codes: 0 (ok), 2 (usage), 4 (input missing or unreadable), 5 (selector not found), 6 (output write or external source failure).

See also: `table.filter`, `tp.dig_lr`.

## `table pfas`

PFAS evidence.

```
mzlab-cli table pfas TABLE [--ms2 FILE...] [--set N=V...] [--json] [--dry-run] [--out PATH]
```

| Argument | Kind | Required |
|---|---|---|
| `TABLE` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--ms2` | path | ms2 |
| `--set` | set | NAME=VALUE |
| `--dry-run` | bool | check only |
| `--out` | path | output |

Output: Text, schema `pfas/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable), 6 (output write or external source failure).

See also: [`table compare`](#table-compare), `spectrum get`.

## `table row`

Row, ions, XIC, MS1, MS2.

```
mzlab-cli table row TABLE.mzfeat (--id N|LIST|all | --mz VALUE) [--rt MIN] [--samples S.json] [--links F] [--traces --index DIR] [--ppm P] [--dry-run] [--out PATH]
```

| Argument | Kind | Required |
|---|---|---|
| `TABLE.mzfeat` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--id` | string | step/channel id |
| `--mz` | string | m/z |
| `--rt` | string | min: A,B or A |
| `--samples` | path | samples/1 file |
| `--links` | string | ms2links/1 file |
| `--traces` | bool | traces |
| `--index` | path | .mzidx folder |
| `--ppm` | string | ppm |
| `--dry-run` | bool | check only |
| `--out` | path | output |
| `--iso` | bool | with --traces: print only the spectra of an isotope batch, {"spectra":[..]}: the MS1 at the apex of each row in each file with a peak, labeled `ID · FILE`; pipe it to `mzlab-cli ion fit - --set 'formula=F,adduct=[M+H]+'` (iso-fit-batch/1, `format=csv\|xlsx`) |

Output: JSON, schema `row/2`.

Exit codes: 0 (ok), 2 (usage), 3 (plan, schema or integrity), 4 (input missing or unreadable), 5 (selector not found), 6 (output write or external source failure).

See also: [`table compare`](#table-compare), `spectrum get`, `file index`.

## `table slots`

Slots.

```
mzlab-cli table slots TABLE.mzfeat --id N [--links F] [--pillars F]
```

| Argument | Kind | Required |
|---|---|---|
| `TABLE.mzfeat` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--id` | string | step/channel id |
| `--links` | string | ms2links/1 file |
| `--pillars` | string | pillars/1 file |
| `--samples` | path | samples/1 file |
| `--estimates` | string | semi_estimate CSV |
| `--out` | path | output |

Output: JSON, schema `feature-slots/1`.

Exit codes: 0 (ok), 2 (usage), 3 (plan, schema or integrity), 4 (input missing or unreadable), 5 (selector not found), 6 (output write or external source failure).

See also: [`table row`](#table-row), `dad spectrum`, `features.ms2_link`, `tp.pillars`.

## `table card`

HTML card.

```
mzlab-cli table card TABLE.mzfeat --id N [--samples F] [--links F] [--index DIR] [--ppm P] [--decisions F] [--uv F] [--json]
```

| Argument | Kind | Required |
|---|---|---|
| `TABLE.mzfeat` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--id` | string | step/channel id |
| `--samples` | string | samples/1 file |
| `--links` | string | ms2links/1 file |
| `--index` | path | .mzidx folder |
| `--ppm` | string | ppm |
| `--decisions` | string | feature-decisions/1 |
| `--uv` | string | feature-uv/1 |
| `--out` | path | output |

Output: Text, schema `feature-card/1`.

Exit codes: 0 (ok), 2 (usage), 3 (plan, schema or integrity), 4 (input missing or unreadable), 5 (selector not found), 6 (output write or external source failure).

See also: [`table slots`](#table-slots), [`table row`](#table-row), [`table uv`](#table-uv).

## `table tag`

Tags on rows.

```
mzlab-cli table tag TABLE.mzfeat [--id N] [--add WORD] [--remove WORD] [--undo] [--list] [--dry-run]
```

| Argument | Kind | Required |
|---|---|---|
| `TABLE.mzfeat` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--id` | string | step/channel id |
| `--add` | string | tag word |
| `--remove` | string | remove |
| `--undo` | bool | last edit |
| `--list` | bool | list |
| `--dry-run` | bool | check only |
| `--tags` | path | tags/1 file |
| `--actor` | string | user, auto, agent |
| `--samples` | path | samples/1 file |
| `--out` | path | output |

Output: JSON, schema `tags/1`.

Exit codes: 0 (ok), 2 (usage), 3 (plan, schema or integrity), 4 (input missing or unreadable), 5 (selector not found), 6 (output write or external source failure).

## `table mobility`

Rows' CCS.

```
mzlab-cli table mobility TABLE FILE...
```

| Argument | Kind | Required |
|---|---|---|
| `TABLE` | path | yes |
| `FILE...` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--ppm` | string | ppm |
| `--set` | set | NAME=VALUE |
| `--samples` | path | samples/1 file |
| `--isomers` | string | new .mzfeat |
| `--dry-run` | bool | check only |
| `--format` | json\|csv | format |
| `--out` | path | output |

Output: JSON, schema `row-mobility/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable), 6 (output write or external source failure).

See also: `trace mobility`, `ion ccs`, [`table row`](#table-row).

## `table attrib`

Attributions.

```
mzlab-cli table attrib TABLE.mzfeat [--decide ID --level L] [--clear ID]
```

| Argument | Kind | Required |
|---|---|---|
| `TABLE.mzfeat` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--decide` | string | row id |
| `--level` | string | level |
| `--clear` | string | row id |
| `--reason` | string | why |
| `--date` | string | date to record |
| `--decisions` | path | feature-decisions/1 |
| `--identities` | path | JSON |
| `--annot` | path | annot.level output |
| `--hits` | path | library hits |
| `--return` | path | SIRIUS or GNPS2 table |
| `--from-sirius` | bool | ask the open SIRIUS |
| `--name` | string | name or sample |
| `--port` | int | local port |
| `--actor` | string | user, auto, agent |
| `--samples` | path | samples/1 file |
| `--order` | table\|evidence | the order of the rows: table (default) or evidence (the rows detected in two or more files first, then the others; the highest first in both) |
| `--dry-run` | bool | check only |
| `--out` | path | output |

Output: JSON, schema `attrib/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 3 (plan, schema or integrity), 4 (input missing or unreadable), 5 (selector not found), 6 (output write or external source failure).

## `table spectra`

MS2 for GNPS2/SIRIUS.

```
mzlab-cli table spectra TABLE --index DIR [--format mgf|unit|sirius] [--json]
```

| Argument | Kind | Required |
|---|---|---|
| `TABLE` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--index` | path | .mzidx folder |
| `--format` | mgf\|unit\|sirius | format |
| `--samples` | path | samples/1 file |
| `--set` | set | NAME=VALUE |
| `--dry-run` | bool | check only |
| `--out` | path | output |

Output: Text, schema `table-spectra/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable), 6 (output write or external source failure).

See also: [`table attrib`](#table-attrib), `spectrum export`, [`table row`](#table-row).

## `table long`

Attribution CSV.

```
mzlab-cli table long FILE --kind areas|cells|candidates|decisions|fbmn [--table NAME] [--tsv]
```

| Argument | Kind | Required |
|---|---|---|
| `FILE` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--kind` | areas\|cells\|candidates\|decisions\|fbmn | which file |
| `--table` | string | table |
| `--tsv` | bool | tsv |
| `--out` | path | output |

Output: Text.

Exit codes: 0 (ok), 2 (usage), 3 (plan, schema or integrity), 4 (input missing or unreadable), 5 (selector not found), 6 (output write or external source failure).

## `table products`

Transformation products.

```
mzlab-cli table products TABLE.mzfeat [--samples S.json]
```

| Argument | Kind | Required |
|---|---|---|
| `TABLE.mzfeat` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--samples` | path | samples/1 file |
| `--out` | path | output |

Output: JSON, schema `tptab/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable), 6 (output write or external source failure).

See also: `tp.link`, `tp.pillars`, `quant.kinetics`, [`table kinetics`](#table-kinetics).

## `table evidence`

Evidence of a row.

```
mzlab-cli table evidence TABLE.mzfeat [--rows IDS] [--shortlist]
```

| Argument | Kind | Required |
|---|---|---|
| `TABLE.mzfeat` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--rows` | string | rows |
| `--shortlist` | bool | shortlist |
| `--candidates` | path | add unvalidated |
| `--formulas` | path | formula candidates of the rows (formulas/1, `formula.ms1` or `formula.ms2`); it can be repeated |
| `--samples` | path | samples/1 file |
| `--out` | path | output |
| `--keep` | string | rows the shortlist never leaves out |

Output: JSON, schema `row-evidence/1`.

Exit codes: 0 (ok), 2 (usage), 3 (plan, schema or integrity), 4 (input missing or unreadable), 6 (output write or external source failure).

See also: [`table products`](#table-products), [`table row`](#table-row), `table.match`.

## `table qc`

Quality control.

```
mzlab-cli table qc TABLE.mzfeat
```

| Argument | Kind | Required |
|---|---|---|
| `TABLE.mzfeat` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--samples` | path | a samples/1 document (`sample table`): types and injection order of the files; without it they are proposed from the file names (noted on stderr) |
| `--view` | path | the output of `table.filter` (`flow run`), or a view spec: only the rows it keeps, with its normalisation |
| `--out` | path | write there instead of the standard output |
| `--series` | bool | a short summary file by file instead (series-qc/1), each measure beside its limit |
| `--control` | string | with --series: the row of the internal standard; without it the one the view normalises on |
| `--control-change` | string | with --series: the change of its area from the median that is flagged (default 0.5: outside 50 to 150 %) |

Output: JSON, schema `qc/2`.

Exit codes: 0 (ok), 2 (usage), 3 (plan, schema or integrity), 4 (input missing or unreadable), 6 (output write or external source failure).

See also: `table.drift`, `peak qc`, `quant carryover`.

## `table kinetics`

Feature over time.

```
mzlab-cli table kinetics TABLE.mzfeat --id N
```

| Argument | Kind | Required |
|---|---|---|
| `TABLE.mzfeat` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--id` | string | step/channel id |
| `--samples` | path | samples/1 file |
| `--out` | path | output |

Output: JSON, schema `kin-series/1`.

Exit codes: 0 (ok), 2 (usage), 4 (input missing or unreadable), 5 (selector not found), 6 (output write or external source failure).

See also: [`table slots`](#table-slots), `quant.kinetics`.

## `table uv`

Row UV spectrum.

```
mzlab-cli table uv TABLE.mzfeat --id N --pda FILE [--blank FILE] [--delay MIN]
```

| Argument | Kind | Required |
|---|---|---|
| `TABLE.mzfeat` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--id` | string | step/channel id |
| `--pda` | path | pda |
| `--blank` | path | blank |
| `--delay` | string | minutes |
| `--samples` | path | samples/1 file |
| `--out` | path | output |

Output: JSON, schema `feature-uv/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable), 5 (selector not found), 6 (output write or external source failure).

See also: [`table slots`](#table-slots), `dad spectrum`, `dad delay`, [`table card`](#table-card).

## `table pair`

Polarity pairs.

```
mzlab-cli table pair POS.csv NEG.csv [--set N=V...] [--json] [--out PATH]
```

| Argument | Kind | Required |
|---|---|---|
| `POS.csv` | path | yes |
| `NEG.csv` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--set` | set | NAME=VALUE |
| `--out` | path | output |

Output: Text, schema `pair/1`.

Exit codes: 0 (ok), 2 (usage), 3 (plan, schema or integrity), 4 (input missing or unreadable), 6 (output write or external source failure).

See also: `features.pair`, [`table polpair`](#table-polpair), `quant union`, `features`.

## `table parent-msn`

MSn spectra of the parent from its infusion files.

```
mzlab-cli table parent-msn TABLE.mzfeat [--level N]
```

| Argument | Kind | Required |
|---|---|---|
| `TABLE.mzfeat` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--level` | string | level |
| `--out` | path | output |

Output: JSON, schema `parentmsn/1`.

Exit codes: 0 (ok), 2 (usage), 4 (input missing or unreadable), 6 (output write or external source failure).

See also: [`table row`](#table-row), `mol parent-ms2`.

## `table polpair`

ESI+/ESI- pairs.

```
mzlab-cli table polpair POS.mzfeat NEG.mzfeat [--set N=V...]
```

| Argument | Kind | Required |
|---|---|---|
| `POS.mzfeat` | value | yes |
| `NEG.mzfeat` | value | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--set` | set | NAME=VALUE |
| `--out` | path | output |

Output: JSON, schema `polpair/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable), 6 (output write or external source failure).

See also: [`table pair`](#table-pair), [`table row`](#table-row).

## `table diff`

Two tables by row.

```
mzlab-cli table diff FILE_A FILE_B [--samples F] [--set N=V...] [--format json|csv]
```

| Argument | Kind | Required |
|---|---|---|
| `FILE_A` | path | yes |
| `FILE_B` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--samples` | string | samples/1 file |
| `--set` | set | NAME=VALUE |
| `--format` | json\|csv | format |
| `--out` | path | output |

Output: JSON, schema `tablediff/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable).

See also: [`table compare`](#table-compare), `features.align`.
