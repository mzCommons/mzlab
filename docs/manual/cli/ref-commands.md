# `commands`: command reference

The list of every command, for people and for AI agents.

Generated from `mzlab-cli commands --json commands`. Every command also has `--json` and `--help`; the [overview](reference.md) lists the families.

## `commands`

Commands; --find by task.

```
mzlab-cli commands [--json] [PATH... | --find WORDS...]
```

| Argument | Kind | Required |
|---|---|---|
| `PATH...` | path | no |

| Flag | Type | Meaning |
|---|---|---|
| `--find` | string | task words |

Output: Text, schema `commands/2`.

Exit codes: 0 (ok), 2 (usage), 5 (selector not found).

See also: `schema`, `flow steps`.
