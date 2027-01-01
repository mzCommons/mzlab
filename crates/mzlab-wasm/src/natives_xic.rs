//! `NativeXic` (`docs/agenti/xic-before-index.md`): the XIC of a sample of a maker's file read straight from its scans, a range at a time, while
//! its `.mzidx` is being built by another worker. The numbers are `mzlab_core::readerxic`'s, the bytes the app's `natxic` answers.
//! `NativeScans`: the single scans of such a sample, for a click on its provisional TIC (`docs/agenti/tic-provisional.md`).

use js_sys::Function;
use mzlab_core::early_scan;
use mzlab_core::readers::Reader;
use mzlab_core::readerxic::{Ask, Trace, Walker};
use wasm_bindgen::prelude::*;

use crate::error_json;
use crate::natives::Members;

/// Sample `c` of a dataset opened a second time while a builder reads it. The SHA-1 of the members (the header of an mzML) is not wanted here: left
/// unset, the reader would read the whole file for it.
fn open(
    names: js_sys::Array,
    sizes: &[f64],
    read: Function,
    c: u32,
    centroid: bool,
) -> Result<Box<dyn Reader>, JsValue> {
    let m = Members::new(names, sizes, read)?;
    let mut fs = m.fileset();
    mzlab_core::upload::without_sha1(&mut fs);
    let l = crate::counted::open(fs, &m, &|_| (), c as usize)?;
    Ok(if centroid {
        mzlab_core::readers_centroids::centroidato(l)
    } else {
        mzlab_core::readers_heavy::fitted(l)
    })
}

/// The scans of a sample, asked in any order (the app's `natscan`).
#[wasm_bindgen]
pub struct NativeScans {
    l: Box<dyn Reader>,
    c: usize,
}

#[wasm_bindgen]
impl NativeScans {
    #[wasm_bindgen(constructor)]
    pub fn new(
        names: js_sys::Array,
        sizes: &[f64],
        read: Function,
        c: u32,
        centroid: bool,
    ) -> Result<NativeScans, JsValue> {
        let l = open(names, sizes, read, c, centroid)?;
        Ok(NativeScans { l, c: c as usize })
    }

    /// Scan `k`, or with a negative `k` the scan of the provisional TIC nearest to the time `rt` (minutes): the bytes of `mzlab_core::early_scan::bytes`.
    pub fn scan(&mut self, k: i32, rt: f64) -> Result<Vec<u8>, JsValue> {
        one(&mut *self.l, self.c, k, rt)
    }
}

/// The scan `k` of sample `c`, or the one nearest to `rt` when `k` is negative (`early_scan::bytes`).
pub(crate) fn one(l: &mut dyn Reader, c: usize, k: i32, rt: f64) -> Result<Vec<u8>, JsValue> {
    let k = match usize::try_from(k) {
        Ok(k) => k,
        Err(_) => early_scan::nearest(l.index_rows(c).map_err(|e| error_json(&e))?, rt)
            .ok_or_else(|| error_json(&mzlab_core::Error::new("err.scan.outside")))?,
    };
    early_scan::bytes(l, c, k).map_err(|e| error_json(&e))
}

#[wasm_bindgen]
pub struct NativeXic {
    l: Box<dyn Reader>,
    c: usize,
    ask: Ask,
    trace: Trace,
    total: usize,
    walker: Walker,
}

#[wasm_bindgen]
impl NativeXic {
    /// Sample `c` of the dataset (`names`, `sizes`, `read` as for `native_samples`); `windows` = centre, half width of each window (Da), all read in
    /// one pass over the scans; `pol` +1 or -1 = that polarity part of a mixed file, else all.
    #[wasm_bindgen(constructor)]
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        names: js_sys::Array,
        sizes: &[f64],
        read: Function,
        c: u32,
        centroid: bool,
        windows: &[f64],
        level: u8,
        pol: i8,
    ) -> Result<NativeXic, JsValue> {
        let mut l = open(names, sizes, read, c, centroid)?;
        let c = c as usize;
        let walker = Walker::new(&mut *l, c).map_err(|e| error_json(&e))?;
        let total = walker.len();
        let ask = Ask {
            windows: windows.chunks_exact(2).map(|w| (w[0], w[1])).collect(),
            level,
            pol: (pol == 1 || pol == -1).then_some(pol),
        };
        Ok(NativeXic {
            trace: Trace::new(&ask),
            l,
            c,
            ask,
            total,
            walker,
        })
    }

    /// Reads the next `scans` scans; true when the trace is whole.
    pub fn step(&mut self, scans: u32) -> Result<bool, JsValue> {
        let k0 = self.trace.upto;
        if k0 < self.total {
            let k1 = k0 + (scans.max(1) as usize);
            let p = self
                .walker
                .piece(&mut *self.l, self.c, &self.ask, k0, k1)
                .map_err(|e| error_json(&e))?;
            self.trace.push(p);
        }
        Ok(self.trace.upto >= self.total)
    }

    /// `readerxic::Trace::answer`: `[state, scans read, scans of the sample]` (state 1 = whole), then `n, rt(n), y(n)` per window.
    pub fn points(&self) -> Vec<f64> {
        self.trace.answer(self.trace.upto >= self.total, self.total)
    }
}
