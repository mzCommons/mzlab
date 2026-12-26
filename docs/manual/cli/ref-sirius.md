# `sirius`: command reference

Spectra handed to the SIRIUS that is open on this computer.

Generated from `mzlab-cli commands --json sirius`. Every command also has `--json` and `--help`; the [overview](reference.md) lists the families.

## `sirius status`

SIRIUS state.

```
mzlab-cli sirius status [--port N]
```

| Flag | Type | Meaning |
|---|---|---|
| `--port` | int | local port |
| `--out` | path | output file |

Output: JSON, schema `sirius-status/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 6 (output write or external source failure).

See also: [`sirius send`](#sirius-send).

## `sirius send`

To SIRIUS.

```
mzlab-cli sirius send FILE|- [--name NAME] [--dry-run] [--port N]
```

| Argument | Kind | Required |
|---|---|---|
| `FILE` | path | yes |

| Flag | Type | Meaning |
|---|---|---|
| `--name` | string | name; convert: file/sample |
| `--dry-run` | bool | check only |
| `--port` | int | local port |
| `--out` | path | output file |

Output: JSON, schema `sirius-send/1`.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage), 4 (input missing or unreadable), 6 (output write or external source failure).

See also: [`sirius status`](#sirius-status), `spectrum export`, `table attrib`.
