//! What stops the conversions of the queue: «Cancel», a file that leaves the list and «Delete everything». A waiting job never starts; a running one
//! ends at its next read and leaves no mzML. Neither counts as pending, so a quit does not ask about work the user gave up.

use std::sync::atomic::Ordering;

use super::{lock, Job, Phase, Queue};

/// Stops `j`; true when there was something to stop.
fn halt(j: &mut Job) -> bool {
    let live = matches!(j.phase, Phase::Queued | Phase::Running) && !j.stop.load(Ordering::SeqCst);
    if live {
        j.stop.store(true, Ordering::SeqCst);
        // a running job stays `Running` until its worker lets go: no second worker writes in its output folder meanwhile
        if j.phase == Phase::Queued {
            j.phase = Phase::Cancelled;
        }
    }
    live
}

impl Queue {
    /// «Cancel»: the conversion of one page file's dataset with `name`, else every one.
    pub(crate) fn cancel(&self, name: Option<&str>) {
        let mut q = lock(&self.inner);
        let mut any = false;
        for j in q
            .jobs
            .iter_mut()
            .filter(|j| name.is_none_or(|n| j.names.iter().any(|(m, _)| m == n)))
        {
            any |= halt(j);
        }
        if any {
            crate::job_signal::note_cancel(); // only when something was really stopped, before the lock is let go
        }
    }

    /// The page file `name` (every one with none) left the list: its job forgets it, and a job no file is left for stops and goes.
    pub(crate) fn forget(&self, name: Option<&str>) {
        let mut q = lock(&self.inner);
        let mut any = false;
        for j in &mut q.jobs {
            let had = !j.names.is_empty();
            j.names.retain(|(m, _)| name.is_some_and(|n| m != n));
            if had && j.names.is_empty() {
                any |= halt(j);
            }
        }
        // the running one goes when its worker ends (`finish`)
        q.jobs
            .retain(|j| !j.names.is_empty() || j.phase == Phase::Running);
        if any {
            crate::job_signal::note_cancel();
        }
    }
}
