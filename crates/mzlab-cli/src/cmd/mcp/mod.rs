//! `mzlab-cli mcp`: a stdio MCP server over the CLI. Every tool runs a command in-process (`crate::execute`), so the JSON and the exit code are
//! those of the shell; the tools come from the command table. `--share` is set only here, on the command line, never by a call.

pub mod apps;
mod config;
mod log;
mod notes;
mod own;
mod paths;
pub(crate) use paths::everyday;
mod plan;
mod rpc;
mod schema;
mod share;
mod tools;

#[cfg(test)]
pub(crate) mod tests;
#[cfg(test)]
mod tests_args;
#[cfg(test)]
mod tests_guard;
#[cfg(test)]
mod tests_peaks;
#[cfg(test)]
mod tests_plan;
#[cfg(test)]
mod tests_schema;

use std::io::{BufRead, Read, Write};
use std::path::PathBuf;

use mzlab_core::error::Error;

use crate::Outcome;
pub(crate) use config::quote;
pub use config::via_app;

pub(crate) const HELP: &str = "mzlab-cli mcp: MCP server

It runs on stdio, so an assistant such as Claude Desktop or Cowork can use mzLab without a shell.

usage: mzlab-cli mcp --root FOLDER [--share none|summary|tables] [--peaks]
       mzlab-cli mcp --config desktop|code --root FOLDER [--share none|summary|tables] [--peaks] [--json]
       mzlab-cli mcp --list-tools [--peaks] [--json]
       mzlab-cli mcp --apps [--json]
       mzlab-cli mcp --connect APP --root FOLDER [--share none|summary|tables] [--peaks] [--dry-run] [--json]
       mzlab-cli mcp --disconnect APP [--dry-run] [--json]

  --root FOLDER      every path a tool reads or writes stays inside it; the log is FOLDER/mcp-log.jsonl (created if missing)
  --share LEVEL      what a result may carry back to the assistant, fixed here and never changed by a tool: none (counts, sizes, hashes),
                     summary (default: small documents whole, else counts and the first rows), tables (derived tables up to 4 MB)
  --peaks            also offer `spectrum get`, `spectrum ions` and `raw ms2`: the MS2 peaks of a file reach the assistant, at the --share level.
                     Your consent, given here and never by a tool; without it no peak list leaves (needed for a model to read an MS2 spectrum)
  --config CLIENT    print, and start nothing, what registers this program as the mzlab server: desktop = the block for Claude Desktop's
                     claude_desktop_config.json, code = the `claude mcp add` line of Claude Code (--json: mcp-config/1)
  --apps             the AI apps of this computer: found, connected, last used (--json: mcp-apps/1)
  --connect APP      register mzLab in an AI app, keeping the rest of its settings and a copy of the file: codex (ChatGPT and Codex), lmstudio.
                     claude writes FOLDER/mzLab.mcpb: open it and Claude Desktop asks to install it (--json: mcp-connect/1)
  --disconnect APP   take only mzLab out of the settings of codex or lmstudio; restart the app after either
  --dry-run          with --connect and --disconnect: say what would change and write nothing
  --list-tools       print the tools (the `tools` of `tools/list`) and exit; one tool per command, a new command appears by itself
  --json             accepted (the server output is always JSON); with --config, --apps, --connect it gives their document

Tools: every command except `flow run` (named by its path: flow_check), plan_propose, plan_review, plan_execute (runs only a reviewed plan
whose inputs still have the SHA-256 of the review) and read_output. Raw spectra, mzML and vendor files are never returned (with --peaks the peaks of `spectrum get`, `spectrum ions` and `raw ms2` are); nothing deletes
files, writes outside the root or opens the network. Setup: docs/agenti/mcp.md. Exit codes: 0 the input closed, 2 usage, 6 the root cannot be made.
";

/// What a client may read back from a result: nothing but counts and hashes, a capped summary (default), or the derived tables up to 4 MB.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Share {
    None,
    Summary,
    Tables,
}

impl Share {
    fn parse(s: &str) -> Option<Share> {
        match s {
            "none" => Some(Share::None),
            "summary" => Some(Share::Summary),
            "tables" => Some(Share::Tables),
            _ => None,
        }
    }

    pub(crate) fn name(self) -> &'static str {
        match self {
            Share::None => "none",
            Share::Summary => "summary",
            Share::Tables => "tables",
        }
    }
}

/// The state of one server: the folder every path stays inside, the sharing level and the log.
pub(crate) struct Server {
    pub root: PathBuf,
    pub share: Share,
    /// `--peaks`: the commands that print scan peaks are tools too.
    pub peaks: bool,
    pub log: log::McpLog,
}

fn usage(message: String) -> Outcome {
    Outcome::fail_error(&Error::new("err.cli.usage").with("message", message))
}

