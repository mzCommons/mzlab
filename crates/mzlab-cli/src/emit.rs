//! `emit`: where the text of a command goes, the standard output or the file of `--out` (a failed write is `err.cli.out`, exit 6);
//! `text_in`: where the text of a request comes from, a path or the standard input; `request`: the whole of a command that is only
//! `REQUEST.json|- [--out PATH]`.

use std::path::{Path, PathBuf};

use mzlab_core::error::Error;

use crate::argv::split;
use crate::Outcome;

/// Writes `bytes` whole or not at all: a temporary file of the same folder, then a rename, so a failed write leaves the old file as it was. A
/// symlink is written through; a device or pipe (`/dev/stdout`) is written in place.
pub(crate) fn write_whole(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let target = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    if target.exists() && !target.is_file() {
        return std::fs::write(&target, bytes);
    }
    staged(&target, |f| std::io::Write::write_all(f, bytes))
}

/// Write beside the destination. Only the creator of a part may remove it.
fn staged(
    path: &Path,
    write: impl FnOnce(&mut std::fs::File) -> std::io::Result<()>,
) -> std::io::Result<()> {
    let (part, mut file) = new_part(path)?;
    let done = write(&mut file).and_then(|_| file.sync_all());
    drop(file);
    let done = done.and_then(|_| std::fs::rename(&part, path));
    if done.is_err() {
        let _ = std::fs::remove_file(part);
    }
    done
}

/// A part that did not exist. One left by a killed process with the same number (a container starts them all alike) must not stop every later
/// write, and it is not ours to remove: the next free name is taken.
fn new_part(path: &Path) -> std::io::Result<(PathBuf, std::fs::File)> {
    let first = crate::flow_out::lock::part_of(path);
    let mut part = first.clone();
    for n in 2..=100 {
        match std::fs::File::create_new(&part) {
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                part = first.with_extension(format!("{n}.part"));
            }
            done => return done.map(|f| (part, f)),
        }
    }
    Err(std::io::ErrorKind::AlreadyExists.into())
}

/// `to` made from `from` with no second copy of the bytes (a hard link, gigabytes for a large run), also over an output already there, which is
/// replaced only by a whole file. Another filesystem needs a staged copy.
pub(crate) fn publish(from: &Path, to: &Path) -> std::io::Result<()> {
    if std::fs::hard_link(from, to).is_ok() {
        return Ok(());
    }
    let part = crate::flow_out::lock::part_of(to);
    if std::fs::hard_link(from, &part).is_ok() {
        let done = std::fs::rename(&part, to);
        // a rename over another link of the same file does nothing and keeps both names (POSIX)
        let _ = std::fs::remove_file(&part);
        return done;
    }
    let mut src = std::fs::File::open(from)?;
    let expected = src.metadata()?.len();
    staged(to, |file| {
        if std::io::copy(&mut src, file)? != expected {
            return Err(std::io::ErrorKind::UnexpectedEof.into());
        }
        Ok(())
    })
}

pub(crate) fn output_error(path: &Path, detail: std::io::Error) -> Error {
    Error::new("err.cli.out")
        .with("path", path.display())
        .with("detail", detail)
}

pub(crate) fn save(path: &Path, bytes: &[u8]) -> mzlab_core::error::Result<()> {
    write_whole(path, bytes).map_err(|e| output_error(path, e))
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
        Some(p) => {
            save(p, &t).map_or_else(|e| Outcome::fail_error(&e), |_| Outcome::ok(Vec::new()))
        }
    }
}

/// The refusal of a badly written command line, in the words of the catalogue.
pub(crate) fn usage(msg: &str) -> Outcome {
    Outcome::fail_error(&Error::new("err.cli.usage").with("message", msg))
}

/// The refusal of an `--out` that names one of the inputs `ins`; `None` when it names none.
pub(crate) fn over_input<'a>(
    out: &Option<PathBuf>,
    ins: impl IntoIterator<Item = &'a str>,
) -> Option<Outcome> {
    let o = out.as_ref()?.to_string_lossy();
    let mut ins = ins.into_iter();
    ins.any(|i| crate::samples_import::same_file(i, &o))
        .then(|| {
            usage(&format!(
                "--out {o} is also an input: an input is never overwritten"
            ))
        })
}

/// A command that takes one request and `--out` only (`NAME REQUEST.json|- [--out PATH]`): `answer` turns the text of the request into the
/// JSON of the answer, written as one line. `name` is the command in the error for a missing or extra request.
pub(crate) fn request(
    args: Vec<String>,
    help: &str,
    name: &str,
    answer: impl FnOnce(&str) -> Result<String, Outcome>,
) -> Outcome {
    let a = match split(args, help, &[]) {
        Ok(a) => a,
        Err(o) => return o,
    };
    let [src] = a.pos.as_slice() else {
        return Outcome::fail(&format!(
            "{name} needs one request file (or - for the standard input)"
        ));
    };
    let text = match text_in(src) {
        Ok(t) => t,
        Err(e) => return Outcome::fail(&e),
    };
    match answer(&text) {
        Ok(j) => emit(format!("{j}\n"), &a.out),
        Err(o) => o,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_part_left_by_a_killed_process_stops_no_write_and_stays() {
        let dir = tempfile::tempdir().unwrap();
        let to = dir.path().join("x.json");
        let left = crate::flow_out::lock::part_of(&to);
        std::fs::write(&left, b"half").unwrap();
        super::write_whole(&to, b"whole").unwrap();
        assert_eq!(std::fs::read(&to).unwrap(), b"whole");
        assert_eq!(std::fs::read(&left).unwrap(), b"half");
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 2);
    }

    #[test]
    fn a_name_near_the_limit_is_written_and_long_names_keep_their_own_parts() {
        let dir = tempfile::tempdir().unwrap();
        for name in ["o".repeat(251) + ".csv", "é".repeat(125) + ".csv"] {
            let to = dir.path().join(&name);
            super::write_whole(&to, b"whole").unwrap();
            assert_eq!(std::fs::read(&to).unwrap(), b"whole");
        }
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 2);
        let part =
            |end: &str| crate::flow_out::lock::part_of(&dir.path().join("o".repeat(240) + end));
        assert_ne!(part("a.csv"), part("b.csv"));
    }

    #[test]
    fn publishing_over_an_old_output_links_the_new_one_and_leaves_no_part() {
        let dir = tempfile::tempdir().unwrap();
        let (from, to) = (dir.path().join("new"), dir.path().join("out"));
        std::fs::write(&from, b"new").unwrap();
        std::fs::write(&to, b"the old output").unwrap();
        for _ in 0..2 {
            super::publish(&from, &to).unwrap();
            assert_eq!(std::fs::read(&to).unwrap(), b"new");
            assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 2);
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            assert_eq!(from.metadata().unwrap().ino(), to.metadata().unwrap().ino());
        }
    }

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
