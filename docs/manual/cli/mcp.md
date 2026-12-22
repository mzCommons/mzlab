# AI assistants (MCP)

`mzlab-cli mcp` serves the commands of mzLab as MCP tools, for Claude Desktop and other assistants that have no shell. It runs the same commands as the terminal, with the same JSON and exit codes. It opens no network connection, deletes nothing and writes only inside the folder you give it.

## Start it

```
mzlab-cli mcp --root FOLDER [--share none|summary|tables]
```

`mzlab-cli mcp --config desktop --root FOLDER` prints the block below with the right paths; `--config code` prints the line for Claude Code.

For Claude Desktop, add the block to `claude_desktop_config.json` (Settings, Developer, Edit config):

```
{ "mcpServers": { "mzlab": { "command": "/path/to/mzlab-cli",
    "args": ["mcp", "--root", "/path/to/work-folder", "--share", "summary"] } } }
```

With the desktop app installed you need nothing else: `mzlab cli --mcp-config --root FOLDER` prints the block with the path of the app.

## What the assistant sees

`--share` decides how much of the results goes back to the assistant, and so to the provider of its model: `none`, a `summary`, or whole `tables`. `--root` and `--share` are set in the configuration only; no tool can change them.

`mzlab-cli mcp --list-tools --json` prints the tools without starting a server. Most tools are one command each, named by its path (`file_info`, `trace_xic`, `quant_targets`). `read_output` reads a file an earlier tool wrote, and `plan_propose`, `plan_review` and `plan_execute` prepare a multi-step plan, show it and run it.

## Results stay yours

The assistant proposes; mzLab computes with the rules written in its code and returns the evidence. Check what an assistant concludes from the numbers, as you would with any colleague.
