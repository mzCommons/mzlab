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
mzlab-cli peak table run.mzML --auto         # SIM/MRM files: area, S/N, state
mzlab-cli commands --find "area of a peak" --json
```

The guides an assistant should read first are in the repository: `docs/agenti/for-agents.md` (one call per task) and `docs/agenti/cli-agenti.md`.

## 3. Claude Desktop and Claude Code through MCP
`mzlab-cli mcp` is a server that gives the same commands as tools. It opens no network and every path stays inside the folder you choose with `--root`. Let mzLab print the line to paste (it uses the path of the program that is running):

- **Claude Code**: `mzlab-cli mcp --config code --root ~/mzlab-work`, then run the `claude mcp add ...` line it prints.
- **Claude Desktop**: `mzlab-cli mcp --config desktop --root ~/mzlab-work`, then paste the block into `claude_desktop_config.json` (Settings, Developer, Edit config) and restart.
- From the app: `mzlab cli mcp --config desktop --root FOLDER`.

### Without pasting anything
In the desktop app open Settings, Assistant, «Use mzLab in an AI app…». Choose the folder the AI app may work in, then press Connect beside the app: Claude Desktop, ChatGPT and Codex, or LM Studio. Close the AI app and open it again. Disconnect takes mzLab out and leaves your other settings as they are; for Claude Desktop you do it in its own Settings, Extensions.

From a terminal: `mzlab-cli mcp --apps` lists the apps, `mzlab-cli mcp --connect codex --root ~/mzlab-work` connects one, `--disconnect codex` undoes it, and `--dry-run` shows the change first. The Codex command line reads the entry; we have not tried Claude Desktop, the ChatGPT app and LM Studio yet.

`--share none|summary|tables` sets how much of a result goes back to the model: `none` (counts, sizes, hashes), `summary` (the default: small documents, else counts and the first rows) or `tables` (derived tables up to 4 MB). Raw files are never returned. Spectra are not returned either, unless you add `--peaks` (next section). Details: `docs/agenti/mcp.md`.

### Let the assistant read MS2 peaks (`--peaks`)
To judge a transformation product, an assistant has to see the MS2 spectrum of the parent and of the candidate. Add `--peaks` to the line above and three more tools appear: `spectrum_get`, `spectrum_ions` and `raw_ms2`. The peaks they print go to the assistant, at the `--share` level you chose (`summary` gives a spectrum whole when it is under 32 KB). That is your consent, given once at the command line. A tool cannot turn it on, and without it no peak list leaves your computer. Use it only on files you may share with the AI service you use. Use `--root` on a folder that holds those files and nothing else.

Example: `mzlab-cli mcp --config code --root ~/tp-study --peaks`.

## 4. Other chatbots
mzLab speaks MCP, an open standard, so it is not tied to Claude. What changes is how each chatbot starts a local server and who pays for the tokens. Only a chatbot that runs on your computer can start `mzlab-cli mcp`; a web chatbot needs a public address, which mzLab does not offer.

- **Claude Desktop, Claude Code:** the setup above. Your Claude plan pays.
- **ChatGPT desktop app, Codex, LM Studio (models on your own computer):** one button in the desktop app, see above. Not tried in the real apps yet, so check that the tools show up.
- **Gemini CLI and other command-line agents:** they should take the same `command` and `args` as the Claude Desktop block. We have not tried them yet, so check that the tools show up before you rely on them.
- **ChatGPT on the web, other web chatbots:** not supported, because they cannot start a program on your computer.
- **A chatbot without MCP:** run the commands yourself and paste the JSON into the chat.

mzLab does not log you in to a chatbot and does not use your subscription on its own: each service lets a plan be used only inside its own apps (Claude: [Anthropic's rules](https://code.claude.com/docs/en/legal-and-compliance); Gemini CLI: [its terms](https://www.geminicli.com/docs/resources/tos-privacy)). The assistant inside Flow uses an API key that you enter yourself.

## A transformation-product study by chat
With the server running (with `--peaks` if you want the model to read MS2), ask in plain words, for example: "The parent is SMILES …, the files are in this folder. Run the TP study and tell me which products are supported by MS2, and what is missing." A good assistant will:
1. read `flow_recipe` (`tp-study`) or run `flow_auto` with the parent, then `plan_propose`, `plan_review`, `plan_execute`. These three and `read_output` take their own keys (`name`, `plan`, `inputs`, `sets`, `review_id`, `path`, `rows`), not `args` and `flags`; `mcp --list-tools --json` shows each schema;
2. `read_output` the table of the run and rank the rows by the evidence columns, not by area alone;
3. for the first rows, read the MS2 of the parent and of the candidate (`raw_ms2`) and compare them;
4. say for each product which numbers it comes from, and what the program could not decide.

The numbers (m/z, areas, levels, scores) always come from mzLab's tools. If the model writes a number that no tool returned, do not use it. Ask it for the tool call that gave it.

## Limits
- Which instruments can be read directly (Thermo, SCIEX, Agilent, Waters, Shimadzu, Bruker) and how well each was checked: `docs/reader-coverage.md`.
- The MCP server does not offer `flow run` (a run goes through `plan_review` and `plan_execute`) and offers the commands that print scan peaks only with `--peaks`; an assistant with a shell can run them.
- Please cite mzLab when its results are used: DOI 10.5281/zenodo.24946752 (`mzlab-cli --version` prints the text).
