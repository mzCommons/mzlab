//! The methods (`.dam`) of the session and the routes of one item that read how it was acquired (`api/method`, `api/method_warnings`, `api/analog`,
//! `api/delay`, `api/chrom?kind=pda`, `api/gradient`): the same answers as `mzlab/app.py`, from the index and the mzML (low resolution only).
use super::{error_json, Engine};
use crate::natives::Src;
use js_sys::Function;
use mzlab_core::gradient::{self, Gradient};
use mzlab_core::json::{self, Out};
use mzlab_core::labmethods::{self, Lab};
use mzlab_core::mzmlhead::{Chrom, Mzml};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
impl Engine {
    /// Forgets every loaded method (the worker loads them again, oldest first, with `lab_put`).
    pub fn lab_clear(&mut self) {
        self.labs.clear();
    }

    /// Loads (or replaces) the method `name` (the bytes of a `.dam`, a Waters `.EXP` or a Shimadzu `.lcm`); a file that cannot be read is kept with the reason.
    pub fn lab_put(&mut self, name: &str, data: &[u8]) {
        self.labs.retain(|(l, _)| l.name != name);
        self.labs
            .push((Lab::read(name, data.to_vec()), data.len() as u64));
    }

    /// Loads (or replaces) the Thermo method `name` (`.meth`) from its `method/1` document, read from the file by the readers module.
    pub fn lab_put_doc(&mut self, name: &str, doc: &[u8], size: f64) {
        self.labs.retain(|(l, _)| l.name != name);
        self.labs.push((Lab::read_doc(name, doc), size as u64));
    }

    /// `App.methods()`: `[{name, size, info}]`, oldest first.
    pub fn lab_list(&self) -> String {
        let mut o = Out::default();
        o.raw("[");
        for (i, (l, size)) in self.labs.iter().enumerate() {
            o.raw(if i > 0 { "," } else { "" });
            l.write_listed(*size, &mut o);
        }
        o.raw("]");
        o.0
    }

    /// `/api/method_warnings`; `have` = JSON array of the experiment types of the open items (sorted).
    pub fn lab_warnings(&self, have: &str) -> Result<String, JsValue> {
        let v = json::parse(have.as_bytes()).map_err(|e| error_json(&e))?;
        let have: Vec<String> = v
            .arr()
            .iter()
            .filter_map(|x| x.str().map(String::from))
            .collect();
        Ok(labmethods::warnings_json(&self.labs(), &have))
    }

    /// `/api/method` of the item `item` (`name` or `name#tag`) of the file at `slot` (`size` bytes of mzML read through `read`).
    pub fn lab_method(
        &mut self,
        slot: u32,
        item: &str,
        size: f64,
        read: Function,
    ) -> Result<String, JsValue> {
        let data = self.item_data(slot, item, size, read)?;
        labmethods::method_json(&data, &self.labs(), item).map_err(|e| error_json(&e))
    }

