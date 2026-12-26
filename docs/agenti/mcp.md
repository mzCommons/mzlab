# `mzlab-cli mcp`: mzLab as MCP tools for Claude Desktop and other clients

A stdio server inside the CLI binary, for assistants that have no shell. It runs the same commands as the shell (`crate::execute`, same JSON and exit codes). It opens no network, deletes nothing and writes only inside its root. The site keeps its built-in assistant: a stdio server cannot run in a browser page (technical limit). The desktop app has it: its program is also the CLI (`mzlab cli ...`).

**Rule.** Each function of the site or app behaves the same in the CLI (`--json`) and in MCP. The tools come from the CLI catalog, so a function with no CLI command is incomplete for MCP too. Declared exceptions: `--root` and `--share` (set at start), vendor files that `read_output` cannot read, `--events`.

## Start it
`mzlab-cli mcp --root FOLDER [--share none|summary|tables]`. Claude Desktop (`claude_desktop_config.json`, Settings, Developer, Edit config):

```json
{ "mcpServers": { "mzlab": { "command": "/path/to/mzlab-cli",
    "args": ["mcp", "--root", "/path/to/work-folder", "--share", "summary"] } } }
```

`mzlab-cli mcp --config desktop|code --root FOLDER [--share ...] [--json]` prints that block, or the `claude mcp add` line of Claude Code, with the path of the running program (`mcp-config/1` with `--json`); it starts nothing. `--share` and `--root` are set here only; no tool changes them. `mzlab-cli mcp --list-tools --json` prints the tools without starting a server.

## From the desktop app (nothing else to install)
- The app program runs the same CLI with no window: `mzlab cli mcp --root FOLDER`, `mzlab cli commands --json`, any command of the table. `cli_mode.rs` in `crates/mzlab-desktop/src` calls `mzlab_cli::entry::run_os`: same bytes and exit codes as `mzlab-cli`.
- `mzlab cli --mcp-config --root FOLDER [--share none|summary|tables]` prints the block for `claude_desktop_config.json` with the path of the running program (`command` = the app, `args` = `cli mcp ...`). Paste it as above.
- The program is `Contents/MacOS/mzlab` inside `mzlab.app` on macOS, `mzlab.exe` in the install folder on Windows, the AppImage or `mzlab` on Linux.
  `"command"` per system (the `args` stay `["cli", "mcp", "--root", FOLDER, "--share", "summary"]`; JSON doubles every Windows backslash):
  macOS `"/Applications/mzLab.app/Contents/MacOS/mzlab"`, Windows `"C:\\Users\\<name>\\AppData\\Local\\mzLab\\mzlab.exe"` (per-user install; `mzlab cli --mcp-config` prints the real path), Linux `"/usr/bin/mzlab"` (.deb) or the AppImage path.
- The app never changes the PATH. To type `mzlab` in a terminal, link it yourself (`ln -s .../mzlab /usr/local/bin/mzlab`, or add its folder to PATH on Windows).
- Windows: the app has no console of its own; it joins the one of the terminal that started it, or uses the pipes of its parent (Claude Desktop).
- Test: `crates/mzlab-desktop/tests/cli_mode.rs`; the step "App as command line" of `desktop.yml` runs the built app on every system, and `tools/mcp_stdio_check.py` starts it as a server there (initialize and tools/list over stdio, only JSON-RPC on stdout, the same tools as `--list-tools`; `tests/test_mcp_stdio_check.py` runs it on `mzlab-cli`).

