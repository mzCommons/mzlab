//! The global flag `--function [FILE:]N=lock|ms1|ms2` (repeatable): the user's correction of how a Waters function was read (`mzlab_core::functions`), applied to
//! every index the command builds or takes from the cache. The cache keeps the automatic reading. A correction no file used is an error: it never passes unseen.

use std::cell::RefCell;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use mzlab_core::error::{Error, Result};
use mzlab_core::functions::{self, Correction};

use crate::Outcome;

/// The corrections of the running command, and which of them a file has used.
pub(crate) type Asked = Arc<Vec<(Correction, AtomicBool)>>;

thread_local! {
    static ASKED: RefCell<Option<Asked>> = const { RefCell::new(None) };
}

pub(crate) fn current() -> Option<Asked> {
    ASKED.with(|a| a.borrow().clone())
}

/// For the workers of a pool (`idx_cache::carry`).
pub(crate) fn set(asked: Option<Asked>) {
    ASKED.with(|a| *a.borrow_mut() = asked);
}

/// Takes `--function` out of `args`, and `--lock-mass`, the other choice of how a file is read. `flow run` takes them from its plan, which records them.
pub(crate) fn take_flag(name: &str, args: &mut Vec<String>) -> std::result::Result<(), Outcome> {
    crate::lock_mass_opt::take_flag(name, args)?;
    set(None);
    let usage = |m: &str| Outcome::fail_error(&Error::new("err.cli.usage").with("message", m));
    let mut list = Vec::new();
    while let Some(i) = args.iter().position(|a| a == "--function") {
        let Some(v) = args.get(i + 1).filter(|v| !v.starts_with("--")) else {
            return Err(usage(
                "--function needs [FILE:]N=lock, [FILE:]N=ms1 or [FILE:]N=ms2",
            ));
        };
        let more = functions::parse(v).map_err(|e| Outcome::fail_error(&e))?;
        list.extend(more);
        args.drain(i..i + 2);
    }
    // read again as one text: two readings of one function in two flags are refused as in one
    let list = functions::parse(&functions::text(&list)).map_err(|e| Outcome::fail_error(&e))?;
    if list.is_empty() {
        return Ok(());
    }
    if name == "flow run" {
        return Err(usage("flow run takes the readings from the plan: --set INDEX_STEP.functions=2=ms2 (flow auto --function writes them)"));
    }
    set(Some(Arc::new(
        list.into_iter()
            .map(|c| (c, AtomicBool::new(false)))
            .collect(),
    )));
    Ok(())
}

/// Writes `want` in the index at `idx`.
pub(crate) fn write(idx: &Path, want: &[Correction]) -> Result<()> {
    let mut f = std::fs::File::options()
        .read(true)
        .write(true)
        .open(idx)
        .map_err(crate::io)?;
    let size = f.metadata().map_err(crate::io)?.len();
    let new = functions::apply(&mut f, size, want)?;
    f.set_len(new).map_err(crate::io)
}

fn name_of(path: &Path) -> String {
    path.file_name()
        .map_or(String::new(), |n| n.to_string_lossy().into_owned())
}

/// The corrections of the command in the index `idx` just made from `path`.
pub(crate) fn apply(path: &Path, idx: &Path) -> Result<()> {
    let Some(asked) = current() else {
        return Ok(());
    };
    let name = name_of(path);
    let list: Vec<Correction> = asked.iter().map(|a| a.0.clone()).collect();
    let want = functions::for_file(&list, &name);
    if want.is_empty() {
        return Ok(());
    }
    write(idx, &want)?;
    for (c, used) in asked.iter() {
        if c.file.as_ref().is_none_or(|f| *f == name) {
            used.store(true, Ordering::Relaxed);
        }
    }
    crate::said::say(&format!(
        "note: {name}: function {} (set by --function)",
        functions::text(&want)
    ));
    Ok(())
}

/// The outcome of a command that succeeded, or the refusal when a correction reached no file.
pub(crate) fn finish(o: Outcome) -> Outcome {
    let o = crate::lock_mass_opt::finish(o);
    let Some(asked) = current().filter(|_| o.code == 0) else {
        return o;
    };
    let left: Vec<Correction> = asked
        .iter()
        .filter(|(_, used)| !used.load(Ordering::Relaxed))
        .map(|a| a.0.clone())
        .collect();
    if left.is_empty() {
        return o;
    }
    let m = format!(
        "--function {} was not used: no file with that name was read, or this command reads no scan index",
        functions::text(&left)
    );
    Outcome::fail_error(&Error::new("err.cli.usage").with("message", m))
}

#[cfg(test)]
#[path = "functions_opt_tests.rs"]
pub(crate) mod tests;
