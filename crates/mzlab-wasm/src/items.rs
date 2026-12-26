//! The routes of one item that read how it was acquired (`api/method`, `api/analog`, `api/delay`, `api/chrom?kind=pda`): the same answers as `mzlab/app.py`, from the
//! index and the mzML (low resolution only). The loaded methods (`.dam`) and the gradients are in the lazy module `filemethod` (`crates/mzlab-filemethod-wasm`).
use super::{error_json, Engine};
use crate::natives::Src;
use js_sys::Function;
use mzlab_core::mzmlhead::{Chrom, Mzml};
use mzlab_core::routes::Query;
use std::sync::Arc;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
impl Engine {
    /// `/api/method` of the item `item` (`name` or `name#tag`) of the file at `slot` (`size` bytes of mzML read through `read`) with no method loaded; the `Labs` of the lazy
    /// module `filemethod` take this text and put the loaded methods in it.
    pub fn item_method(
        &mut self,
        slot: u32,
        item: &str,
        size: f64,
        read: Function,
    ) -> Result<String, JsValue> {
        let r = self.idx.get(&slot).ok_or_else(no_index)?;
        let mut m = self.nat.mzml(slot, read, size)?;
        mzlab_core::itemroutes::item_method(&r.idx, &mut m, item)
            .map(|d| mzlab_core::labmethods::without_labs(&d))
            .map_err(|e| error_json(&e))
    }

    /// `/api/analog`: trace `i` of the file at `slot`, `n` points at most per extreme.
    pub fn item_analog(
        &mut self,
        slot: u32,
        size: f64,
        read: Function,
        i: i32,
        n: i32,
    ) -> Result<String, JsValue> {
        let (mut m, chroms) = self.chroms(slot, size, read)?;
        mzlab_core::itemroutes::analog(&mut m, &chroms, i as i64, n as i64)
            .map_err(|e| error_json(&e))
    }

    /// The points of a transition at their places (`ion_image::trace_places`): the module `raw` makes the image of them.
    pub fn trace_places(
        &mut self,
        slot: u32,
        size: f64,
        read: Function,
        query: &str,
    ) -> Result<String, JsValue> {
        let (mut m, chroms) = self.chroms(slot, size, read)?;
        mzlab_core::ion_image::trace_places(&mut m, &chroms, &Query::parse(query))
            .map_err(|e| error_json(&e))
    }

    /// `/api/chrom?kind=pda`: the UV trace of the file at `slot`.
    pub fn item_pda(&mut self, slot: u32, size: f64, read: Function) -> Result<String, JsValue> {
        let (mut m, chroms) = self.chroms(slot, size, read)?;
        mzlab_core::itemroutes::pda_trace(&mut m, &chroms).map_err(|e| error_json(&e))
    }

    /// `/api/map?kind=pda`: the 2D DAD optical matrix.
    pub fn item_pda_map(
        &mut self,
        slot: u32,
        size: f64,
        read: Function,
    ) -> Result<String, JsValue> {
        let mut m = self.mzml_of(slot, size, read)?;
        mzlab_core::itemroutes::pda_map(&mut m).map_err(|e| error_json(&e))
    }

    /// `/api/uvxic`: the trace of the DAD at the wavelengths `nm0`..`nm1`.
    pub fn item_pda_wavelength(
        &mut self,
        slot: u32,
        size: f64,
        read: Function,
        nm0: f64,
        nm1: f64,
    ) -> Result<String, JsValue> {
        let mut m = self.mzml_of(slot, size, read)?;
        mzlab_core::itemroutes::pda_wavelength(&mut m, nm0, nm1).map_err(|e| error_json(&e))
    }

    /// `/api/uvspec`: the UV spectrum of the DAD between `rt0` and `rt1`.
    pub fn item_pda_spectrum(
        &mut self,
        slot: u32,
        size: f64,
        read: Function,
        rt0: f64,
        rt1: f64,
    ) -> Result<String, JsValue> {
        let mut m = self.mzml_of(slot, size, read)?;
        mzlab_core::itemroutes::pda_spectrum(&mut m, rt0, rt1).map_err(|e| error_json(&e))
    }

    /// The optical matrix of the file at `slot` as one block of bytes (`transport::encode_dad`): the lazy `dad` module (purity, blank subtraction, the UV-Vis slot) reads it.
    pub fn item_pda_matrix(
        &mut self,
        slot: u32,
        size: f64,
        read: Function,
    ) -> Result<Vec<u8>, JsValue> {
        let mut m = self.mzml_of(slot, size, read)?;
        let d = mzlab_core::itemroutes::pda_dad(&mut m).map_err(|e| error_json(&e))?;
        Ok(mzlab_core::transport::encode_dad(&d))
    }

