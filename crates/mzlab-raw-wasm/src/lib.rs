//! wasm-bindgen bridge of the reads of a raw file through its `.mzidx` (`docs/agenti/raw-access.md`): what a sample holds, masses and ions over time, the
//! spectrum of a window, product-ion scans, isotopes, companions, purity checks, the profile of a series and the ion scale of the integrations table.
//! One `.wasm` for all of them (`docs/agenti/wasm-join.md`): they share the index reader, and the index a request opened serves the next request of any kind.
//! The worker of the engine fetches it on the first request (`load("raw")` of `mzlab/web/rust-raw.js` and `rust-manions.js`). Errors are JSON
//! `{"error_key", "params"}` strings, as in the engine; the two functions of the integrations table answer "E" + that JSON, as in `rotte`.
#![forbid(unsafe_code)]
use std::cell::RefCell;

use js_sys::{Function, Uint8Array};
use mzlab_core::idxread::ReadAt;
use mzlab_core::routes::{Query, Routes};
use mzlab_core::routes_held::Held;
use wasm_bindgen::prelude::*;

/// Stable version of the bridge: the page checks that the loaded `.wasm` is the one it was built with.
const BRIDGE: &str = "raw/2";

fn error_json(e: &mzlab_core::Error) -> JsValue {
    JsValue::from_str(&e.to_json())
}

#[wasm_bindgen]
pub fn version() -> String {
    BRIDGE.to_string()
}

/// The message of a panic goes to a global of the worker (`__mzlabPanic`) before the abort, as in the engine.
#[wasm_bindgen(start)]
pub fn start() {
    std::panic::set_hook(Box::new(|info| {
        let _ = js_sys::Reflect::set(
            &js_sys::global(),
            &"__mzlabPanic".into(),
            &info.to_string().into(),
        );
    }));
}

/// Bytes of an index file asked to JS: `read(offset, length) -> Uint8Array` (as the engine's reader).
struct JsReader(Function);

impl ReadAt for JsReader {
    fn read_at(&mut self, off: u64, buf: &mut [u8]) -> mzlab_core::Result<()> {
        let bad = || mzlab_core::idxread::read_error(off, buf.len());
        let v = self
            .0
            .call2(
                &JsValue::NULL,
                &(off as f64).into(),
                &(buf.len() as f64).into(),
            )
            .map_err(|_| bad())?;
        let a: Uint8Array = v.dyn_into().map_err(|_| bad())?;
        if a.length() as usize != buf.len() {
            return Err(bad());
        }
        a.copy_to(buf);
        Ok(())
    }
}

thread_local! {
    /// The index of the last request, kept open for the next request on the same file (`mzlab_core::routes_held`).
    static HELD: RefCell<Held<JsReader>> = RefCell::default();
}

/// `route` over the index of `size` bytes read by `read`, `pol` as the engine's `set_polarity` (0 = every section). `key`, the page's name for the index
/// (changed when it is rebuilt), keeps it open for the next request; none opens it for this one only. Not inlined: one copy holds the index reader.
#[inline(never)]
fn answer(
    size: f64,
    read: Function,
    pol: i32,
    query: &str,
    key: Option<String>,
    route: Route,
) -> Result<String, JsValue> {
    let pol = [1, -1].contains(&pol).then_some(pol as i8);
    HELD.with_borrow_mut(|h| {
        h.answer(key, size as u64, JsReader(read), pol, |r| {
            route(r, &Query::parse(query))
        })
    })
    .map(Option::unwrap_or_default)
    .map_err(|e| error_json(&e))
}

/// A route of `Routes` that answers a query.
type Route = fn(&mut Routes<JsReader>, &Query) -> mzlab_core::Result<Option<String>>;

/// Lets the held index go: the page removed or replaced its file.
#[wasm_bindgen]
pub fn forget() {
    HELD.with_borrow_mut(Held::forget);
}

