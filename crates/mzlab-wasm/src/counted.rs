//! The reader of a dataset that counts the scans it decodes for the page (`build_mzidx_native` in `natives.rs`).
use crate::natives::first_native::Apex;
use js_sys::{Function, Uint8Array};
use mzlab_core::readers::{self, FileSet, Reader};

use crate::natives::open::is_wiff;
use crate::natives::Members;
use wasm_bindgen::JsValue;

/// The reader of a dataset that tells `step(done, total)` how many scans of sample `c` it has decoded, about once per 1 % of them: the page shows how far the index
/// of the sample has got by its own scans, not by the bytes of the members (a `.wiff.scan` holds every sample, the open reads the heads of all of them).
/// A later pass of the builder counts on from where the first one ended; the page counts from the start of each phase.
struct Counting {
    l: Box<dyn Reader>,
    step: Function,
    c: usize,
    n: u32,
    done: u32,
    told: u32,
    apex: Option<Apex>,
}

impl Counting {
    fn new(mut l: Box<dyn Reader>, step: Function, c: usize, apex: Option<Apex>) -> Counting {
        let n = l.index_rows(c).map_or(0, |v| v.len() as u32);
        drop(step.call2(&JsValue::NULL, &0.into(), &n.into()));
        Counting {
            l,
            step,
            c,
            n,
            done: 0,
            told: 0,
            apex,
        }
    }
    /// The spectrum at the top of the provisional trace, read out of turn before the first scan: at its own turn it would come when half of the run is decoded.
    /// A scan that does not decode, or that is not worth showing, leaves the page to the index.
    fn first(&mut self, c: usize) {
        if c != self.c {
            return;
        }
        if let Some(a) = self.apex.take()
            && let Ok(s) = self.l.scan(c, a.k)
            && let Some(packet) = a.packet(&s, self.n as usize)
        {
            let _ = self.step.call4(
                &JsValue::NULL,
                &self.done.into(),
                &self.n.into(),
                &a.entry.rt.into(),
                &Uint8Array::from(packet.as_slice()),
            );
        }
    }
    fn count(&mut self, c: usize) {
        if c != self.c {
            return;
        }
        self.done += 1;
        if self.done - self.told >= (self.n / 100).max(1) {
            self.told = self.done;
            drop(
                self.step
                    .call2(&JsValue::NULL, &self.done.into(), &self.n.into()),
            );
        }
    }
}

#[rustfmt::skip]
impl Reader for Counting {
    fn format(&self) -> readers::Format { self.l.format() }
    fn samples(&self) -> &[readers::Sample] { self.l.samples() }
    fn unindexed(&self) -> (usize, usize) { self.l.unindexed() }
    fn index(&mut self, c: usize) -> mzlab_core::Result<&[readers::ScanEntry]> { self.l.index(c) }
    fn index_without_tic(&mut self, c: usize) -> mzlab_core::Result<&[readers::ScanEntry]> { self.l.index_without_tic(c) }
    fn index_rows(&mut self, c: usize) -> mzlab_core::Result<&[readers::ScanEntry]> { self.l.index_rows(c) }
    fn scan(&mut self, c: usize, k: usize) -> mzlab_core::Result<mzlab_core::mzml::Spectrum> { self.first(c); let s = self.l.scan(c, k); self.count(c); s }
    fn scan_data(&mut self, c: usize, k: usize) -> mzlab_core::Result<mzlab_core::mzml::Spectrum> { self.first(c); let s = self.l.scan_data(c, k); self.count(c); s }
    fn scan_header(&mut self, c: usize, k: usize) -> mzlab_core::Result<Vec<readers::Field>> { self.l.scan_header(c, k) }
    fn chromatograms(&mut self, c: usize) -> mzlab_core::Result<Vec<readers::ChromatogramEntry>> { self.l.chromatograms(c) }
    fn chromatogram(&mut self, c: usize, id: &str) -> mzlab_core::Result<mzlab_core::mzml::Chromatogram> { self.l.chromatogram(c, id) }
    fn method(&mut self, c: usize) -> mzlab_core::Result<String> { self.l.method(c) }
    fn missing(&mut self, c: usize) -> usize { self.l.missing(c) }
    fn centroids_note(&self, c: usize) -> Option<String> { self.l.centroids_note(c) }
    fn refused(&mut self, c: usize) -> Option<mzlab_core::Error> { self.l.refused(c) }
    fn losses(&mut self, c: usize) -> mzlab_core::Result<readers::Losses> { self.l.losses(c) }
    fn not_carried(&self) -> &'static [(&'static str, &'static str)] { self.l.not_carried() }
    fn mzml_header(&mut self, c: usize) -> mzlab_core::Result<Option<mzlab_core::mzmlwrite::Header>> { self.l.mzml_header(c) }
    fn extra_mzml(&self, s: &mzlab_core::mzml::Spectrum) -> mzlab_core::mzmlwrite::SpectrumExtra { self.l.extra_mzml(s) }
    fn scan_extra(&mut self, c: usize, k: usize, s: &mzlab_core::mzml::Spectrum) -> mzlab_core::mzmlwrite::SpectrumExtra { self.l.scan_extra(c, k, s) }
    fn row_extra(&mut self, c: usize, k: usize, s: &mzlab_core::mzml::Spectrum) -> mzlab_core::mzmlwrite::SpectrumExtra { self.l.row_extra(c, k, s) }
}

/// The reader of the dataset for the index of sample `c`: phase 4 (`tell`) begins, the dataset opens (a SCIEX pair reads only the blocks of sample `c`: a container may hold
/// dozens of samples, one builder each, `Members::open_sample`; any other set with `Members::open_fs`).
pub(crate) fn open(
    mut fs: FileSet,
    m: &Members,
    tell: &dyn Fn(u32),
    c: usize,
) -> Result<Box<dyn Reader>, JsValue> {
    tell(4);
    let l = if is_wiff(&mut fs) {
        m.open_sample(fs, c)
    } else {
        m.open_fs(fs, false)
    }
    .map_err(|e| crate::error_json(&e))?;
    Ok(l)
}

/// Start counting after the profile probe and memory check, before the indexing pass.
pub(crate) fn track(
    l: Box<dyn Reader>,
    step: Option<Function>,
    c: usize,
    apex: Option<Apex>,
) -> Box<dyn Reader> {
    match step {
        Some(step) => Box::new(Counting::new(l, step, c, apex)),
        None => l,
    }
}
