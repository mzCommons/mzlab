//! One check for the commands that take positional words only: an argument that looks like an option is an error, never a file name.

use mzlab_core::Error;
use std::io::Read;
use std::sync::atomic::{AtomicBool, Ordering};

/// Set once by `mzlab-cli mcp`: the standard input carries the requests of the client, so no command may read it.
static CHANNEL: AtomicBool = AtomicBool::new(false);

/// From now on the standard input belongs to the MCP server alone.
pub(crate) fn keep_stdin_for_requests() {
    CHANNEL.store(true, Ordering::Relaxed);
}

/// The standard input as every command reads it; in the MCP server it is an error at once, where a read would take the next requests and never end.
pub(crate) struct Stdin;

pub(crate) fn stdin() -> Stdin {
    Stdin
}

impl Read for Stdin {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if CHANNEL.load(Ordering::Relaxed) {
            return Err(std::io::Error::other(
                "the standard input is not available through MCP: name a file or give the arguments",
            ));
        }
        std::io::stdin().read(buf)
    }
}

/// `args` without the `--` that ends the options in a shell script (`file info -- "$f"`): a file after it whose name starts with `-` gets `./` in
/// front, so every command takes it for a file.
pub(crate) fn after_dashes(args: &[String]) -> Vec<String> {
    let Some(at) = args.iter().position(|a| a == "--") else {
        return args.to_vec();
    };
    let file = |a: &String| a.starts_with('-') && std::path::Path::new(a).exists();
    let tail = args[at + 1..].iter();
    args[..at]
        .iter()
        .cloned()
        .chain(tail.map(|a| if file(a) { format!("./{a}") } else { a.clone() }))
        .collect()
}

/// `args` unchanged when none is an unknown option (a bare `-` is stdin and stays); otherwise `err.cli.usage` naming the first.
pub(crate) fn no_options(args: &[String]) -> Result<(), Error> {
    match args.iter().find(|a| a.len() > 1 && a.starts_with('-')) {
        Some(a) => Err(Error::new("err.cli.usage").with("message", format!("unknown option {a}"))),
        None => Ok(()),
    }
}

/// The bytes of the file `path`, or of the standard input when `path` is `-` (so it works on Windows too, unlike `/dev/stdin`).
pub(crate) fn read_input(path: &str) -> std::io::Result<Vec<u8>> {
    if path != "-" {
        return std::fs::read(path);
    }
    let mut v = Vec::new();
    stdin().read_to_end(&mut v)?;
    Ok(v)
}

/// The non-empty lines of the file `src` (or of stdin for `-`), a trailing `\r` cut: one name each.
pub(crate) fn names(src: &str) -> Result<Vec<String>, String> {
    let b = read_input(src).map_err(|e| format!("{src}: {e}"))?;
    let text = String::from_utf8(b).map_err(|e| format!("{src}: {e}"))?;
    Ok(text
        .lines()
        .map(|l| l.trim_end_matches('\r'))
        .filter(|l| !l.is_empty())
        .map(String::from)
        .collect())
}

#[cfg(test)]
mod tests {
    use super::{after_dashes, no_options};

    #[test]
    fn two_dashes_end_the_options() {
        let v = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(after_dashes(&v(&["a", "--b"])), v(&["a", "--b"]));
        assert_eq!(
            after_dashes(&v(&["a", "--b", "--", "c"])),
            v(&["a", "--b", "c"])
        );
        // no such file: the word stays, so the error names what was typed
        assert_eq!(after_dashes(&v(&["a", "--", "--x"])), v(&["a", "--x"]));
        let o = crate::execute(&v(&["file", "info", "--", "none.mzML"]));
        assert_eq!(o.code, 4, "{}", o.stderr);
    }

    #[test]
    fn options_are_rejected_and_stdin_is_not() {
        let v = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert!(no_options(&v(&["a.json", "-"])).is_ok());
        assert!(no_options(&v(&["a.json", "--bogus"])).is_err());
        assert!(no_options(&v(&["-x"])).is_err());
    }
}
