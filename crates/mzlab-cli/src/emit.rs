//! `emit`: where the text of a command goes, the standard output or the file of `--out` (a failed write is `err.cli.out`, exit 6);
//! `text_in`: where the text of a request comes from, a path or the standard input; `request`: the whole of a command that is only
//! `REQUEST.json|- [--out PATH]`.

use std::path::{Path, PathBuf};

use mzlab_core::error::Error;

use crate::Outcome;

/// Writes `bytes` whole or not at all: a temporary file of the same folder, then a rename, so a failed write leaves the old file as it was. A
/// symlink is written through; a device or pipe (`/dev/stdout`) is written in place.
pub(crate) fn write_whole(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let target = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    if target.exists() && !target.is_file() {
        return std::fs::write(&target, bytes);
    }
    let name = target
        .file_name()
        .map_or(String::new(), |n| n.to_string_lossy().into_owned());
    let part = target.with_file_name(format!(".{name}.{}.part", crate::flow_out::lock::pid()));
    let done = std::fs::write(&part, bytes).and_then(|_| std::fs::rename(&part, &target));
    if done.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    done
}

/// The text of a path, or of the standard input for `-`; the error names the path (`<path>: <cause>`).
pub(crate) fn text_in(src: &str) -> Result<String, String> {
    if src != "-" {
        return std::fs::read_to_string(src).map_err(|e| format!("{src}: {e}"));
    }
    let mut t = String::new();
    std::io::Read::read_to_string(&mut crate::argv::stdin(), &mut t).map_err(|e| e.to_string())?;
    Ok(t)
}

/// The text to the standard output, or to the file of `--out`.
pub(crate) fn emit(t: impl Into<Vec<u8>>, out: &Option<PathBuf>) -> Outcome {
    let t: Vec<u8> = t.into();
    match out {
        None => Outcome::ok(t),
        Some(p) => write_whole(p, &t).map_or_else(
            |e| {
                Outcome::fail_error(
                    &Error::new("err.cli.out")
                        .with("path", p.display())
                        .with("detail", e),
                )
            },
            |_| Outcome::ok(Vec::new()),
        ),
    }
}

/// A command that takes one request and `--out` only (`NAME REQUEST.json|- [--out PATH]`): `answer` turns the text of the request into the
/// JSON of the answer, written as one line. `name` is the command in the error for a missing or extra request.
pub(crate) fn request(
    args: Vec<String>,
    help: &str,
    name: &str,
    answer: impl FnOnce(&str) -> Result<String, Outcome>,
) -> Outcome {
    let (mut pos, mut out) = (Vec::new(), None);
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--help" | "-h" => return Outcome::ok(format!("{help}\n").into_bytes()),
            "--out" => match it.next() {
                Some(p) => out = Some(PathBuf::from(p)),
                None => return Outcome::fail("--out needs a path"),
            },
            o if o.starts_with("--") => return Outcome::fail(&format!("unknown option {o}")),
            _ => pos.push(a),
        }
    }
    let [src] = pos.as_slice() else {
        return Outcome::fail(&format!(
            "{name} needs one request file (or - for the standard input)"
        ));
    };
    let text = match text_in(src) {
        Ok(t) => t,
        Err(e) => return Outcome::fail(&e),
    };
    match answer(&text) {
        Ok(j) => emit(format!("{j}\n"), &out),
        Err(o) => o,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn an_output_that_cannot_be_written_keeps_path_and_cause_apart() {
        let to = std::path::PathBuf::from("/no-such-folder-of-mzlab/x.json");
        let o = crate::emit("x", &Some(to.clone()));
        assert_eq!(o.code, 6);
        let e = o.error.unwrap();
        assert_eq!(e.params[0], ("path".to_string(), to.display().to_string()));
        assert_eq!(e.params[1].0, "detail");
        assert!(
            o.stderr.starts_with(
                "error: The output /no-such-folder-of-mzlab/x.json cannot be written."
            ),
            "{}",
            o.stderr
        );
    }
}
