# `mcp`: command reference

Serves the commands to AI assistants.

Generated from `mzlab-cli commands --json mcp`. Every command also has `--json` and `--help`; the [overview](reference.md) lists the families.

## `mcp`

An MCP server for desktop assistants.

```
mzlab-cli mcp
```

| Flag | Type | Meaning |
|---|---|---|
| `--root` | path | every path a tool reads or writes stays inside it; the log is FOLDER/mcp-log.jsonl (created if missing) |
| `--share` | none\|summary\|tables | what a result may carry back to the assistant, fixed here and never changed by a tool: none (counts, sizes, hashes), summary (default: small documents whole, else counts and the first rows), tables (derived tables up to 4 MB) |
| `--peaks` | bool | also offer `spectrum get`, `spectrum ions` and `raw ms2`: the MS2 peaks of a file reach the assistant, at the --share level. Your consent, given here and never by a tool; without it no peak list leaves (needed for a model to read an MS2 spectrum) |
| `--config` | desktop\|code | print, and start nothing, what registers this program as the mzlab server: desktop = the block for Claude Desktop's claude_desktop_config.json, code = the `claude mcp add` line of Claude Code (--json: mcp-config/1) |
| `--list-tools` | bool | print the tools (the `tools` of `tools/list`) and exit; one tool per command, a new command appears by itself |

Output: JSON.

Exit codes: 0 (ok), 1 (data error; partial output), 2 (usage).

See also: `flow check`, `flow steps`.
