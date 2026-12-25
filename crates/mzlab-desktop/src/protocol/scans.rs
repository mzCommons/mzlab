//! The routes of an open file: its slot (`open`, `close`, `reset`), its traces and spectra as `f64` arrays, its bytes and the progress of its conversion or index.

use std::collections::HashMap;

use mzlab_core::Error;

use super::{decode, error, json, raw, Response};
use crate::engine::State;

fn f64_bytes(v: &[f64]) -> Vec<u8> {
    let mut out = Vec::with_capacity(v.len() * 8);
    for x in v {
        out.extend_from_slice(&x.to_le_bytes());
    }
    out
}

fn floats(r: Result<Vec<f64>, Error>) -> Response {
    raw(r.map(|v| f64_bytes(&v)))
}

/// None = the route is not one of these.
pub(super) fn route(state: &State, route: &str, q: &HashMap<&str, &str>) -> Option<Response> {
    let bad = || error(&Error::new("err.file.raw").with("detail", "bad request"));
    let u = |k: &str| q.get(k).and_then(|v| v.parse::<u32>().ok());
    let f = |k: &str| q.get(k).and_then(|v| v.parse::<f64>().ok());
    Some(match route {
        "open" => match (u("slot"), u("id")) {
            (Some(slot), Some(id)) => match state.open(slot, id) {
                Ok(s) => json(200, s),
                Err(e) => error(&e),
            },
            _ => bad(),
        },
        "close" => match u("slot") {
            Some(slot) => {
                state.close(slot);
                json(200, "{}".into())
            }
            None => bad(),
        },
        "reset" => {
            state.reset();
            json(200, "{}".into())
        }
        "tic" => match (u("slot"), u("level")) {
            (Some(slot), Some(level)) => floats(state.tic(slot, level as u8, u("px").unwrap_or(0))),
            _ => bad(),
        },
        "xic" => match (u("slot"), u("level"), f("mz"), f("tol")) {
            (Some(slot), Some(level), Some(mz), Some(tol)) => {
                floats(state.xic(slot, level as u8, mz, tol, u("px").unwrap_or(0)))
            }
            _ => bad(),
        },
        "spectra" => match (u("slot"), u("level"), u("i0"), u("i1")) {
            (Some(slot), Some(level), Some(i0), Some(i1)) => {
                floats(state.spectra(slot, level as u8, i0, i1, f("bin").unwrap_or(0.1)))
            }
            _ => bad(),
        },
        _ => return file_route(state, route, q),
    })
}

/// The file by its name or number: the progress of what is being written, its number, its bytes.
fn file_route(state: &State, route: &str, q: &HashMap<&str, &str>) -> Option<Response> {
    let bad = || error(&Error::new("err.file.raw").with("detail", "bad request"));
    let u = |k: &str| q.get(k).and_then(|v| v.parse::<u32>().ok());
    let n = |k: &str| q.get(k).and_then(|v| v.parse::<u64>().ok());
    Some(match route {
        "idxprogress" => match (q.get("name"), state.indexer()) {
            (Some(name), Ok(b)) => json(200, b.progress(&decode(name))),
            _ => json(200, "{}".into()),
        },
        "rawprogress" => match u("id").and_then(|id| state.raw_progress(id)) {
            Some((total, read, written, scans, scans_total)) => json(
                200,
                format!(
                    "{{\"total\":{total},\"read\":{read},\"written\":{written},\"scans\":{scans},\"scansTotal\":{scans_total}}}"
                ),
            ),
            None => json(200, "{}".into()),
        },
        "lookup" => match (q.get("name"), n("size")) {
            (Some(name), Some(size)) => match state.find(&decode(name), size) {
                Some(id) => json(200, format!("{{\"id\":{id}}}")),
                None => error(&Error::new("err.file.unknown").with("detail", "unknown file")),
            },
            _ => bad(),
        },
        "file" => match (u("id"), n("off"), n("len")) {
            (Some(id), Some(off), Some(len)) => raw(state.chunk(id, off, len)),
            _ => bad(),
        },
        _ => return None,
    })
}