/// Each route below is one function `(size, read, pol, query, key)`: the answer of `Routes::ROUTE` over the `.mzidx` of `size` bytes read by `read`
/// (`answer` above says what `pol` and `key` do).
macro_rules! routes {
    ($($(#[$doc:meta])* $name:ident => $route:ident;)*) => {$(
        $(#[$doc])*
        #[wasm_bindgen]
        pub fn $name(
            size: f64,
            read: Function,
            pol: i32,
            query: &str,
            key: Option<String>,
        ) -> Result<String, JsValue> {
            answer(size, read, pol, query, key, Routes::$route)
        }
    )*};
}

routes! {
    /// `api/rawinfo?probe=N[&offset_mz=M[&offset_rt=T]]`: what the sample holds, the members of `mzlab-cli raw info`.
    raw_info => raw_info_route;

    /// `api/rawxic?mz=LIST&rt=A,B[&da=..&ms_level=..&mz_offset=..&min_sn=..]`: `{members, "rows":[..]}`, the bytes `mzlab-cli raw xic` prints per sample.
    raw_xic => raw_xic_route;

    /// `api/specsum?rt0=A&rt1=B[&level=..&precursor=..&fill_ms=..]`: the evidence of `mzlab-cli spectrum get --sum`.
    spec_sum => spec_sum_route;

    /// `api/mdf?md=LO-HI[&mz0=A&mz1=B&ms_level=N]`: the mass-defect-filtered chromatogram of `mzlab-cli raw mdf`.
    mdf_trace => mdf_route;

    /// `api/xicions?mz=LIST&tol=LIST&ions=1[&ms_level=..&smooth=..&mz_offset=..&scan_type=..&fill_ms=..]`: `{ion_scale, ion_scale_choice, traces}`,
    /// the ion scale of `mzlab-cli trace xic --ions`.
    xic_ions => xic_ions_route;

    /// `api/rawscan?rt=A,B[&bin=..&mz_range=..&top=..&ms_level=..&channel=..&mz_offset=..&min_z=..]`: `{members, "summary":{..}, "rows":[..]}`,
    /// the bytes `mzlab-cli raw scan` prints per sample.
    raw_scan => raw_scan_route;

    /// `api/rawms2?op=list|spectrum|xic[&...]`: `{members, "summary":{..}, "rows":[..]}`, the bytes `mzlab-cli raw ms2` prints.
    raw_ms2 => raw_ms2_route;

    /// `api/rawiso?mz=M&rt=A,B[&formula=..&adduct=..&bin=nominal&ms_level=..&mz_offset=..&<threshold>=..]`: `{members, "result":{..}}`, the bytes
    /// `mzlab-cli raw isotopes` prints per sample.
    raw_isotopes => raw_isotopes_route;

    /// `api/rawchecks?precursor=P[&...]`: purity of a precursor and the isotope fit of ion formulas, the bytes of `mzlab-cli raw ms2 checks`.
    raw_checks => raw_checks_route;

    /// `api/rawcomp?mz=M&rt=A,B[&mz_range=LO,HI&rel=..&ms_level=..&mz_offset=..&<threshold>=..]`: `{members, "result":{..}}`, the bytes
    /// `mzlab-cli raw companions` prints per sample (before `--limit`).
    raw_companions => raw_companions_route;

    /// `api/specpeak?rt0=A&rt1=B[&level=..&precursor=..&factor=..&side_min=..&gap_min=..&min_sn=..&min_points=..&tol_ppm=..&min_net=..&fill_ms=..]`: the
    /// answer of `mzlab-cli spectrum get --peak auto` (the apex, the window, the sides, the background and the spectrum).
    spec_peak => spec_peak_route;

    /// `api/specions?[rt0=A&rt1=B][&level=..&precursor=..&scans=..&min_rel=..]`: the ions of a mean spectrum, as `mzlab-cli spectrum ions`.
    spec_ions => spec_ions_route;
}

/// The figure of `raw profile` (`rawprofile_fig::figure_text`): the SVG of a `raw-profile/1` text (the answer of `raw_profile`), the
/// bytes `mzlab-cli raw profile --figure` writes; `rust-raw.js` calls it when the profile query has `figure=1`.
#[wasm_bindgen]
pub fn raw_profile_figure(doc: &str) -> Result<String, JsValue> {
    mzlab_core::rawprofile_fig::figure_text(doc).map_err(|e| error_json(&e))
}

/// The `rel=` text of a `liste/1` JSON of kind transformations (`massdiff::from_liste`), as the CLI sends it for `--list`.
#[wasm_bindgen]
pub fn companion_list(liste: &str) -> Result<String, JsValue> {
    mzlab_core::massdiff::from_liste(liste)
        .map(|v| mzlab_core::massdiff::rel_text(&v))
        .map_err(|e| error_json(&e))
}

/// `answers` = `[{"file", "answer"}]` (each `answer` the `/api/rawxic` text of one sample), `samples` a `samples/1` text, `query` the shape keys
/// (`quantity`, `rho_min`, `end_frac`, `inner_frac`, `flat_ratio`): the `raw-profile/1` document whose `quantity`, `shape_set`, `rows` and `series`
/// are the bytes `mzlab-cli raw profile` prints (`rawprofile::route_json`).
#[wasm_bindgen]
pub fn raw_profile(answers: &str, samples: &str, query: &str) -> Result<String, JsValue> {
    mzlab_core::rawprofile::route_json(answers, samples, query).map_err(|e| error_json(&e))
}

/// `manual_table` with the ion scale: `ions` = `{"samples":[{"scan_type"?, "scan_from"?, method values?, "traces"?}]}` (`manint_ions`). "E" + JSON = the
/// user's error.
#[wasm_bindgen]
pub fn manual_table_ions(files: &str, windows: &str, sums: bool, ions: &str) -> String {
    match mzlab_core::manint::table_text_ions(files, windows, sums, ions) {
        Ok(csv) => csv,
        Err(e) => format!("E{}", e.to_json()),
    }
}

/// What the call told the engine per sample (`manint::choices_text`): `[{"sample","scan_type","scan_type_from","facts","trace_factors","needs"}]`.
#[wasm_bindgen]
pub fn manual_ion_choices(files: &str, ions: &str) -> String {
    match mzlab_core::manint::choices_text(files, ions) {
        Ok(json) => json,
        Err(e) => format!("E{}", e.to_json()),
    }
}
