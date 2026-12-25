//! The files of a run behind the two questions of `Kept`: `index(k)` opens the `.mzidx` of file `k` and `det(k)` the bytes of its `.mzfeatf`, each `None` when the
//! run did not keep it. The browser, the app and the CLI give their own openers; the answers are the same.

use std::marker::PhantomData;

use mzlab_core::error::Result;
use mzlab_core::idxread::{Index, ReadAt};

use super::{peaks_in, signal_in, used_in, Kept, Peak, Signal, Used};

pub struct Files<I, D, FI, FD> {
    pub index: FI,
    pub det: FD,
    kinds: PhantomData<(I, D)>,
}

impl<I, D, FI, FD> Files<I, D, FI, FD> {
    pub fn new(index: FI, det: FD) -> Self {
        Files {
            index,
            det,
            kinds: PhantomData,
        }
    }
}

impl<I, D, FI, FD> Kept for Files<I, D, FI, FD>
where
    I: ReadAt,
    D: ReadAt,
    FI: FnMut(usize) -> Result<Option<Index<I>>>,
    FD: FnMut(usize) -> Result<Option<(D, u64)>>,
{
    fn signal(
        &mut self,
        file: usize,
        mz: f64,
        tol: f64,
        rt: Option<(f64, f64)>,
        pol: i8,
    ) -> Result<Option<Signal>> {
        match (self.index)(file)? {
            Some(mut index) => signal_in(&mut index, mz, tol, rt, pol),
            None => Ok(None),
        }
    }

    fn peaks(&mut self, file: usize, lo: f64, hi: f64) -> Result<Option<Vec<Peak>>> {
        match (self.det)(file)? {
            Some((mut r, size)) => peaks_in(&mut r, size, lo, hi).map(Some),
            None => Ok(None),
        }
    }

    fn used(&mut self, file: usize) -> Result<Option<Used>> {
        match (self.det)(file)? {
            Some((mut r, size)) => used_in(&mut r, size),
            None => Ok(None),
        }
    }
}
