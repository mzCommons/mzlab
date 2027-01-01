//! The zeroed disk blocks met in the packets of the scans decoded: their values are missing with nothing else to show it. Where the packet kind stores
//! its zeros, healthy runs hold such blocks in no scan or in most of them, so only a few among many are a loss.

use std::collections::BTreeSet;
use std::io::{Read, Seek};

/// A block of zeros in a kind that stores them is a loss when at most one such scan in `RARE` holds one.
const RARE: usize = 10;

#[derive(Default)]
pub(super) struct Zeros {
    /// A block in a kind of packet that never stores one.
    found: bool,
    /// The scans of a kind that stores its zeros, and those among them with a block.
    stored: BTreeSet<u32>,
    stored_zeroed: BTreeSet<u32>,
}

impl Zeros {
    pub(super) fn look<R: Read + Seek>(
        &mut self,
        raw: &opentfraw::RawFileReader,
        source: &mut R,
        k: usize,
    ) {
        let Ok(i) = u32::try_from(k) else {
            return;
        };
        if self.found || self.stored.contains(&i) {
            return;
        }
        match raw.zeroed_block(source, i) {
            Some((zeroed, true)) => {
                self.stored.insert(i);
                if zeroed {
                    self.stored_zeroed.insert(i);
                }
            }
            Some((zeroed, false)) => self.found = zeroed,
            None => {}
        }
    }

    pub(super) fn lost(&self) -> bool {
        let rare =
            !self.stored_zeroed.is_empty() && self.stored_zeroed.len() * RARE <= self.stored.len();
        self.found || rare
    }
}
