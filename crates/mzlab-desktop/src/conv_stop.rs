//! What stops the conversions of the queue: «Cancel», a file that leaves the list and «Forget everything». A waiting job never starts; a running one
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
    /// `lr_clear`: «Forget everything» (no scope, not a cold start) removes the copies of earlier runs too. A running conversion removes its own when it ends.
    pub(crate) fn reset(&self, p: &serde_json::Value) {
        if !p["scope"].is_null() || p["keep"].as_bool().unwrap_or(false) {
            return;
        }
        let q = lock(&self.inner);
        for e in std::fs::read_dir(self.base())
            .into_iter()
            .flatten()
            .flatten()
        {
            if !q.jobs.iter().any(|j| j.out == e.path()) {
                let _ = std::fs::remove_dir_all(e.path());
            }
        }
    }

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
        let (stay, gone): (Vec<Job>, Vec<Job>) = std::mem::take(&mut q.jobs)
            .into_iter()
            .partition(|j| !j.names.is_empty() || j.phase == Phase::Running);
        q.jobs = stay;
        for j in gone {
            q.discard(&j.out);
        }
        if any {
            crate::job_signal::note_cancel();
        }
    }
}

impl crate::State {
    /// «Forget everything» (`lr_clear` with no scope, not a cold start): the last results of the Flow and what is the user's outside the session go too.
    pub(crate) fn forget_all(&self, p: &serde_json::Value) -> mzlab_core::Result<()> {
        if !p["scope"].is_null() || p["keep"].as_bool().unwrap_or(false) {
            return Ok(());
        }
        // only the app's own folder: the fallback in the system temp dir is not this state's alone
        if let Some(d) = self
            .flow_dir
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
        {
            let _ = std::fs::remove_dir_all(d);
        }
        self.store
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .forget_user()
    }
}
