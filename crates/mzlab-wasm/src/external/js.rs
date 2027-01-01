//! `JsModule`: the `Module` of `external.rs` over the JS functions of a session of a readers module (`lettore-esterno.js`).
use js_sys::{Array, Float32Array, Float64Array, Function, Reflect, Uint8Array};
use mzlab_core::error::{Error, Result};
use mzlab_core::mzml::Spectrum;
use mzlab_core::transport::{decode_scansione, scan_from_parts, Intensity};
use wasm_bindgen::prelude::*;

use super::{broken, module_error, Module};

/// The functions of a session of the module, JS functions that already hold the handle of the session: `samples()`, `index(c)`, `scan(c, k)`, `method(c)`, `missing(c)`, ...
pub(crate) struct JsModule {
    session: JsValue,
    // `scan_parts` of a module that hands a scan over as its head and two views of its columns (an older build has only `scan`)
    parts: Option<Function>,
    // `row_extra` of a module that gives the extras of a row apart (an older build has only `scan_extra`)
    rows: bool,
}

impl JsModule {
    pub(crate) fn new(session: JsValue) -> Self {
        let parts = Reflect::get(&session, &JsValue::from_str("scan_parts"))
            .ok()
            .and_then(|f| f.dyn_into().ok());
        let rows =
            Reflect::get(&session, &JsValue::from_str("row_extra")).is_ok_and(|f| f.is_function());
        JsModule {
            session,
            parts,
            rows,
        }
    }

    fn call(&self, name: &str, args: &[JsValue]) -> Result<JsValue> {
        let f: Function = Reflect::get(&self.session, &JsValue::from_str(name))
            .ok()
            .and_then(|f| f.dyn_into().ok())
            .ok_or_else(|| broken(name))?;
        let a: Array = args.iter().collect();
        f.apply(&self.session, &a).map_err(|e| from_module(name, e))
    }

    /// A `Uint8Array` answer, copied once into the memory of the engine.
    fn byte(&self, name: &str, args: &[JsValue]) -> Result<Vec<u8>> {
        let a: Uint8Array = self
            .call(name, args)?
            .dyn_into()
            .map_err(|_| broken(name))?;
        Ok(a.to_vec())
    }

    fn text(&self, name: &str, args: &[JsValue]) -> Result<String> {
        self.call(name, args)?
            .as_string()
            .ok_or_else(|| broken(name))
    }
}

impl Drop for JsModule {
    /// Frees the session of the module.
    fn drop(&mut self) {
        drop(self.call("close", &[]));
    }
}

/// The error a module threw: its JSON, or the key of a broken module.
fn from_module(name: &str, e: JsValue) -> Error {
    match e.as_string() {
        Some(t) => module_error(&t),
        None => broken(name),
    }
}

/// The scan from `scan_parts`: the columns are views of the module's memory, valid until its next call, so each is copied here at once, in one piece.
fn from_parts(k: usize, r: JsValue) -> Result<Spectrum> {
    let a: Array = r.dyn_into().map_err(|_| broken("scan"))?;
    let head: Uint8Array = a.get(0).dyn_into().map_err(|_| broken("scan"))?;
    let mz: Float64Array = a.get(1).dyn_into().map_err(|_| broken("scan"))?;
    let mz = mz.to_vec();
    let y = a.get(2);
    let y = match y.dyn_ref::<Float64Array>() {
        Some(w) => Intensity::Larghe(w.to_vec()),
        None => Intensity::Strette(
            y.dyn_into::<Float32Array>()
                .map_err(|_| broken("scan"))?
                .to_vec(),
        ),
    };
    scan_from_parts(k, &head.to_vec(), mz, y)
}

