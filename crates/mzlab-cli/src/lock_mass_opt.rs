//! The global flag `--lock-mass off`: the m/z of a maker's file as they were measured, without the lock mass correction its reader applies
//! (`Reader::leave_lock_mass`, a Waters `.uep` or `.raw` folder). Every command opens the makers' files with the two functions here. A flag no file used is an error: it never passes unseen.

use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use mzlab_core::error::{Error, Result};
use mzlab_core::readers::{FileSet, Limits, Reader};

use crate::Outcome;

/// Asked by the running command; true once a file had a correction to leave.
pub(crate) type Off = Arc<AtomicBool>;

thread_local! {
    static OFF: RefCell<Option<Off>> = const { RefCell::new(None) };
}

pub(crate) fn current() -> Option<Off> {
    OFF.with(|o| o.borrow().clone())
}

/// For the workers of a pool (`idx_cache::carry`) and the step of a plan.
pub(crate) fn set(off: Option<Off>) {
    OFF.with(|o| *o.borrow_mut() = off);
}

/// `job` with the correction left out when `off` says so, whatever the command asked.
pub(crate) fn with<R>(off: Option<Off>, job: impl FnOnce() -> R) -> R {
    struct Back(Option<Off>);
    impl Drop for Back {
        fn drop(&mut self) {
            set(self.0.take());
        }
    }
    let _back = Back(current());
    set(off);
    job()
}

/// Takes `--lock-mass on|off` out of `args`. `flow run` takes it from its plan, which records it.
pub(crate) fn take_flag(name: &str, args: &mut Vec<String>) -> std::result::Result<(), Outcome> {
    set(None);
    let usage = |m: &str| Outcome::fail_error(&Error::new("err.cli.usage").with("message", m));
    let (mut off, mut seen) = (false, false);
    while let Some(i) = args.iter().position(|a| a == "--lock-mass") {
        off = match args.get(i + 1).map(String::as_str) {
            Some("on") => false,
            Some("off") => true,
            _ => return Err(usage("--lock-mass needs on or off")),
        };
        args.drain(i..i + 2);
        if std::mem::replace(&mut seen, true) {
            return Err(usage("--lock-mass is given twice: it takes one value"));
        }
    }
    if off && name == "flow run" {
        return Err(usage("flow run takes the lock mass correction from the plan: --set INDEX_STEP.lock_mass=off (flow auto --lock-mass off writes it)"));
    }
    set(off.then(Arc::default));
    Ok(())
}

/// `reader` as `off` asks, for its sample at `c`.
pub(crate) fn apply(reader: &mut dyn Reader, c: usize, off: Option<&Off>) -> Result<()> {
    let Some(used) = off.filter(|_| c < reader.samples().len()) else {
        return Ok(());
    };
    if reader.leave_lock_mass(c)? {
        used.store(true, Ordering::Relaxed);
    }
    Ok(())
}

/// `mzlab_lettori::open` for a command.
pub(crate) fn open(fs: FileSet, limits: &Limits) -> Result<Box<dyn Reader>> {
    let mut reader = mzlab_lettori::open(fs, limits)?;
    apply(&mut *reader, 0, current().as_ref())?;
    Ok(reader)
}

/// `mzlab_lettori::open_sample` for a command.
pub(crate) fn open_sample(
    fs: FileSet,
    limits: &Limits,
    id: Option<u32>,
) -> Result<Box<dyn Reader>> {
    let mut reader = mzlab_lettori::open_sample(fs, limits, id)?;
    let of = |id| reader.samples().iter().position(|s| s.id == id);
    let c = id.and_then(of).unwrap_or(0);
    apply(&mut *reader, c, current().as_ref())?;
    Ok(reader)
}

/// The outcome of a command that succeeded, or the refusal when the flag reached no file.
pub(crate) fn finish(o: Outcome) -> Outcome {
    match current() {
        Some(used) if o.code == 0 && !used.load(Ordering::Relaxed) => {
            let m = "--lock-mass off was not used: no file read has a lock mass correction that mzLab applies";
            Outcome::fail_error(&Error::new("err.cli.usage").with("message", m))
        }
        _ => o,
    }
}

#[cfg(test)]
#[path = "lock_mass_opt_tests.rs"]
mod tests;