## Tools
- `tools/list` (under 100 KB, a test pins it) gives every tool an input schema read from the catalog, not written by hand: `args` (positional strings, `minItems` when one is required) and `flags` with one typed property per flag (string, number, integer, boolean, enum, a list for a repeated flag; `required` where the usage line requires it, absent when nothing is). The flags of the table line have a description; those that only the command's own help names follow with their type alone (`catalog::full::flags`), so the list stays under its cap. `flags: {"help": true}` gives the help of any tool.
- The description of a tool is the summary and the usage line without the words of the command: they are the name of the tool, and `initialize` says so once. What every tool repeats goes there, not in the list.
- One per command of the table, named by its path (`flow_check`, `quant_targets`), generated: a new command appears with no edit of the server. Input: `args` (positional strings) and `flags` (`{"out": "x.csv", "set": ["a.b=1", "c.d=2"], "dry-run": true}`; a list repeats the flag). `--json` is added where the command has it.
- A wrong shape is an `error/1` that says the right one: a key beside `args` and `flags`, `args` as a string, a switch with a value, a list for a flag that takes one value.
- Not tools (`NOT_TOOLS` in `tools.rs`): `flow run`, `db normative` and `file fetch` (network), the commands that dump scan peaks (`spectrum get|export|ions`, `raw scan|profile|ms2`, `dad spectrum`), `completions`, `mcp`. Exception: `mzlab-cli mcp --peaks` (the person's consent, set at start like `--share`) turns `spectrum get`, `spectrum ions` and `raw ms2` into tools (`PEAK_TOOLS`); their output goes through the same `--share` filter. `raw scan|profile`, `spectrum export` and `dad spectrum` stay out (bulk data). `--peaks` is in `--config` and `--list-tools` too.
- `plan_propose(name, plan)` writes `ROOT/plans/NAME.json` and returns `flowcheck/1`. `plan_review(name, inputs, sets)` returns `{review_id, flowdry}` (`flowdry/1`); `review_id` is the SHA-256 of the plan, the `--set` list and every input file (with the root itself as input, not the server's log, `reviews/` and `plans/`).
- `plan_execute(review_id)` runs `flow run` into `ROOT/runs/NAME` only when that hash still holds, else `err.mcp.review.stale` (exit 3) and nothing runs; an unknown id is `err.mcp.review.unknown` (exit 5). The files of the run are the bytes of `flow run` on the same plan and inputs.
- `read_output(path, rows)` reads a csv, tsv, json, jsonl, txt, md or mztab file under the root; any other kind (mzML, vendor files) is `err.mcp.read.kind`.
- A `--names FILE` flag (`sample vars`, `sample roles`) must be a text list: an XML file (mzML) or a file with NUL bytes is `err.mcp.names.kind`, and so is a path that is not a regular file (a FIFO is never opened). `--names` written inside `args` is `err.mcp.names.positional`. Known limit: the CLI opens the path again after the check (check, then read); closing it means handing the checked bytes to the CLI.

## What a result carries (`--share`)
- `none`: a digest (`digest: true`, bytes, SHA-256, counts per member, numbers); no row, no string from a file. `summary` (default): a document under 32 KB with strings under 300 characters as it is, else the digest with scalars and the first 10 rows, fewer when they would not fit 32 KB (the digest then has `truncated` with `head_rows` and how to get the rest). `tables`: the document up to 4 MB.
- mzLab's own texts (`commands`, `schema`, `flow steps|defaults|recipe`, `llm tools`, any `--help`; `OWN_DOCS` in `tools.rs`) hold nothing of the user's files: every level gives them whole up to 32 KB; a larger one is the digest with `part`, how to ask for less; `commands` over 32 KB keeps every command and leaves out `flag_help`.
- A failure is an `error/1` at every level, strings capped, also for a command without a JSON form. A result says in `_meta.mzlab` that it is data (`untrusted_data`), with the exit code and the level.
- The `warning:`, `note:`, `hint:` and `warn.KEY:` lines (a file read in part: `warn.file.truncated: ...`) that the command prints on stderr follow as a second text block: at most 20 lines of 600 characters, and only their number at `none`. A command must print them with `said::say`, because a plain `eprintln!` never reaches the client (`said.rs`, `notes.rs`); a runner with its own threads hands them the listener (`FileRunner::ear`).
- Every path is confined to `--root`: `..`, an absolute path or a symlink out of it is `err.mcp.path.outside` (exit 2), also inside a value the usage line does not call a path (`NAME=@FILE`, `A,B`, a SPEC; `paths.rs`; a SMILES with `/` passes). A folder argument that holds a link leading out of the root, at any depth, is refused too and the answer names the link; so is a `.wiff` whose `.wiff.scan` is such a link. Links that stay in the root are followed, each folder once.
- One call runs at a time. `ping` and `notifications/cancelled` are read after the running call ends, and a cancelled call is still answered.
- The same root holds for a file name inside a plan, a manifest or a campaign folder (`crates/mzlab-cli/src/fence.rs`). In every use of the CLI, a plan names files under its own folder or the `--in` folders, and a cache index names files under its run folder.
- The server works in the root, so a relative name is always one of the root. A lone `-` (standard input) is refused and no command can read the standard input (`argv::stdin`): it carries the requests; `--events` is refused (it writes the stream).
- `ROOT/mcp-log.jsonl` (`llmlog/1`) gets a `tool_call_start` (SHA-256 and size of the arguments) and a `tool_call_end` (exit code, SHA-256 and size of what was returned) for every call.

Code: `crates/mzlab-cli/src/cmd/mcp/` (`rpc.rs` protocol, `tools.rs` generation and arguments, `paths.rs` what a call may name, `share.rs` levels, `notes.rs` warnings of a command, `plan.rs` plan flow, `log.rs`). Tests: `tests.rs`, `tests_args.rs`, `tests_plan.rs` there, `crates/mzlab-cli/tests/mcp_server_process.rs` (the real binary), `crates/mzlab-cli/tests/mcp_flow_parity.rs` (Flow by tool calls leaves the bytes of Flow by commands: MRM, full scan, DDA, DIA, a reviewed plan, errors, a cut file). Study: mzLab for AI agents, part 2 (private).
