# Use mzLab from Claude in 5 minutes

mzLab's command line, `mzlab-cli`, is one file and needs nothing else installed. It reads your mzML and vendor files on your computer and prints JSON that an assistant can read. Your files are not sent anywhere by mzLab (what an assistant then sees of the results is your choice, below).

## 1. Get the program
- **Linux or Mac**: `curl -fsSL https://raw.githubusercontent.com/mzCommons/mzlab/main/tools/install.sh | sh`. It picks the file for your system, checks it against `SHA256SUMS` and puts it in `~/.local/bin` (no sudo). Add `--dry-run` to see what it would do.
- **Windows**: in PowerShell, `curl.exe -LO https://github.com/mzCommons/mzlab/releases/latest/download/mzlab-cli-windows-x86_64.exe` (`-aarch64` on a Windows ARM PC) and the same for `SHA256SUMS`, then compare `Get-FileHash mzlab-cli-windows-x86_64.exe` with its line in `SHA256SUMS`. If the [latest release](https://github.com/mzCommons/mzlab/releases/latest) also lists `mzlab-cli-windows-x86_64.zip`, take that one: it is the same program in less than half the size.
- **Mac, file saved with a browser**: macOS may refuse it; run `xattr -d com.apple.quarantine <file>` once and `chmod +x <file>`. Files fetched with `curl` or `install.sh` run as they are.
- **You already have the desktop app**: it contains the same program. Use `mzlab cli ...` instead of `mzlab-cli ...` (the program is `Contents/MacOS/mzlab` inside the app on a Mac, `mzlab.exe` on Windows, the AppImage on Linux).
- From the source: `cargo build --profile cli -p mzlab-cli` (the file is in `target/cli/`).

The MCP server (section 3) needs version 1.0.2 or later. `mzlab-cli mcp --list-tools --json` prints its tools.

## 2. Claude Code, Cowork or any assistant with a shell
Nothing to configure: the assistant runs the commands. Tell it where the files are and ask for what you need. It finds the right command with `mzlab-cli commands --find "WORDS" --json`, and every command takes `--json` (stable keys, distinct exit codes, data on stdout, progress on stderr). A first session:

```
mzlab-cli file info run.mzML --json          # what the file holds
mzlab-cli trace chrom run.mzML --id tic      # a chromatogram
mzlab-cli peak table run.mzML --auto         # every peak: area, S/N, state
mzlab-cli commands --find "area of a peak" --json
```

The guides an assistant should read first are in the repository: `docs/agenti/for-agents.md` (one call per task) and `docs/agenti/cli-agenti.md`.

## 3. Claude Desktop and Claude Code through MCP
`mzlab-cli mcp` is a server that gives the same commands as tools. It opens no network and every path stays inside the folder you choose with `--root`. Let mzLab print the line to paste (it uses the path of the program that is running):

- **Claude Code**: `mzlab-cli mcp --config code --root ~/mzlab-work`, then run the `claude mcp add ...` line it prints.
- **Claude Desktop**: `mzlab-cli mcp --config desktop --root ~/mzlab-work`, then paste the block into `claude_desktop_config.json` (Settings, Developer, Edit config) and restart.
- From the app: `mzlab cli mcp --config desktop --root FOLDER`.

`--share none|summary|tables` sets how much of a result goes back to the model: `none` (counts, sizes, hashes), `summary` (the default: small documents, else counts and the first rows) or `tables` (derived tables up to 4 MB). Spectra and raw files are never returned. Details: `docs/agenti/mcp.md`.

## Limits
- Which instruments can be read directly (Thermo, SCIEX, Agilent, Waters, Shimadzu, Bruker) and how well each was checked: `docs/reader-coverage.md`.
- The MCP server does not offer `flow run` and the commands that dump scan peaks; an assistant with a shell can run them.
- Please cite mzLab when its results are used: DOI 10.5281/zenodo.24946752 (`mzlab-cli --version` prints the text).
