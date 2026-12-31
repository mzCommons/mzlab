//! SCIEX `.wiff2` in the app: the same `file convert` as the command line starts the user's own ProteoWizard (`mzlab_cli`, `LEGAL.md`) and the
//! mzML it writes are opened like any file. The page cannot start a program, so this is the app only.

use std::path::{Path, PathBuf};

use mzlab_cli::convert::msconvert;

/// Why nothing was converted; the page says each in its own words.
#[derive(Debug, PartialEq, Eq)]
pub enum Why {
    /// No `msconvert` (or Docker image) on this computer.
    Missing,
    Cancelled,
    /// The last line the converter or the command said.
    Failed(String),
}

/// Stops the conversion that runs now.
pub fn cancel() {
    msconvert::cancel_conversion();
}

/// The mzML made of `inputs`, written under `out` (which is emptied first). `exe` names a converter (tests); `None` looks for the installed one.
pub fn convert(inputs: &[PathBuf], out: &Path, exe: Option<&Path>) -> Result<Vec<PathBuf>, Why> {
    msconvert::allow_conversion();
    let _ = std::fs::remove_dir_all(out);
    std::fs::create_dir_all(out).map_err(|e| Why::Failed(e.to_string()))?;
    let text = |p: &Path| p.to_string_lossy().into_owned();
    let mut args: Vec<String> = vec!["file".into(), "convert".into()];
    args.extend(inputs.iter().map(|p| text(p)));
    args.extend(["--out".into(), text(out)]);
    if let Some(exe) = exe {
        args.extend(["--msconvert".into(), text(exe)]);
    }
    let done = mzlab_cli::execute(&args);
    if done.stderr.contains(msconvert::CANCELLED) {
        return Err(Why::Cancelled);
    }
    let mut made: Vec<PathBuf> = std::fs::read_dir(out)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.extension()
                .is_some_and(|x| x.eq_ignore_ascii_case("mzml"))
        })
        .collect();
    made.sort();
    if !made.is_empty() {
        return Ok(made);
    }
    if done.stderr.contains(msconvert::NOT_FOUND) {
        return Err(Why::Missing);
    }
    let last = done.stderr.lines().rev().find(|l| !l.trim().is_empty());
    Err(Why::Failed(last.unwrap_or_default().to_string()))
}

#[cfg(all(test, unix))]
#[path = "wiff2_tests.rs"]
mod tests;
