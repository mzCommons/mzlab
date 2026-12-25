//! The index of an mzML the page holds: its scan table (`prepare_upload`) and the `.mzidx` (`build_mzidx`).

use super::*;
use mzlab_core::mzidx;

pub(crate) fn f64s(b: &[u8]) -> Vec<f64> {
    b.chunks_exact(8)
        .map(|c| f64::from_le_bytes([c[0], c[1], c[2], c[3], c[4], c[5], c[6], c[7]]))
        .collect()
}

/// What the index builder and the loading table need of an uploaded mzML, without Python (`mzlab-core::upload`): the scan table as the eight inputs of
/// `build_mzidx` (levels, polarities, rt, tic, rows, source, run, hr1) and, at the end, the SHA-256 of the file. `read(offset, length)` gives the bytes. `budget_mb` is the budget of the instance (0 or NaN = 192). `sha256` and `probe`, when both given, are the fingerprints taken during the copy: the file is not read again for them.
#[wasm_bindgen]
pub fn prepare_upload(
    size: f64,
    read: Function,
    name: &str,
    sha256: Option<String>,
    probe: Option<String>,
    budget_mb: f64,
) -> Result<js_sys::Array, JsValue> {
    let mut r = JsReader { read };
    let known = sha256.zip(probe);
    // the scan table is estimated before it is kept: a file that does not fit is refused in order (`error.memoryBudget`, phase `table`)
    let p = mzlab_core::upload::prepare_in(
        &mut r,
        size as u64,
        name,
        known,
        Some(&MemBudget::from_request(budget_mb)),
    )
    .map_err(|e| error_json(&e))?;
    let t = &p.table;
    // copied straight from the wasm memory into JS typed arrays, seen as bytes (little-endian, as wasm is): no byte copy in the wasm memory
    let f8 = |v: &[f64]| Uint8Array::new(&js_sys::Float64Array::from(v).buffer());
    let out = js_sys::Array::new();
    out.push(&Uint8Array::from(&t.level[..]));
    out.push(&Uint8Array::new(
        &js_sys::Int8Array::from(&t.polarity[..]).buffer(),
    ));
    out.push(&f8(&t.rt));
    out.push(&f8(&t.tic));
    out.push(&Uint8Array::from(&t.scans_json[..]));
    out.push(&JsValue::from_str(&t.source_json));
    out.push(&JsValue::from_str(&t.run_json));
    out.push(&JsValue::from_bool(t.hr1));
    out.push(&JsValue::from_str(&p.sha256));
    // the spectra the file declares: the page compares them with the ones the index holds (a truncated file lacks the rest)
    out.push(&JsValue::from_f64(p.table.declared as f64));
    Ok(out)
}

/// Builds the `.mzidx` of an mzML of `size` bytes (read through `read(offset, length)`, decoded again for every pass) and writes it with
/// `write(offset, bytes)`. The scan table (levels, polarities as signed bytes, RT and TIC as little-endian `f64`, the JSON rows,
/// the `source` and `run` objects) comes from the Python reader. `budget_mb` bounds the peaks held in memory, `cap_mb` is the budget of the instance (0 = 192), checked before the copies of the table (`error.memoryBudget`, phase `index`); `aiuti` ({send, take, window} or undefined) gives the arrays to helper workers (`courier.rs`), same bytes. Returns the statistics as JSON;
/// errors are JSON with a key (`error.memoryBudget` when memory cannot be reserved).
#[wasm_bindgen]
#[allow(clippy::too_many_arguments)]
pub fn build_mzidx(
    size: f64,
    read: Function,
    write: Function,
    levels: &[u8],
    polarities: &[u8],
    rt: &[u8],
    tic: &[u8],
    scans_json: Vec<u8>,
    source_json: String,
    run_json: String,
    hr1: bool,
    budget_mb: u32,
    spill_put: Option<Function>,
    spill_get: Option<Function>,
    cap_mb: f64,
    aiuti: JsValue,
) -> Result<String, JsValue> {
    mzlab_core::estimate::check_index(
        &MemBudget::from_request(cap_mb),
        levels.len(),
        scans_json.len(),
        (budget_mb as usize) << 20,
    )
    .map_err(|e| error_json(&e))?;
    let table = mzidx::ScanTable {
        level: levels.to_vec(),
        polarity: polarities.iter().map(|&b| b as i8).collect(),
        rt: f64s(rt),
        tic: f64s(tic),
        scans_json,
        source_json,
        run_json,
        hr1,
        declared: 0,
    };
    // every call of `write` is an OPFS write and a read-back in the worker: contiguous writes go in blocks of 1 MiB (`accorpa`), same bytes
    let mut out = Accorpa::flussi(natives::JsOutput { write });
    // peaks that do not fit in the budget go to a scratch file (a second file of OPFS) instead of being decoded again by every round
    let mut spill = spill_put.zip(spill_get).map(|(put, get)| {
        Accorpa::new(natives::JsSpill {
            put,
            get,
            rounds: courier::JsCorriere::rounds(&aiuti),
        })
    });
    let st = mzidx::build_mzml_corriere(
        &table,
        js_blocks(read, size as u64),
        &mut out,
        (budget_mb as usize) << 20,
        spill
            .as_mut()
            .map(|s| s as &mut dyn mzlab_core::mzidx_spill::Spill),
        &mut courier::JsCorriere::new(&aiuti),
    )
    .map_err(|e| error_json(&e))?;
    out.fine().map_err(|e| error_json(&e))?;
    Ok(format!(
        "{{\"scans\":{},\"peaks\":{},\"sections\":{},\"passes\":{},\"bytes\":{},\"damaged\":{},\"damaged_traces\":{},\"rewidth\":{}}}",
        st.scans, st.peaks, st.sections, st.passes, st.bytes, st.damaged, st.damaged_traces, st.rewidth
    ))
}