    /// `App.gradient` without the typed one: the pump program of the method preselected for the item, `"null"` when it has none.
    pub fn lab_gradient(
        &mut self,
        slot: u32,
        item: &str,
        size: f64,
        read: Function,
    ) -> Result<String, JsValue> {
        let data = self.item_data(slot, item, size, read)?;
        let labs = self.labs();
        let pick = labmethods::pick(&data, &labs, item).map_err(|e| error_json(&e))?;
        match gradient::from_dam(labmethods::lc_of(&labs, pick)).map_err(|e| error_json(&e))? {
            Some(g) => Ok(text(&g)),
            None => Ok("null".to_string()),
        }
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
    pub fn item_pda_wavelength(&mut self, slot: u32, size: f64, read: Function, nm0: f64, nm1: f64) -> Result<String, JsValue> {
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
    pub fn item_pda_matrix(&mut self, slot: u32, size: f64, read: Function) -> Result<Vec<u8>, JsValue> {
        let mut m = self.mzml_of(slot, size, read)?;
        let d = mzlab_core::itemroutes::pda_dad(&mut m).map_err(|e| error_json(&e))?;
        Ok(mzlab_core::transport::encode_dad(&d))
    }

    /// `/api/delay` of the item `item` of the file at `slot` (the estimate the UV-Vis slot uses when the page gives no delay).
    pub fn item_pda_delay(&mut self, slot: u32, item: &str, size: f64, read: Function) -> Result<String, JsValue> {
        let r = self.idx.get_mut(&slot).ok_or_else(no_index)?;
        let end = r.idx.scans.last().map_or(0, |s| s.end);
        let mut m = self.nat.mzml(slot, read, size)?;
        let chroms = m.chromatograms(end).map_err(|e| error_json(&e))?;
        r.delay_item(&mut m, &chroms, item).map_err(|e| error_json(&e))
    }

    /// `/api/uvpropose`: the XWC band proposed from the DAD (at the strongest TWC peak, or in `rt0`..`rt1`).
    pub fn item_pda_propose(&mut self, slot: u32, size: f64, read: Function, rt0: f64, rt1: f64) -> Result<String, JsValue> {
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
        let chroms = m.chromatograms(end).map_err(|e| error_json(&e))?;
        mzlab_core::itemroutes::mrm_chrom(&mut m, &chroms, kind).map_err(|e| error_json(&e))
    }

    /// `dad peaks` of the item `item` of the file at `slot`: the UV peaks (total trace, or the band `nm0`..`nm1`) with their lambda-max and the top `top` ions of the MS
    /// scan at each time less the delay (`offset` in minutes; a non-finite one is the engine's estimate).
    #[allow(clippy::too_many_arguments)]
    pub fn item_pda_peaks(&mut self, slot: u32, item: &str, size: f64, read: Function, nm0: f64, nm1: f64, top: u32, level: u32, offset: f64) -> Result<String, JsValue> {
        let r = self.idx.get_mut(&slot).ok_or_else(no_index)?;
        let end = r.idx.scans.last().map_or(0, |s| s.end);
        let mut m = self.nat.mzml(slot, read, size)?;
        let chroms = m.chromatograms(end).map_err(|e| error_json(&e))?;
        let (po, mo) = (mzlab_core::wiff::dad_peaks::PeakOpts::from_args(nm0, nm1), mzlab_core::pdapeaks::MsOpts::from_args(top, level, offset));
        r.pda_peaks_item(&mut m, &chroms, item, &po, &mo).map_err(|e| error_json(&e))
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
        let chroms = m.chromatograms(end).map_err(|e| error_json(&e))?;
        r.delay_item(&mut m, &chroms, item)
            .map_err(|e| error_json(&e))
    }
}

impl Engine {
    pub(crate) fn labs(&self) -> Vec<Lab> {
        self.labs.iter().map(|(l, _)| l.clone()).collect()
    }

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
    ) -> Result<(Mzml<Src<'_>>, Vec<Chrom>), JsValue> {
        let r = self.idx.get(&slot).ok_or_else(no_index)?;
        let end = r.idx.scans.last().map_or(0, |s| s.end);
        let mut m = self.nat.mzml(slot, read, size)?;
        let chroms = m.chromatograms(end).map_err(|e| error_json(&e))?;
        Ok((m, chroms))
    }

    /// `Item.method()` as JSON.
    pub(crate) fn item_data(
        &mut self,
        slot: u32,
        item: &str,
        size: f64,
        read: Function,
    ) -> Result<String, JsValue> {
        let r = self.idx.get(&slot).ok_or_else(no_index)?;
        let mut m = self.nat.mzml(slot, read, size)?;
        mzlab_core::itemroutes::item_method(&r.idx, &mut m, item).map_err(|e| error_json(&e))
    }
}

fn text(g: &Gradient) -> String {
    let mut o = Out::default();
    g.write(&mut o);
    o.0
}

/// `/api/gradient_parse` and the text/model forms of `POST /api/gradient`: `fmt` = `course`, `chromeleon` or `csv` (with `text`), or `model`
/// (`text` is the JSON of the model); the gradient model as JSON.
#[wasm_bindgen]
pub fn gradient_make(fmt: &str, text_in: &str) -> Result<String, JsValue> {
    let g = match fmt {
        "course" => gradient::course(),
        "chromeleon" => mzlab_core::chromeleon::parse(text_in),
        "model" => json::parse(text_in.as_bytes()).and_then(|v| gradient::model_from_json(&v)),
        _ => gradient::parse_csv(text_in),
    };
    g.map(|g| text(&g)).map_err(|e| error_json(&e))
}

/// An engine error as a JS value; the slot has no index open.
fn no_index() -> JsValue {
    error_json(&mzlab_core::Error::new("error.badIndex"))
}
