//! wasm-bindgen bridge of the reads of a raw file through its `.mzidx` (`docs/agenti/raw-access.md`): what a sample holds, masses and ions over time, the
//! spectrum of a window, product-ion scans, isotopes, companions, purity checks, the profile of a series and the ion scale of the integrations table.
//! In files of their own: the ion mobility map (`mobility`), the chemical background of the TIC (`ticfondo`) and the analysis of a diode array (`dad`).
//! One `.wasm` for all of them (`docs/agenti/wasm-join.md`): they share the index reader, and the index a request opened serves the next request of any kind.
//! The worker of the engine fetches it on the first request (`load("raw")` of `mzlab/web/rust-raw.js` and `rust-manions.js`). Errors are JSON
//! `{"error_key", "params"}` strings, as in the engine; the two functions of the integrations table answer "E" + that JSON, as in `rotte`.
#![forbid(unsafe_code)]
use std::cell::RefCell;

use js_sys::Function;
use mzlab_bridge::{error_json, JsReader};
use mzlab_core::routes::{Query, Routes};
use mzlab_core::routes_held::Held;
use wasm_bindgen::prelude::*;

mod dad;
mod mobility;
mod ticfondo;

mzlab_bridge::bridge!("raw/3");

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

    /// `api/specions?[rt0=A&rt1=B][&level=..&precursor=..&scans=..&min_rel=..&bg0=..&bg1=..&injection=..]`: the ions of a mean spectrum, as `mzlab-cli spectrum ions`.
    spec_ions => spec_ions_route;

    /// `api/injections?[level=..&precursor=..]`: the plugs of a flow injection run, as `mzlab-cli spectrum injections`.
    injections => injections_route;

    /// `api/ionimage?[mz=M[&ppm=..|&tol=..]][&level=..&precursor=..&norm=none|tic]`: `ion-image/1`, the image of an ion over the pixels of an imaging
    /// run, as `mzlab-cli trace image`.
    ion_image => ion_image_route;
}

/// `api/ionimage?tr=ID|all[&norm=none|tic]`: `ion-image/1` of a transition; `places` = the engine's `trace_places` of the same query.
#[wasm_bindgen]
pub fn trace_image(places: &str, query: &str) -> Result<String, JsValue> {
    mzlab_core::ion_image::places_image(places, &Query::parse(query)).map_err(|e| error_json(&e))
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
