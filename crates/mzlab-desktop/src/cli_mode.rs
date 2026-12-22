//! `mzlab cli ...`: the app program is also the command line. Same engine and same answers as `mzlab-cli` (`mzlab_cli::entry`),
//! so whoever installs only the app has the CLI and the MCP server with nothing else to install. `mzlab cli --mcp-config --root
//! FOLDER` prints the block for `claude_desktop_config.json` with the path of this very program. Nothing is added to the PATH.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// The arguments after `cli`, when the program was started as `mzlab cli ...`.
pub fn cli_args(args: &[OsString]) -> Option<&[OsString]> {
    match args.split_first() {
        Some((first, rest)) if first == "cli" => Some(rest),
        _ => None,
    }
}

/// The `mcpServers` block for Claude Desktop that starts the server through the app program.
pub fn mcp_config(exe: &Path, root: &str, share: &str) -> String {
    let doc = serde_json::json!({ "mcpServers": { "mzlab": {
        "command": exe.to_string_lossy(),
        "args": ["cli", "mcp", "--root", root, "--share", share],
    } } });
    serde_json::to_string_pretty(&doc).unwrap_or_default()
}

/// `--mcp-config [--root F] [--share none|summary|tables]`: the text to print, or the error text (exit 2).
fn config_answer(exe: &Path, rest: &[OsString]) -> Result<String, String> {
    let (mut root, mut share) = (None, "summary".to_string());
    let mut it = rest
        .iter()
        .skip(1)
        .map(|a| a.to_string_lossy().into_owned());
    while let Some(a) = it.next() {
        match (a.as_str(), it.next()) {
            ("--root", Some(v)) => root = Some(v),
            ("--share", Some(v)) if ["none", "summary", "tables"].contains(&v.as_str()) => {
                share = v
            }
            _ => {
                return Err(format!(
                "unknown or incomplete option {a}; use --root FOLDER [--share none|summary|tables]"
            ))
            }
        }
    }
    let root =
        root.ok_or("--root FOLDER is required: the only folder the assistant may read and write")?;
    Ok(mcp_config(exe, &root, &share))
}

/// Prints the answer of `--mcp-config` and gives the exit code. Through the CLI writer: a reader that stops early (`| grep -q`) closes the
/// pipe, and `println!` would then abort the program.
pub fn print_config(exe: &Path, rest: &[OsString], out: &mut impl std::io::Write) -> u8 {
    let (code, stdout) = match config_answer(exe, rest) {
        Ok(t) => (0, format!("{t}\n").into_bytes()),
        Err(e) => {
            mzlab_cli::stderr::put(format_args!("error: {e}\n"));
            (2, Vec::new())
        }
    };
    let answer = mzlab_cli::Outcome {
        code,
        stdout,
        stderr: String::new(),
        error: None,
    };
    mzlab_cli::error_text::write_stdout(&answer, out)
}

/// The program an assistant must start: inside an AppImage the running binary sits in a temporary mount that vanishes
/// at exit, so the AppImage file itself (`$APPIMAGE`) is the path to keep.
fn program_path() -> PathBuf {
    std::env::var_os("APPIMAGE")
        .map(PathBuf::from)
        .filter(|p| p.is_file())
        .unwrap_or_else(|| std::env::current_exe().unwrap_or_default())
}

/// Runs `mzlab cli ...` when the arguments ask for it; returns the exit code, or None for the normal window start.
pub fn dispatch(args: &[OsString]) -> Option<u8> {
    let rest = cli_args(args)?;
    attach_console();
    if rest.first().is_some_and(|a| a == "--mcp-config") {
        return Some(print_config(
            &program_path(),
            rest,
            &mut std::io::stdout().lock(),
        ));
    }
    mzlab_cli::entry::via_app();
    Some(mzlab_cli::entry::run_os(rest.to_vec()))
}

/// `dispatch` on the arguments of this process.
pub fn dispatch_env() -> Option<u8> {
    dispatch(&std::env::args_os().skip(1).collect::<Vec<_>>())
}

/// The Windows app has no console of its own: join the one of the parent, or take its own pipes as they are.
#[cfg(windows)]
fn attach_console() {
    use std::os::windows::io::IntoRawHandle;
    unsafe extern "system" {
        fn AttachConsole(pid: u32) -> i32;
        fn GetStdHandle(n: u32) -> isize;
        fn SetStdHandle(n: u32, h: isize) -> i32;
    }
    // ATTACH_PARENT_PROCESS, STD_OUTPUT_HANDLE, STD_ERROR_HANDLE
    const OUT: [u32; 2] = [-11i32 as u32, -12i32 as u32];
    unsafe {
        AttachConsole(u32::MAX);
        for n in OUT {
            let h = GetStdHandle(n);
            if h == 0 || h == -1 {
                if let Ok(f) = std::fs::OpenOptions::new().write(true).open("CONOUT$") {
                    SetStdHandle(n, f.into_raw_handle() as isize);
                }
            }
        }
    }
}

#[cfg(not(windows))]
fn attach_console() {}