impl Module for JsModule {
    fn protocol(&mut self) -> Result<u32> {
        self.call("protocol", &[])?
            .as_f64()
            .map(|v| v as u32)
            .ok_or_else(|| broken("protocol"))
    }
    fn samples(&mut self) -> Result<String> {
        self.text("samples", &[])
    }
    fn index(&mut self, c: usize) -> Result<Vec<u8>> {
        self.byte("index", &[(c as f64).into()])
    }
    fn index_rows(&mut self, c: usize) -> Result<Vec<u8>> {
        let there = Reflect::get(&self.session, &JsValue::from_str("index_rows"))
            .is_ok_and(|f| f.is_function());
        match there {
            true => self.byte("index_rows", &[(c as f64).into()]),
            false => self.index(c),
        }
    }
    fn scan(&mut self, c: usize, k: usize) -> Result<Vec<u8>> {
        self.byte("scan", &[(c as f64).into(), (k as f64).into()])
    }
    fn scan_spectrum(&mut self, c: usize, k: usize) -> Result<Spectrum> {
        let Some(f) = &self.parts else {
            return decode_scansione(k, &self.scan(c, k)?);
        };
        let r = f
            .call2(&self.session, &(c as f64).into(), &(k as f64).into())
            .map_err(|e| from_module("scan", e))?;
        from_parts(k, r)
    }
    fn scan_extra(&mut self, c: usize, k: usize) -> Result<Vec<u8>> {
        self.byte("scan_extra", &[(c as f64).into(), (k as f64).into()])
    }
    fn row_extra(&mut self, c: usize, k: usize) -> Result<Vec<u8>> {
        let name = if self.rows { "row_extra" } else { "scan_extra" };
        self.byte(name, &[(c as f64).into(), (k as f64).into()])
    }
    fn scan_profile(&mut self, c: usize, k: usize) -> Result<Option<Vec<u8>>> {
        if !self.has("scan_profile") {
            return Ok(None);
        }
        let v = self.call("scan_profile", &[(c as f64).into(), (k as f64).into()])?;
        Ok(v.dyn_into::<Uint8Array>().ok().map(|a| a.to_vec()))
    }
    fn scan_header(&mut self, c: usize, k: usize) -> Result<String> {
        self.text("scan_header", &[(c as f64).into(), (k as f64).into()])
    }
    fn chromatograms(&mut self, c: usize) -> Result<String> {
        self.text("chromatograms", &[(c as f64).into()])
    }
    fn chromatogram(&mut self, c: usize, id: &str) -> Result<String> {
        self.text("chromatogram", &[(c as f64).into(), id.into()])
    }
    fn method(&mut self, c: usize) -> Result<String> {
        self.text("method", &[(c as f64).into()])
    }
    fn file_header(&mut self, c: usize) -> Result<String> {
        self.text("file_header", &[(c as f64).into()])
    }
    fn missing(&mut self, c: usize) -> Result<u32> {
        // a session of an older module has no such function
        Ok(self
            .call("missing", &[(c as f64).into()])
            .ok()
            .and_then(|v| v.as_f64())
            .map_or(0, |v| v as u32))
    }
    fn declared(&mut self, c: usize) -> Result<Option<u32>> {
        // a session of an older module has no such function
        Ok(self
            .call("declared", &[(c as f64).into()])
            .ok()
            .and_then(|v| v.as_f64())
            .map(|v| v as u32))
    }
    fn cause(&mut self, c: usize) -> Result<String> {
        // a session of an older module has no such function
        Ok(self
            .call("cause", &[(c as f64).into()])
            .ok()
            .and_then(|v| v.as_string())
            .unwrap_or_default())
    }
    fn dad_map(&mut self, c: usize) -> Result<Option<String>> {
        self.optical("dad_map", &[(c as f64).into()])
    }
    fn dad_spectrum(&mut self, c: usize, rt0: f64, rt1: f64) -> Result<Option<String>> {
        self.optical("dad_spectrum", &[(c as f64).into(), rt0.into(), rt1.into()])
    }
    fn dad_wavelength(&mut self, c: usize, nm0: f64, nm1: f64) -> Result<Option<String>> {
        self.optical(
            "dad_wavelength",
            &[(c as f64).into(), nm0.into(), nm1.into()],
        )
    }
    fn dad_propose(&mut self, c: usize, rt0: f64, rt1: f64) -> Result<Option<String>> {
        self.optical("dad_propose", &[(c as f64).into(), rt0.into(), rt1.into()])
    }
    fn dad_data(&mut self, c: usize) -> Result<Option<Vec<u8>>> {
        if !self.has("dad_data") {
            return Ok(None);
        }
        let v = self.call("dad_data", &[(c as f64).into()])?;
        Ok(v.dyn_into::<Uint8Array>().ok().map(|a| a.to_vec()))
    }
}

impl JsModule {
    fn has(&self, name: &str) -> bool {
        Reflect::get(&self.session, &JsValue::from_str(name)).is_ok_and(|f| f.is_function())
    }

    /// A text answer that may be `null` (no optical matrix); a session of a module without the function has none either.
    fn optical(&self, name: &str, args: &[JsValue]) -> Result<Option<String>> {
        if !self.has(name) {
            return Ok(None);
        }
        Ok(self.call(name, args)?.as_string())
    }
}
