//! One check for the commands that take positional words only: an argument that looks like an option is an error, never a file name.

use mzlab_core::Error;
use std::io::Read;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::Outcome;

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

/// The arguments of a small command, split: its words, `--out`, and the options of its own with what they were given, in order.
#[derive(Default)]
pub(crate) struct Split {
    pub pos: Vec<String>,
    pub out: Option<PathBuf>,
    given: Vec<(&'static str, String)>,
}

/// Splits `args`. `own` lists the options the command has besides `--help` and `--out`, each with what it needs (`("--mass", "an m/z")`; `""` for a flag
/// without a value). `Err` is the answer to give at once: the help, or the usage error.
pub(crate) fn split(
    args: Vec<String>,
    help: &str,
    own: &[(&'static str, &str)],
) -> Result<Split, Outcome> {
    let mut s = Split::default();
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        if a == "--help" || a == "-h" {
            return Err(Outcome::ok(format!("{help}\n").into_bytes()));
        } else if a == "--out" {
            match it.next() {
                Some(p) => s.out = Some(PathBuf::from(p)),
                None => return Err(Outcome::fail("--out needs a path")),
            }
        } else if let Some((name, needs)) = own.iter().find(|(n, _)| *n == a) {
            let v = match needs.is_empty() {
                true => Some(String::new()),
                false => it.next(),
            };
            let v = v.ok_or_else(|| Outcome::fail(&format!("{name} needs {needs}")))?;
            s.given.push((name, v));
        } else if a.starts_with("--") {
            return Err(Outcome::fail(&format!("unknown option {a}")));
        } else {
            s.pos.push(a);
        }
    }
    Ok(s)
}

impl Split {
    /// Everything `option` was given, in order.
    pub(crate) fn all<'a>(&'a self, option: &'a str) -> impl Iterator<Item = &'a str> {
        let own = self.given.iter().filter(move |(n, _)| *n == option);
        own.map(|(_, v)| v.as_str())
    }

    /// The last value of `option`; `Some("")` for a flag that was written.
    pub(crate) fn last(&self, option: &str) -> Option<&str> {
        let mut own = self.given.iter().rev().filter(|(n, _)| *n == option);
        own.next().map(|(_, v)| v.as_str())
    }

    /// The `NAME=VALUE` pairs of `--set`.
    pub(crate) fn sets(&self) -> Result<Vec<(String, String)>, Outcome> {
        self.all("--set")
            .map(|kv| kv.split_once('=').map(|(k, v)| (k.into(), v.into())))
            .collect::<Option<_>>()
            .ok_or_else(|| Outcome::fail("--set needs NAME=VALUE"))
    }

    /// The one file of the command `what`; without one, `what` needs `needs`. A name that starts with a dash is an option, never the input: the
    /// overwrite guard of `--out` skips such arguments (pass `./-name`).
    pub(crate) fn file(&self, what: &str, needs: &str) -> Result<PathBuf, Outcome> {
        if let Some(o) = self.pos.iter().find(|a| a.starts_with('-')) {
            return Err(Outcome::fail(&format!("unknown option {o}")));
        }
        match self.pos.as_slice() {
            [f] => Ok(PathBuf::from(f)),
            [] => Err(Outcome::fail(&format!("{what} needs {needs}"))),
            _ => Err(Outcome::fail(&format!("{what} takes one file"))),
        }
    }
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