/// `mcp`: the options, then `--list-tools` prints the generated catalog or the server reads requests from stdin until it closes.
pub(crate) fn run(args: Vec<String>) -> Outcome {
    let (mut root, mut share, mut list, mut peaks) = (None, Share::Summary, false, false);
    let (mut client, mut json) = (None, false);
    let mut own = own::Own::default();
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--list-tools" => list = true,
            "--json" => json = true,
            "--peaks" => peaks = true,
            "--dry-run" => own.dry = true,
            "--apps" => own.list = true,
            "--connect" => own.connect = Some(it.next().unwrap_or_default()),
            "--disconnect" => own.disconnect = Some(it.next().unwrap_or_default()),
            "--config" => client = it.next(),
            "--root" => root = it.next(),
            "--share" => match it.next().as_deref().and_then(Share::parse) {
                Some(s) => share = s,
                None => return usage("--share is none, summary or tables".into()),
            },
            "--help" => return Outcome::ok(HELP.as_bytes().to_vec()),
            _ => return usage(format!("unknown argument {a}")),
        }
    }
    if own.asked() {
        return own.answer(root, share.name(), peaks, json);
    }
    if let Some(c) = client {
        let Some(r) = root else {
            return usage(
                "--config needs --root FOLDER: the only folder the assistant may read and write"
                    .into(),
            );
        };
        return match config::answer(&c, &r, share.name(), peaks, json) {
            Ok(t) => Outcome::ok(format!("{t}\n").into_bytes()),
            Err(e) => usage(e),
        };
    }
    if list {
        return Outcome::ok(rpc::list_tools_text_with(peaks).into_bytes());
    }
    let Some(root) = root else {
        return usage("mcp needs --root FOLDER (or --list-tools)".into());
    };
    let root = match std::fs::create_dir_all(&root).and_then(|_| std::fs::canonicalize(&root)) {
        Ok(r) => r,
        Err(e) => {
            let e = Error::new("err.cli.out")
                .with("path", &root)
                .with("detail", e);
            return Outcome::fail_error(&e);
        }
    };
    // a file a plan or a value names without its folder is one of the root, not of wherever the client started this program
    if let Err(e) = std::env::set_current_dir(paths::everyday(&root.to_string_lossy())) {
        let e = Error::new("err.cli.out")
            .with("path", root.display())
            .with("detail", e);
        return Outcome::fail_error(&e);
    }
    let mut server = Server {
        log: log::McpLog::new(&root),
        root,
        share,
        peaks,
    };
    crate::argv::keep_stdin_for_requests();
    let (stdin, stdout) = (std::io::stdin(), std::io::stdout());
    let lost = serve(&mut server, stdin.lock(), &mut stdout.lock()).err();
    crate::stderr::after_lines(Outcome::ok(Vec::new()), lost)
}

/// The longest request line read: a call is a few KB; a longer line is refused instead of held in memory.
pub(crate) const MAX_LINE: u64 = 8 * 1024 * 1024;

/// One JSON-RPC message per line in, one per line out; a notification gets no answer. Ends when the input closes, or with the error
/// of an answer that could not be written.
pub(crate) fn serve(
    server: &mut Server,
    mut input: impl BufRead,
    out: &mut impl Write,
) -> std::io::Result<()> {
    loop {
        let mut raw = Vec::new();
        // bytes, not `lines()`: a line that is not UTF-8 is a parse error for that line, not the end of the server
        let mut limited = (&mut input).take(MAX_LINE + 1);
        loop {
            match limited.read_until(b'\n', &mut raw) {
                Ok(0) => {
                    if raw.is_empty() {
                        return Ok(());
                    }
                    break;
                }
                Ok(_) => break,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(_) => return Ok(()),
            }
        }
        let ended = raw.last() == Some(&b'\n');
        let too_long = raw.len() as u64 > MAX_LINE;
        if too_long && !ended {
            // drop the rest of the line without keeping it; skip when `\n` was already read so the next request stays intact
            while let Ok(buf) = input.fill_buf() {
                if buf.is_empty() {
                    break;
                }
                let end = buf.iter().position(|b| *b == b'\n');
                let n = end.map_or(buf.len(), |i| i + 1);
                input.consume(n);
                if end.is_some() {
                    break;
                }
            }
        }
        let answer = if too_long {
            Some(rpc::too_long())
        } else {
            let Ok(line) = std::str::from_utf8(&raw) else {
                // Invalid UTF-8 inside a JSON string would otherwise turn into U+FFFD and execute.
                if let Some(answer) = rpc::handle(server, "{") {
                    writeln!(out, "{answer}").and_then(|_| out.flush())?;
                }
                continue;
            };
            if line.trim().is_empty() {
                continue;
            }
            rpc::handle(server, line)
        };
        let Some(answer) = answer else { continue };
        writeln!(out, "{answer}").and_then(|_| out.flush())?;
    }
}
