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
