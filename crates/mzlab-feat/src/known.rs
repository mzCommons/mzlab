//! What was measured on a whole section of an index, kept for the next step that asks the same of the same bytes. The noise and the scatter of a file go into
//! its recipe, and every step of a Flow run makes the recipe of each file again (`Recipe::for_index_estimated_measured_in`). The key is what the section holds
//! (the CRC-32 of its ten arrays), so another index with the same peaks takes the same numbers and a changed one never does.
//! The workers of the page have a memory each: `take` gives what this one measured and `put` what the others did.

use std::sync::{Mutex, MutexGuard, PoisonError};

use mzlab_core::error::Result;
use mzlab_core::idxread::{Index, ReadAt};

/// One answer as numbers: the question, the ten sums of the section, its peaks, the argument, then three numbers (all NaN: measured, with no answer).
pub const WIDTH: usize = 16;
const KEY: usize = 13;
type Known = [f64; WIDTH];
/// Answers kept: two or three for each file of a series. Past it the store starts again.
const MOST: usize = 8192;

/// The questions.
pub(crate) const LUMP: f64 = 1.0;
pub(crate) const NOISE: f64 = 2.0;
pub(crate) const SCATTER: f64 = 3.0;
pub(crate) const DEFECT: f64 = 4.0;

struct Store {
    all: Vec<Known>,
    /// Answers of `all` measured here and not given out yet.
    fresh: Vec<Known>,
}

static STORE: Mutex<Store> = Mutex::new(Store {
    all: Vec::new(),
    fresh: Vec::new(),
});

fn store() -> MutexGuard<'static, Store> {
    STORE.lock().unwrap_or_else(PoisonError::into_inner)
}

fn find(all: &[Known], key: &[f64]) -> Option<[f64; 3]> {
    let hit = all.iter().find(|k| k[..KEY] == *key)?;
    Some([hit[KEY], hit[KEY + 1], hit[KEY + 2]])
}

impl Store {
    fn keep(&mut self, k: Known) {
        if self.all.len() >= MOST {
            self.all.clear();
        }
        self.all.push(k);
    }
}

/// The answer to `question` about section `si` with the argument `arg`: the kept one, else the one of `measure`. A section with no sums, or a view that leaves
/// scans out, is measured each time.
pub(crate) fn or_measure<R: ReadAt>(
    index: &mut Index<R>,
    si: usize,
    (question, arg): (f64, f64),
    measure: impl FnOnce(&mut Index<R>) -> Result<Option<[f64; 3]>>,
) -> Result<Option<[f64; 3]>> {
    let Some(sums) = index.whole_sums(si) else {
        return measure(index);
    };
    let mut k = [f64::NAN; WIDTH];
    k[0] = question;
    k[1..11].copy_from_slice(&sums);
    k[11] = index.sections[si].n_peaks as f64;
    k[12] = arg;
    let kept = find(&store().all, &k[..KEY]);
    let got = match kept {
        Some(x) => x,
        None => {
            let x = measure(index)?.unwrap_or([f64::NAN; 3]);
            k[KEY..].copy_from_slice(&x);
            let mut s = store();
            s.keep(k);
            s.fresh.push(k);
            x
        }
    };
    Ok((!got[0].is_nan()).then_some(got))
}

/// What was measured here since the last call, `WIDTH` numbers for each answer.
pub fn take() -> Vec<f64> {
    std::mem::take(&mut store().fresh).concat()
}

/// Keeps the answers `take` gave in another worker.
pub fn put(numbers: &[f64]) {
    let mut s = store();
    for k in numbers.chunks_exact(WIDTH) {
        if find(&s.all, &k[..KEY]).is_none()
            && let Ok(k) = k.try_into()
        {
            s.keep(k);
        }
    }
}

#[cfg(test)]
#[path = "known_tests.rs"]
mod tests;
