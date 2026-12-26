//! The optical (DAD / PDA) answers of the `agilent`, `sciex`, `shimadzu`, `waters`, `thermo`, `bruker`, `misc` and `traces` modules: the UV map, the spectrum in a window of time, the trace in a band of wavelengths, the proposed band, and the whole matrix
//! as bytes (`transport::encode_dad`). The engine's `ExternalReader` asks them; the module holds the matrix, the engine reads neither format. `null`: the sample has none.
use super::session::Sessions;
#[cfg(any(
    not(target_family = "wasm"),
    feature = "agilent",
    feature = "misc",
    feature = "traces",
    feature = "sciex",
    feature = "shimadzu",
    feature = "waters",
    feature = "thermo",
    feature = "bruker",
    feature = "misc",
    feature = "traces"
))]
use mzlab_core::transport::encode_dad;
use mzlab_core::Result;

impl Sessions {
    pub fn dad_map(&mut self, h: u32, c: usize) -> Result<Option<String>> {
        self.reader(h)?.dad_map(c)
    }
    pub fn dad_spectrum(&mut self, h: u32, c: usize, rt0: f64, rt1: f64) -> Result<Option<String>> {
        self.reader(h)?.dad_spectrum(c, rt0, rt1)
    }
    pub fn dad_wavelength(
        &mut self,
        h: u32,
        c: usize,
        nm0: f64,
        nm1: f64,
    ) -> Result<Option<String>> {
        self.reader(h)?.dad_wavelength(c, nm0, nm1)
    }
    pub fn dad_propose(&mut self, h: u32, c: usize, rt0: f64, rt1: f64) -> Result<Option<String>> {
        self.reader(h)?.dad_propose(c, rt0, rt1)
    }
    #[cfg(any(
        not(target_family = "wasm"),
        feature = "agilent",
        feature = "misc",
        feature = "traces",
        feature = "sciex",
        feature = "shimadzu",
        feature = "waters",
        feature = "thermo",
        feature = "bruker",
        feature = "misc",
        feature = "traces"
    ))]
    pub fn dad_data(&mut self, h: u32, c: usize) -> Result<Option<Vec<u8>>> {
        Ok(self.reader(h)?.dad_data(c)?.as_ref().map(encode_dad))
    }
}

/// The exports of the page: only the `agilent`, `sciex`, `shimadzu`, `waters`, `thermo`, `bruker`, `misc` and `traces` modules have a detector, the others keep them out.
#[cfg(any(
    feature = "agilent",
    feature = "misc",
    feature = "traces",
    feature = "sciex",
    feature = "shimadzu",
    feature = "waters",
    feature = "thermo",
    feature = "bruker",
    feature = "misc",
    feature = "traces"
))]
mod exports {
    use wasm_bindgen::prelude::*;

    use super::super::with_sessions;

    #[wasm_bindgen]
    pub fn dad_map(h: u32, c: u32) -> Result<Option<String>, JsValue> {
        with_sessions(|s| s.dad_map(h, c as usize))
    }
    #[wasm_bindgen]
    pub fn dad_spectrum(h: u32, c: u32, rt0: f64, rt1: f64) -> Result<Option<String>, JsValue> {
        with_sessions(|s| s.dad_spectrum(h, c as usize, rt0, rt1))
    }
    #[wasm_bindgen]
    pub fn dad_wavelength(h: u32, c: u32, nm0: f64, nm1: f64) -> Result<Option<String>, JsValue> {
        with_sessions(|s| s.dad_wavelength(h, c as usize, nm0, nm1))
    }
    #[wasm_bindgen]
    pub fn dad_propose(h: u32, c: u32, rt0: f64, rt1: f64) -> Result<Option<String>, JsValue> {
        with_sessions(|s| s.dad_propose(h, c as usize, rt0, rt1))
    }
    /// The whole matrix of sample `c` (`transport::encode_dad`), `null` without one.
    #[wasm_bindgen]
    pub fn dad_data(h: u32, c: u32) -> Result<Option<Vec<u8>>, JsValue> {
        with_sessions(|s| s.dad_data(h, c as usize))
    }
}
#[cfg(any(
    feature = "agilent",
    feature = "misc",
    feature = "traces",
    feature = "sciex",
    feature = "shimadzu",
    feature = "waters",
    feature = "thermo",
    feature = "bruker",
    feature = "misc",
    feature = "traces"
))]
pub use exports::{dad_data, dad_map, dad_propose, dad_spectrum, dad_wavelength};