    /// `/api/delay` of the item `item` of the file at `slot` (the estimate the UV-Vis slot uses when the page gives no delay).
    pub fn item_pda_delay(
        &mut self,
        slot: u32,
        item: &str,
        size: f64,
        read: Function,
    ) -> Result<String, JsValue> {
        let r = self.idx.get_mut(&slot).ok_or_else(no_index)?;
        let end = r.idx.scans.last().map_or(0, |s| s.end);
        let mut m = self.nat.mzml(slot, read, size)?;
        let chroms = r
            .idx
            .layout
            .chromatograms(&mut m, end)
            .map_err(|e| error_json(&e))?;
        r.delay_item(&mut m, &chroms, item)
            .map_err(|e| error_json(&e))
    }

    /// `/api/uvpropose`: the XWC band proposed from the DAD (at the strongest TWC peak, or in `rt0`..`rt1`).
    pub fn item_pda_propose(
        &mut self,
        slot: u32,
        size: f64,
        read: Function,
        rt0: f64,
        rt1: f64,
    ) -> Result<String, JsValue> {
        let mut m = self.mzml_of(slot, size, read)?;
        mzlab_core::itemroutes::pda_propose(&mut m, rt0, rt1).map_err(|e| error_json(&e))
    }

    /// `api/chrom` of the MRM file at `slot`: the chromatogram of the mzML with that kind (`tic`, `bpc`, `srm`).
    pub fn mrm_chrom(
        &mut self,
        slot: u32,
        size: f64,
        read: Function,
        kind: &str,
    ) -> Result<String, JsValue> {
        let Some(r) = self.idx.get_mut(&slot) else {
            return Err(error_json(&mzlab_core::Error::new("error.badIndex")));
        };
        let end = r.idx.scans.last().map_or(0, |s| s.end);
        let mut m = self.nat.mzml(slot, read, size)?;
        let chroms = r
            .idx
            .layout
            .chromatograms(&mut m, end)
            .map_err(|e| error_json(&e))?;
        mzlab_core::itemroutes::mrm_chrom(&mut m, &chroms, kind).map_err(|e| error_json(&e))
    }

    /// `dad peaks` of the item `item` of the file at `slot`: the UV peaks (total trace, or the band `nm0`..`nm1`) with their lambda-max and the top `top` ions of the MS
    /// scan at each time less the delay (`offset` in minutes; a non-finite one is the engine's estimate).
    #[allow(clippy::too_many_arguments)]
    pub fn item_pda_peaks(
        &mut self,
        slot: u32,
        item: &str,
        size: f64,
        read: Function,
        nm0: f64,
        nm1: f64,
        top: u32,
        level: u32,
        offset: f64,
    ) -> Result<String, JsValue> {
        let r = self.idx.get_mut(&slot).ok_or_else(no_index)?;
        let end = r.idx.scans.last().map_or(0, |s| s.end);
        let mut m = self.nat.mzml(slot, read, size)?;
        let chroms = r
            .idx
            .layout
            .chromatograms(&mut m, end)
            .map_err(|e| error_json(&e))?;
        let (po, mo) = (
            mzlab_core::wiff::dad_peaks::PeakOpts::from_args(nm0, nm1),
            mzlab_core::pdapeaks::MsOpts::from_args(top, level, offset),
        );
        r.pda_peaks_item(&mut m, &chroms, item, &po, &mo)
            .map_err(|e| error_json(&e))
    }

    /// `/api/delay` of the item `item` of the file at `slot`.
    pub fn item_delay(
        &mut self,
        slot: u32,
        item: &str,
        size: f64,
        read: Function,
    ) -> Result<String, JsValue> {
        let r = self.idx.get_mut(&slot).ok_or_else(no_index)?;
        let end = r.idx.scans.last().map_or(0, |s| s.end);
        let mut m = self.nat.mzml(slot, read, size)?;
        let chroms = r
            .idx
            .layout
            .chromatograms(&mut m, end)
            .map_err(|e| error_json(&e))?;
        r.delay_item(&mut m, &chroms, item)
            .map_err(|e| error_json(&e))
    }
}

impl Engine {
    /// The mzML of the file at `slot` without its chromatogram list (the optical matrix routes do not need it).
    fn mzml_of(&mut self, slot: u32, size: f64, read: Function) -> Result<Mzml<Src<'_>>, JsValue> {
        self.idx.get(&slot).ok_or_else(no_index)?;
        self.nat.mzml(slot, read, size)
    }

    fn chroms(
        &mut self,
        slot: u32,
        size: f64,
        read: Function,
    ) -> Result<(Mzml<Src<'_>>, Arc<Vec<Chrom>>), JsValue> {
        let r = self.idx.get(&slot).ok_or_else(no_index)?;
        let end = r.idx.scans.last().map_or(0, |s| s.end);
        let mut m = self.nat.mzml(slot, read, size)?;
        let chroms = r
            .idx
            .layout
            .chromatograms(&mut m, end)
            .map_err(|e| error_json(&e))?;
        Ok((m, chroms))
    }
}

/// An engine error as a JS value; the slot has no index open.
fn no_index() -> JsValue {
    error_json(&mzlab_core::Error::new("error.badIndex"))
}
