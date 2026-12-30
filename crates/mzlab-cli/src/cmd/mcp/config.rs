//! `mzlab-cli mcp --config desktop|code`: the text that registers this program as the `mzlab` MCP server, ready to paste: the `mcpServers` block of
//! Claude Desktop's `claude_desktop_config.json`, or the `claude mcp add` line of Claude Code. It starts nothing and reads no file. The program is the
//! running one (the AppImage file inside an AppImage), so the app (`mzlab cli ...`, which calls `via_app`) prints its own path and `cli` first.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use crate::extract::jstr;

static VIA_APP: AtomicBool = AtomicBool::new(false);

/// The desktop app calls this before it runs the CLI: the program to register then needs `cli` before the command.
pub fn via_app() {
    VIA_APP.store(true, Ordering::Relaxed);
}

/// The program an assistant must start: inside an AppImage the running binary sits in a temporary mount that vanishes at exit, so the
/// AppImage file itself (`$APPIMAGE`) is the path to keep.
pub fn program_path() -> PathBuf {
    std::env::var_os("APPIMAGE")
        .map(PathBuf::from)
        .filter(|p| p.is_file())
        .unwrap_or_else(|| std::env::current_exe().unwrap_or_default())
}

/// The program to register and whether it needs `cli` first (the app).
pub(super) fn program() -> (PathBuf, bool) {
    (program_path(), VIA_APP.load(Ordering::Relaxed))
}

/// The arguments after the program: `[cli] mcp --root ROOT --share SHARE`.
pub(super) fn arguments(via_app: bool, root: &str, share: &str, peaks: bool) -> Vec<String> {
    let mut a: Vec<String> = if via_app { vec!["cli".into()] } else { vec![] };
    a.extend(["mcp", "--root", root, "--share", share].map(String::from));
    if peaks {
        a.push("--peaks".into());
    }
    a
}

/// One shell word: as it is when it has only safe characters, else in single quotes (POSIX shells and PowerShell).
pub(crate) fn quote(s: &str) -> String {
    let safe = |c: char| c.is_ascii_alphanumeric() || "_./:=@%+-".contains(c);
    if !s.is_empty() && s.chars().all(safe) {
        s.to_string()
    } else {
        format!("'{}'", s.replace('\'', "'\\''"))
    }
}

/// The paste-ready text of `client` (`desktop` or `code`) for the program `exe` with the folder `root` and the sharing level `share`.
pub(crate) fn text(
    client: &str,
    exe: &Path,
    via_app: bool,
    root: &str,
    share: &str,
    peaks: bool,
) -> Result<String, String> {
    let (cmd, args) = (
        exe.to_string_lossy(),
        arguments(via_app, root, share, peaks),
    );
    match client {
        "desktop" => Ok(format!(
            "{{\n  \"mcpServers\": {{\n    \"mzlab\": {{\n      \"command\": {},\n      \"args\": [{}]\n    }}\n  }}\n}}",
            jstr(&cmd),
            args.iter().map(|a| jstr(a)).collect::<Vec<_>>().join(", ")
        )),
        "code" => Ok(format!(
            "claude mcp add mzlab -- {} {}",
            quote(&cmd),
            args.iter().map(|a| quote(a)).collect::<Vec<_>>().join(" ")
        )),
        _ => Err("--config is desktop (Claude Desktop) or code (Claude Code)".into()),
    }
}

/// The answer of `--config`: the text, or with `--json` `mcp-config/1`.
pub(crate) fn answer(
    client: &str,
    root: &str,
    share: &str,
    peaks: bool,
    json: bool,
) -> Result<String, String> {
    let (exe, via) = program();
    // an absolute root: the assistant starts the server from another folder
    let root = std::path::absolute(root).map_err(|e| format!("--root {root}: {e}"))?;
    let root = root.to_string_lossy();
    let t = text(client, &exe, via, &root, share, peaks)?;
    if !json {
        return Ok(t);
    }
    Ok(format!(
        "{{\"schema\":\"mcp-config/1\",\"client\":{},\"program\":{},\"args\":[{}],\"root\":{},\"share\":{},\"text\":{}}}",
        jstr(client),
        jstr(&exe.to_string_lossy()),
        arguments(via, &root, share, peaks).iter().map(|a| jstr(a)).collect::<Vec<_>>().join(","),
        jstr(&root),
        jstr(share),
        jstr(&t)
    ))
}
