//! The provisional TIC of a `.raw` in the `thermo` module: its scan index and scan events alone (`mzlab_core::rawreader::early_tic`), read from the dropped
//! files before the reader is opened whole, so the page draws it before any trailer, log or scan is read (tic-nativo.js, idx-worker.js `early`).
use js_sys::Function;
use wasm_bindgen::prelude::*;

use crate::reading::Members;

/// `rt[n]` then `tic[n]` of the MS1 scans of the `.raw` of the dataset (every scan when none is MS1), as `readers::tic_ms1` of its index; empty when
/// the head of the file cannot say them (the page then reads the index as before).
#[wasm_bindgen]
pub fn early_tic(names: js_sys::Array, sizes: &[f64], read: Function) -> Vec<f64> {
    let names: Vec<String> = names
        .iter()
        .map(|v| v.as_string().unwrap_or_default())
        .collect();
    if names.len() != sizes.len() {
        return Vec::new();
    }
    let sizes = sizes.to_vec();
    let mut fs = Members { names, sizes, read }.fileset();
    mzlab_core::rawreader::early_tic(&mut fs).map_or_else(Vec::new, |(mut rt, tic)| {
        rt.extend(tic);
        rt
    })
}

/// The first window on the `.raw` of the dataset from one reading of its head (`mzlab_core::rawreader::first`): `n`, `rt[n]`, `tic[n]` as doubles,
/// then the bytes of `early_scan/1` of scan `k` (`k` < 0: the scan nearest to `rt`, or with `rt` not a number the one at the apex of the TIC), none
/// when that scan is left to the reader. Empty when the head cannot say the TIC.
#[wasm_bindgen]
pub fn early_first(
    names: js_sys::Array,
    sizes: &[f64],
    read: Function,
    k: i32,
    rt: f64,
    on_tic: JsValue,
) -> Vec<u8> {
    let names: Vec<String> = names
        .iter()
        .map(|v| v.as_string().unwrap_or_default())
        .collect();
    if names.len() != sizes.len() {
        return Vec::new();
    }
    let sizes = sizes.to_vec();
    let mut fs = Members { names, sizes, read }.fileset();
    use mzlab_core::rawreader::Which;
    let which = match usize::try_from(k) {
        Ok(k) => Which::K(k),
        Err(_) if rt.is_nan() => Which::Apex,
        Err(_) => Which::Rt(rt),
    };
    let mut tell = teller(&on_tic);
    let Some(f) = mzlab_core::rawreader::first(&mut fs, which, &mut tell) else {
        return Vec::new();
    };
    let mut out = Vec::with_capacity(8 + 16 * f.rt.len() + f.scan.as_ref().map_or(0, Vec::len));
    out.extend_from_slice(&(f.rt.len() as f64).to_le_bytes());
    f.rt.iter()
        .chain(&f.tic)
        .for_each(|v| out.extend_from_slice(&v.to_le_bytes()));
    out.extend_from_slice(f.scan.as_deref().unwrap_or_default());
    out
}

// The `.raw` of the sample this worker keeps warm while the index is built (`mzlab_core::rawreader::Warm`): one per worker, a side worker of the
// index pool lives for one sample (idx-worker.js op "warm").
thread_local! { static WARM: std::cell::RefCell<Option<mzlab_core::rawreader::Warm>> = const { std::cell::RefCell::new(None) }; }

/// Opens the `.raw` of the dataset and keeps it: `true` when its scans can be read from the head (`early_warm_scan`), `false` when they are left to
/// the reader as before. `on_tic` (a function, or nothing) hears the TIC as `early_first` gives it (`rt[n]` then `tic[n]`) as soon as it is read.
#[wasm_bindgen]
pub fn early_warm(names: js_sys::Array, sizes: &[f64], read: Function, on_tic: JsValue) -> bool {
    let names: Vec<String> = names
        .iter()
        .map(|v| v.as_string().unwrap_or_default())
        .collect();
    if names.len() != sizes.len() {
        return false;
    }
    let sizes = sizes.to_vec();
    let mut tell = teller(&on_tic);
    let w = mzlab_core::rawreader::Warm::open(Members { names, sizes, read }.fileset(), &mut tell);
    let ok = w.is_some();
    WARM.with(|s| *s.borrow_mut() = w);
    ok
}

/// The bytes of `early_scan/1` of scan `k` of the kept `.raw` (`k` < 0: the scan nearest to `rt`, or with `rt` not a number the one at the apex of
/// the TIC), as `early_first` gives them; empty when that scan is left to the reader or nothing is kept.
/// With a physical parent, verify the requested MS2 row (-1 for the first child), ignoring rt.
#[wasm_bindgen]
pub fn early_warm_scan(k: i32, rt: f64, parent: Option<u32>) -> Vec<u8> {
    if let Some(parent) = parent {
        return WARM
            .with(|s| {
                let mut slot = s.borrow_mut();
                let w = slot.as_mut()?;
                if k == -1 {
                    w.child(parent as usize)
                } else {
                    w.child_at(parent as usize, usize::try_from(k).ok()?)
                }
            })
            .unwrap_or_default();
    }
    use mzlab_core::rawreader::Which;
    let which = match usize::try_from(k) {
        Ok(k) => Which::K(k),
        Err(_) if rt.is_nan() => Which::Apex,
        Err(_) => Which::Rt(rt),
    };
    WARM.with(|s| s.borrow_mut().as_mut().and_then(|w| w.scan(which)))
        .unwrap_or_default()
}

/// Lets the kept `.raw` go (its memory goes back with the worker that ends after it).
#[wasm_bindgen]
pub fn early_warm_close() {
    WARM.with(|s| *s.borrow_mut() = None);
}

/// The TIC handed to the page's `on_tic` (a function, or nothing) as `rt[n]` then `tic[n]`.
fn teller(on_tic: &JsValue) -> impl FnMut(&[f64], &[f64]) + '_ {
    move |rt, tic| {
        if let Some(f) = on_tic.dyn_ref::<Function>() {
            let v: Vec<f64> = rt.iter().chain(tic).copied().collect();
            let _ = f.call1(&JsValue::NULL, &js_sys::Float64Array::from(&v[..]));
        }
    }
}
