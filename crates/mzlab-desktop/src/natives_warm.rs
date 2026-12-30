//! The `guscio` and the reader of a sample made ready while its index is built (APP-OPEN-ENTRY, APP-ENTRY-READER): as soon as the build has the
//! fingerprints of the members, a thread opens a reader of the dataset and builds the `guscio` of the sample (the method document reads the trailer of
//! every scan); `Nativi` takes both at the first route of the slot (`lr_entry`). That reader reads by position, not through a map: Windows refuses to
//! write a mapped file again. It is closed when the build fails or is cancelled, when the file leaves the list, and `KEPT` after a build nobody asks
//! the entry of.
//! Same bytes: the same `open` and `readers_mzml::guscio`, with the SHA-1 the build has just taken.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use mzlab_core::readers_mzml;

use super::Open;
use crate::mapped::Way;
use crate::shape::Shape;

/// How long the reader waits for the entry once the index is built (the page asks for it at once).
const KEPT: std::time::Duration = std::time::Duration::from_secs(10);

/// The waiting reader reads by position: a file with an index and no entry yet can be written again, which Windows refuses under a map.
const WAY: Option<Way> = Some(Way::Reads);

/// What a warm thread made: the members of the dataset and how its scans are read, the sample, its `guscio` and the reader it was read with.
struct Warm {
    members: Vec<(String, PathBuf)>,
    shape: Shape,
    c: usize,
    g: Arc<Vec<u8>>,
    l: Option<Open>,
}

/// One dataset at a time: the newest build replaces what an older one left.
#[derive(Default)]
struct Slot {
    /// The build whose thread may leave something here.
    build: u64,
    /// The members it reads.
    of: Vec<(String, PathBuf)>,
    /// That build is over and its reader is no longer waited for.
    closed: bool,
    warm: Option<Warm>,
}

/// The place where a build leaves its warm source for the routes.
#[derive(Default)]
pub(crate) struct Shelf(Mutex<Option<Slot>>);

/// The one of the app.
pub(crate) static WARM: Shelf = Shelf(Mutex::new(None));

/// The warm thread of one build, told how the build ended: `built`, or dropped by one that failed or was cancelled.
pub(crate) struct Build(&'static Shelf, u64);

impl Shelf {
    fn with<R>(&self, f: impl FnOnce(&mut Slot) -> R) -> R {
        let mut g = self.0.lock().unwrap_or_else(|e| e.into_inner());
        f(g.get_or_insert_default())
    }

    /// Opens the dataset and builds the `guscio` of sample `c` on a thread of its own; an error leaves nothing (the route builds it as before).
    pub(crate) fn start(
        &'static self,
        members: Vec<(String, PathBuf)>,
        shape: Shape,
        c: usize,
    ) -> Build {
        self.forget(&members);
        let build = self.with(|s| {
            s.of.clone_from(&members);
            close(s); // what an older build left keeps its `guscio` until this one has made its own
            (s.build, s.closed) = (s.build + 1, false);
            s.build
        });
        std::thread::spawn(move || {
            let made = Open::new(&members, shape, WAY)
                .and_then(|mut l| Ok((readers_mzml::guscio(&mut *l.l.0, c)?, l)));
            let Ok((g, l)) = made else {
                return;
            };
            self.with(|s| {
                if s.build == build {
                    s.warm = Some(Warm {
                        members,
                        shape,
                        c,
                        g: Arc::new(g),
                        l: (!s.closed).then_some(l),
                    });
                }
            });
        });
        Build(self, build)
    }

    /// Closes the reader kept for the entry, if any: a file left the list or changed.
    pub(crate) fn release(&self) {
        self.with(close);
    }

    /// Drops all that was made, or is being made, for these members: their files may have changed.
    pub(crate) fn forget(&self, members: &[(String, PathBuf)]) {
        self.with(|s| {
            if s.of == members {
                s.build += 1; // the thread at work leaves nothing
            }
            s.warm.take_if(|w| w.members == members);
        });
    }

    /// The sample, the `guscio` and the reader made for this dataset, if a warm thread has finished them; taken once.
    pub(crate) fn take(
        &self,
        members: &[(String, PathBuf)],
        shape: Shape,
    ) -> Option<(usize, Arc<Vec<u8>>, Option<Open>)> {
        let ours = |w: &mut Warm| w.members == members && w.shape == shape;
        let w = self.with(|s| s.warm.take_if(ours))?;
        Some((w.c, w.g, w.l))
    }

    /// Test aid (`natives_warm_tests.rs`, `idxbuild_nat_tests.rs`): whether a warm source of `members` waits, and whether its reader is open.
    #[cfg(test)]
    pub(crate) fn ready(&self, members: &[(String, PathBuf)]) -> Option<bool> {
        let ours = |w: &&Warm| w.members == members;
        self.with(|s| s.warm.as_ref().filter(ours).map(|w| w.l.is_some()))
    }
}

impl Build {
    /// The index is built: the reader is kept `KEPT` more for the entry.
    pub(crate) fn built(self) {
        std::thread::spawn(move || {
            std::thread::sleep(KEPT);
            drop(self);
        });
    }
}

impl Drop for Build {
    fn drop(&mut self) {
        self.0.with(|s| {
            if s.build == self.1 {
                close(s);
            }
        });
    }
}

fn close(s: &mut Slot) {
    s.closed = true;
    if let Some(w) = s.warm.as_mut() {
        w.l = None;
    }
}

#[cfg(test)]
#[path = "natives_warm_tests.rs"]
mod tests;
