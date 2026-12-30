//! A `file convert` its caller may give up: the queue of the desktop app drops the conversion of a file that left the list. The flag is kept for the
//! thread that runs the command, and the jobs of the run read it as the cancel flag of a live run.

use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use crate::convert_report::fail;
use crate::flow::FileRunner;
use crate::flow_pace::{Gate, Watch};
use crate::Outcome;

thread_local! {
    static STOP: RefCell<Option<Arc<AtomicBool>>> = const { RefCell::new(None) };
}

/// `run`, ended once `stop` is up: no conversion starts, the running one stops at its next scan and leaves no mzML.
pub fn run_stoppable(args: Vec<String>, stop: Arc<AtomicBool>) -> Outcome {
    let before = STOP.replace(Some(stop));
    let o = super::run(args);
    STOP.set(before);
    o
}

fn flag() -> Option<Arc<AtomicBool>> {
    STOP.with_borrow(Clone::clone)
}

pub(super) fn is_up() -> bool {
    flag().is_some_and(|f| f.load(Ordering::Relaxed))
}

pub(super) fn cancelled() -> Outcome {
    fail(3, "err.flow.cancelled", "run the command again")
}

/// The outcome of a run given up before its first conversion (the inputs were read whole for their hashes meanwhile).
pub(super) fn given_up() -> Option<Outcome> {
    is_up().then(cancelled)
}

struct Stopper(Arc<AtomicBool>);

impl Watch for Stopper {
    fn gate(&self, _: &str, _: Option<&str>) -> Gate {
        Gate {
            stop: Some(self.0.clone()),
            report: None,
        }
    }
}

/// `runner` with the flag of this thread as the cancel flag of its jobs.
pub(super) fn watched(runner: FileRunner) -> FileRunner {
    match flag() {
        Some(f) => runner.with_watch(Arc::new(Stopper(f))),
        None => runner,
    }
}
