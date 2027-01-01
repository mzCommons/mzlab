//! Which long jobs the app is running right now, so that an update never cuts one (`selfupdate_app.rs` asks before it installs).
//! Flow runs and feature detections hold a guard while they work; conversions and index builds are counted where they already are.

pub mod quit_hold;

use std::sync::atomic::{AtomicUsize, Ordering};

use serde_json::{json, Value};

static FLOW: AtomicUsize = AtomicUsize::new(0);
static FEATURES: AtomicUsize = AtomicUsize::new(0);
static DOWNLOADS: AtomicUsize = AtomicUsize::new(0);

/// The kinds of job an update waits for.
#[derive(Clone, Copy)]
pub(crate) enum Kind {
    Flow,
    Features,
    /// a library package: only the app that relaunches by itself waits for it, a quit does not ask about it
    Download,
}

/// Held for the length of one job: the count goes back down when it is dropped, whichever way the job ends.
pub struct Hold(Kind);

pub(crate) fn hold(k: Kind) -> Hold {
    counter(k).fetch_add(1, Ordering::SeqCst);
    Hold(k)
}

impl Drop for Hold {
    fn drop(&mut self) {
        counter(self.0).fetch_sub(1, Ordering::SeqCst);
        // the memory of a finished analysis goes back once the app rests
        if matches!(self.0, Kind::Flow | Kind::Features) {
            crate::heap_rest::soon();
        }
    }
}

fn counter(k: Kind) -> &'static AtomicUsize {
    match k {
        Kind::Flow => &FLOW,
        Kind::Features => &FEATURES,
        Kind::Download => &DOWNLOADS,
    }
}

/// Held while library packages are downloaded.
pub fn downloading() -> Hold {
    hold(Kind::Download)
}

pub fn downloads() -> usize {
    DOWNLOADS.load(Ordering::SeqCst)
}

/// The mark for a long `feat/` call (detection, alignment); the quick routes get none.
pub(crate) fn for_op(op: &str) -> Option<Hold> {
    matches!(
        op,
        "feat/detect"
            | "feat/estimate_detect"
            | "feat/align"
            | "feat/untargeted/detect"
            | "feat/untargeted/align"
    )
    .then(|| hold(Kind::Features))
}

/// The jobs running: how many of each kind (`convert` counts queued and running conversions) and their `total`.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Jobs {
    pub convert: usize,
    pub index: usize,
    pub flow: usize,
    pub features: usize,
}

impl Jobs {
    pub fn total(&self) -> usize {
        self.convert + self.index + self.flow + self.features
    }

    /// `{convert, index, flow, features, total, what}`: the answer the page gets before it offers «Wait» / «Install now» / «Later».
    pub fn json(&self) -> Value {
        json!({ "convert": self.convert, "index": self.index, "flow": self.flow, "features": self.features, "total": self.total(), "what": self.describe() })
    }

    /// Short text for the app log, such as `2 conversions, 1 flow run`; empty when nothing runs.
    pub fn describe(&self) -> String {
        let parts = [
            (self.convert, "conversion"),
            (self.index, "index build"),
            (self.flow, "flow run"),
            (self.features, "feature detection"),
        ];
        parts
            .iter()
            .filter(|(n, _)| *n > 0)
            .map(|(n, w)| format!("{n} {w}{}", if *n == 1 { "" } else { "s" }))
            .collect::<Vec<_>>()
            .join(", ")
    }
}

/// The job counts now; `convert` comes from the conversion queue (`State::queue`).
pub fn jobs(convert: usize) -> Jobs {
    Jobs {
        convert,
        index: crate::conv_queue::indexing(),
        flow: FLOW.load(Ordering::SeqCst),
        features: FEATURES.load(Ordering::SeqCst),
    }
}

/// The fraction of the alignment while one owns it; none otherwise.
pub(crate) fn fractions(owner: bool, (done, total): (usize, usize)) -> Vec<f64> {
    if owner && total > 0 {
        vec![done as f64 / total as f64]
    } else {
        Vec::new()
    }
}

impl crate::State {
    /// The jobs running now, conversions included.
    pub fn busy_jobs(&self) -> Jobs {
        jobs(self.queue.pending())
    }

    /// Fractions (0..=1) of the running jobs that know how far they are: the alignment of mzFinder; the others are indeterminate.
    pub fn known_fractions(&self) -> Vec<f64> {
        let at = *self.feat_at.lock().unwrap_or_else(|e| e.into_inner());
        fractions(self.feat_align.load(Ordering::SeqCst), at)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guard_counts_and_releases() {
        let before = jobs(0);
        {
            let _a = hold(Kind::Flow);
            let _b = hold(Kind::Features);
            let j = jobs(2);
            assert_eq!(j.flow, before.flow + 1);
            assert_eq!(j.features, before.features + 1);
            assert_eq!(j.total(), before.total() + 4);
        }
        assert_eq!(jobs(0), before);
    }

    #[test]
    fn describe_and_json() {
        let j = Jobs {
            convert: 2,
            index: 1,
            flow: 0,
            features: 0,
        };
        assert_eq!(j.describe(), "2 conversions, 1 index build");
        assert_eq!(j.json()["total"], 3);
        assert_eq!(Jobs::default().describe(), "");
    }
}
