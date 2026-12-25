//! The `mzlab://localhost/<route>?<query>` protocol: pure function of (path, query), so that the window (`main.rs`) and the tests call
//! the same code. Answers are bytes: little-endian `f64` arrays (`tic`, `xic`, `spectra`), file chunks (`chunk`) or small JSON
//! (`open`, errors `{"error_key", "params"}` with status 400). Everything else the page asks of its engine is `rpc` (POST, a JSON body with the
//! operation `op` and its parameters, see `rpc.rs`) and `lr/upload` (a file that reaches the app as bytes).
//!
//! Routes (all GET): `open?slot&id`, `close?slot`, `reset`, `tic?slot&level&px`, `xic?slot&level&mz&tol&px`,
//! `spectra?slot&level&i0&i1&bin`, `lookup?name&size` (the number of a file known by name and size),
//! `rawprogress?id` (how far an mzML being written has got), `idxprogress?name` (how far the index build of a file has got, with its provisional TIC once: `idx_progress.rs`), `file?id&off&len` (also an mzML written by `nat2mzml`), and the folder of the libraries under `lib/` (see `lib_route`), and the regulatory-lists package under `normative/` (see `normative_route`).

use std::collections::HashMap;

use mzlab_core::Error;

use crate::engine::State;

pub struct Response {
    pub status: u16,
    pub content_type: &'static str,
    pub body: Vec<u8>,
}

fn f64_bytes(v: &[f64]) -> Vec<u8> {
    let mut out = Vec::with_capacity(v.len() * 8);
    for x in v {
        out.extend_from_slice(&x.to_le_bytes());
    }
    out
}

fn json(status: u16, text: String) -> Response {
    Response {
        status,
        content_type: "application/json",
        body: text.into_bytes(),
    }
}

fn error(e: &Error) -> Response {
    json(400, e.to_json())
}

fn raw(r: Result<Vec<u8>, Error>) -> Response {
    match r {
        Ok(body) => Response {
            status: 200,
            content_type: "application/octet-stream",
            body,
        },
        Err(e) => error(&e),
    }
}

fn query(q: &str) -> HashMap<&str, &str> {
    q.split('&').filter_map(|kv| kv.split_once('=')).collect()
}

/// Percent-decoding of a query value (file names come with `encodeURIComponent`).
fn decode(v: &str) -> String {
    let b = v.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%'
            && i + 2 < b.len()
            && let Ok(h) = u8::from_str_radix(&v[i + 1..i + 3], 16)
        {
            out.push(h);
            i += 3;
            continue;
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub fn handle(state: &State, path: &str, q: &str) -> Response {
    handle_body(state, path, q, &[])
}

/// The same with the body of a POST, including raw pixels for `figure/tiff?width&height&dpi`.
pub fn handle_body(state: &State, path: &str, q: &str, body: &[u8]) -> Response {
    let q = query(q);
    let u = |k: &str| q.get(k).and_then(|v| v.parse::<u32>().ok());
    let n = |k: &str| q.get(k).and_then(|v| v.parse::<u64>().ok());
    let f = |k: &str| q.get(k).and_then(|v| v.parse::<f64>().ok());
    let bad = || error(&Error::new("err.file.raw").with("detail", "bad request"));
    let bin = |r: Result<Vec<f64>, Error>| match r {
        Ok(v) => Response {
            status: 200,
            content_type: "application/octet-stream",
            body: f64_bytes(&v),
        },
        Err(e) => error(&e),
    };
    match path.trim_start_matches('/') {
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
            (Some(slot), Some(level)) => bin(state.tic(slot, level as u8, u("px").unwrap_or(0))),
            _ => bad(),
        },
        "xic" => match (u("slot"), u("level"), f("mz"), f("tol")) {
            (Some(slot), Some(level), Some(mz), Some(tol)) => {
                bin(state.xic(slot, level as u8, mz, tol, u("px").unwrap_or(0)))
            }
            _ => bad(),
        },
        "spectra" => match (u("slot"), u("level"), u("i0"), u("i1")) {
            (Some(slot), Some(level), Some(i0), Some(i1)) => {
                bin(state.spectra(slot, level as u8, i0, i1, f("bin").unwrap_or(0.1)))
            }
            _ => bad(),
        },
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
        r if r.starts_with("idx/") => index_route(state, &r[4..], &q, body),
        "figure/tiff" => raw(figure_tiff(
            u("width").unwrap_or_default(),
            u("height").unwrap_or_default(),
            u("dpi").unwrap_or_default(),
            body,
        )),
        "rpc" => rpc_route(state, body).unwrap_or_else(bad),
        "zip" | "unzip" => zip_route(path, body),
        r if r.starts_with("flow/") => flow_route(state, &r[5..], &q, body),
        "lr/upload" => upload_route(state, &q, body).unwrap_or_else(bad),
        r if r.starts_with("lib/") => lib_route(state, &r[4..], &q, body),
        r if r.starts_with("normative/") => normative_route(state, &r[10..], &q, body),
        r if r.starts_with("insilico/") => insilico_route(state, &r[9..]),
        _ => json(404, "{}".into()),
    }
}

/// The routes of Flow that carry bytes: `rpc` reads its whole body as JSON, so each of these takes the bytes as the body of the POST and its
/// parameters in the query (the pages of the app: flow-button-package.js, flow-reports-desktop.js, flow-report-follow.js).
fn flow_route(state: &State, route: &str, q: &HashMap<&str, &str>, body: &[u8]) -> Response {
    match route {
        "library-rows" => {
            let step = decode(q.get("step").unwrap_or(&""));
            raw(state.library_rows(&step, body).map(String::into_bytes))
        }
        // the package of a run and the search of a saved one with a new library: the same two routes of `rpc`, with the packed files as the body of the POST,
        // because `rpc` reads its whole body as JSON and these carry bytes (the page of the app: flow-button-package.js)
        "package" => raw(mzlab_ops::flowpkg::native(
            &decode(q.get("op").unwrap_or(&"")),
            &decode(q.get("params").unwrap_or(&"{}")),
            body,
        )),
        // the inclusion list of one reviewed action of the follow-up report: the payload of the report is the body, `id` names the action (the page of the app: flow-report-follow.js)
        "report-inclusion" => raw(String::from_utf8(body.to_vec())
            .map_err(|_| mzlab_core::Error::new("err.flow.json"))
            .and_then(|report| {
                mzlab_feat::flow_reports::inclusion(&report, &decode(q.get("id").unwrap_or(&"")))
            })
            .map(String::into_bytes)),
        // the reports of a run: `rpc` reads its whole body as JSON, and the body here is the report input itself, so `op` (run, progress, cancel, map) and
        // `run` travel in the query (the page of the app: flow-reports-desktop.js)
        "reports" => {
            let mut p = serde_json::Map::new();
            if let Some(op) = q.get("op") {
                p.insert("op".into(), serde_json::Value::String(decode(op)));
            }
            if let Some(run) = q.get("run").and_then(|r| r.parse::<u64>().ok()) {
                p.insert("run".into(), serde_json::Value::from(run));
            }
            match state.rpc("flow/reports", &serde_json::Value::Object(p), body) {
                Ok(crate::rpc::Answer::Text(t)) => raw(Ok(t.into_bytes())),
                Ok(crate::rpc::Answer::Bytes(b)) => raw(Ok(b)),
                Err(e) => error(&e),
            }
        }
        // the packed tables of another program: `op=report` (flow-import/1) or `op=folder`, the run folder that `flow/package?op=save` takes
        "import" => raw(mzlab_feat::import::flow::route(
            &decode(q.get("op").unwrap_or(&"")),
            &decode(q.get("polarity").unwrap_or(&"")),
            body,
        )),
        // the methods sheets of a run (flow-button-methods.js): the packed `report.json` and `samples.json`, as `op=sheet` (the workbook) or `op=tables` (JSON)
        "methods" => raw(crate::flow_methods::sheets(
            &decode(q.get("op").unwrap_or(&"")),
            body,
        )),
        "library-revision" => {
            raw(mzlab_feat::flow_reports::search::revise_packed(body).map(String::into_bytes))
        }
        "library-needs" => {
            raw(mzlab_feat::flow_reports::search::needs_packed(body).map(String::into_bytes))
        }
        _ => json(404, "{}".into()),
    }
}

/// Set by `normative/cancel`, cleared when an install starts.
static NORM_CANCEL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Set by `insilico/cancel`, cleared when an install starts.
static INSILICO_CANCEL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The in-silico candidate package in the folder of the libraries (`insilico.rs`): `insilico/status`, `insilico/install` (from the site), `insilico/check` (none|current|update),
/// `insilico/cancel`.
fn insilico_route(state: &State, route: &str) -> Response {
    use crate::insilico as ins;
    use std::sync::atomic::Ordering;
    let lib = &state.libs;
    let fail = |e: crate::normative::NormError| json(400, e.to_json());
    let status = |s: ins::Status| json(200, serde_json::to_string(&s).unwrap_or_default());
    match route {
        "status" => status(ins::status(lib)),
        "install" => {
            INSILICO_CANCEL.store(false, Ordering::Relaxed);
            match ins::install(
                lib,
                &crate::update::Http::new(),
                &INSILICO_CANCEL,
                &mut |_, _| {},
            ) {
                Ok(s) => status(s),
                Err(e) => fail(e),
            }
        }
        "check" => match ins::check(lib, &crate::update::Http::new()) {
            Ok(c) => json(200, serde_json::json!({ "state": c }).to_string()),
            Err(e) => fail(e),
        },
        "cancel" => {
            INSILICO_CANCEL.store(true, Ordering::Relaxed);
            json(200, "{}".into())
        }
        _ => json(404, "{}".into()),
    }
}

/// The regulatory-lists package in the folder of the libraries: `normative/status`, `normative/catalog` (the installed `catalogo.json`), `normative/listings` (the `listings` JSON),
/// `normative/install` (from the site), `normative/check` (none|current|update), `normative/cancel`, `normative/import?path` (a `.mzsus` or a package folder),
/// `normative/import-official?reader&file&date` (POST, the CSV as body: the private `.mzsus` of the user's own official file) and `normative/imported` (the lists imported so far).
fn normative_route(state: &State, route: &str, q: &HashMap<&str, &str>, body: &[u8]) -> Response {
    use crate::normative as nm;
    use std::sync::atomic::Ordering;
    let lib = &state.libs;
    let fail = |e: nm::NormError| json(400, e.to_json());
    let status = |s: nm::Status| json(200, serde_json::to_string(&s).unwrap_or_default());
    match route {
        "status" => status(nm::status(lib)),
        "catalog" => match nm::catalog_text(lib) {
            Ok(t) => json(200, t),
            Err(e) => fail(e),
        },
        "listings" => match nm::listings_json(lib) {
            Ok(t) => json(200, t),
            Err(e) => fail(e),
        },
        "install" => {
            NORM_CANCEL.store(false, Ordering::Relaxed);
            match nm::install(
                lib,
                &crate::update::Http::new(),
                &NORM_CANCEL,
                &mut |_, _| {},
            ) {
                Ok(s) => status(s),
                Err(e) => fail(e),
            }
        }
        "check" => match nm::check(lib, &crate::update::Http::new()) {
            Ok(c) => json(200, serde_json::json!({ "state": c }).to_string()),
            Err(e) => fail(e),
        },
        "cancel" => {
            NORM_CANCEL.store(true, Ordering::Relaxed);
            json(200, "{}".into())
        }
        "imported" => json(200, nm::imported(lib)),
        "import-official" => match (q.get("reader"), q.get("file"), q.get("date")) {
            (Some(r), Some(f), Some(d)) => {
                match nm::import_official(
                    lib,
                    &crate::update::Http::new(),
                    (&decode(r), &decode(f), &decode(d)),
                    body,
                ) {
                    Ok(t) => json(200, t),
                    Err(e) => fail(e),
                }
            }
            _ => error(&Error::new("lib.err.io").with("detail", "bad request")),
        },
        "import" => match q.get("path") {
            Some(p) => match nm::import(lib, std::path::Path::new(&decode(p))) {
                Ok(s) => status(s),
                Err(e) => fail(e),
            },
            None => error(&Error::new("lib.err.io").with("detail", "bad request")),
        },
        _ => json(404, "{}".into()),
    }
}

/// The routes of the folder of the libraries: `lib/dir`, `lib/list?sub`, `lib/stat?name`, `lib/read?name&off&len`, `lib/put?name&off&total` (POST),
/// `lib/remove?name`, `lib/rename?from&to`. Names are relative to the folder (`libraries.rs` refuses anything else).
fn lib_route(state: &State, route: &str, q: &HashMap<&str, &str>, body: &[u8]) -> Response {
    let name = q.get("name").map(|v| decode(v));
    let n = |k: &str| q.get(k).and_then(|v| v.parse::<u64>().ok());
    let bad = || error(&Error::new("lib.err.io").with("detail", "bad request"));
    let ok = |r: crate::libraries::Result<()>| match r {
        Ok(()) => json(200, "{}".into()),
        Err(e) => error(&e),
    };
    let lib = &state.libs;
    match route {
        "dir" => json(
            200,
            serde_json::json!({ "dir": lib.root().to_string_lossy() }).to_string(),
        ),
        "list" => match lib.list(&q.get("sub").map(|v| decode(v)).unwrap_or_default()) {
            Ok(files) => json(200, serde_json::json!({ "files": files }).to_string()),
            Err(e) => error(&e),
        },
        "stat" => match name.as_deref().map(|r| lib.stat(r)) {
            Some(Ok(e)) => json(200, serde_json::to_string(&e).unwrap_or_default()),
            Some(Err(e)) => error(&e),
            None => bad(),
        },
        "read" => match (name.as_deref(), n("off"), n("len")) {
            (Some(r), Some(off), Some(len)) => match lib.read(r, off, len) {
                Ok(body) => Response {
                    status: 200,
                    content_type: "application/octet-stream",
                    body,
                },
                Err(e) => error(&e),
            },
            _ => bad(),
        },
        "put" => match (name.as_deref(), n("off"), n("total")) {
            (Some(r), Some(off), Some(total)) => ok(lib.put(r, off, total, body).map(|_| ())),
            _ => bad(),
        },
        "remove" => match name.as_deref() {
            Some(r) => ok(lib.remove(r)),
            None => bad(),
        },
        "rename" => match (q.get("from"), q.get("to")) {
            (Some(a), Some(b)) => ok(lib.rename(&decode(a), &decode(b))),
            _ => bad(),
        },
        _ => json(404, "{}".into()),
    }
}

/// Frozen preview, straight-alpha RGBA8. Borrow the request instead of copying a second raster.
fn figure_tiff(width: u32, height: u32, dpi: u32, pixels: &[u8]) -> mzlab_core::Result<Vec<u8>> {
    use mzlab_core::figure_tiff::{Layout, TiffError};

    let invalid = |reason: &str| Error::new("err.export.invalid").with("reason", reason);
    let layout = Layout::new(width, height, dpi).map_err(|e| match e {
        TiffError::Resolution => invalid("resolution"),
        TiffError::StripLimit => invalid("strip_limit"),
        _ => invalid("dimensions"),
    })?;
    let layout = layout
        .for_pixels(pixels)
        .map_err(|_| invalid("pixel_length"))?;
    let mut bytes = mzlab_core::budget::try_vec(layout.file_bytes())?;
    layout
        .write(pixels, &mut bytes)
        .map_err(|_| Error::new("error.io"))?;
    Ok(bytes)
}

/// `rpc`: one operation of the page's engine (`rpc.rs`); None = the body is not a request.
/// `zip` / `unzip`: the bytes of «Export my data» and «Import my data» (`rpc_peaks::zip`); a failure is the text the engine export throws.
fn zip_route(path: &str, body: &[u8]) -> Response {
    match crate::rpc_peaks::zip(path.trim_start_matches('/'), body) {
        Ok(b) => Response {
            status: 200,
            content_type: "application/octet-stream",
            body: b,
        },
        Err(e) => Response {
            status: 500,
            content_type: "text/plain; charset=utf-8",
            body: e.into_bytes(),
        },
    }
}

/// The indexes the app keeps: built, read, measured and removed by name.
fn index_route(state: &State, route: &str, q: &HashMap<&str, &str>, body: &[u8]) -> Response {
    let n = |k: &str| q.get(k).and_then(|v| v.parse::<u64>().ok());
    let id = q.get("id").and_then(|v| v.parse::<u32>().ok());
    let bad = || error(&Error::new("err.file.raw").with("detail", "bad request"));
    match route {
        "build" => match (id, q.get("name")) {
            (Some(id), Some(name)) => match state.build_index(id, &decode(name), body) {
                Ok(s) => json(200, s),
                Err(e) => error(&e),
            },
            _ => bad(),
        },
        "read" => match (q.get("name"), n("off"), n("len")) {
            (Some(name), Some(off), Some(len)) => raw(state
                .indexer()
                .and_then(|b| b.read(&decode(name), off, len))),
            _ => bad(),
        },
        "stat" => match q.get("name") {
            Some(name) => match state.indexer().ok().and_then(|b| b.size(&decode(name))) {
                Some(size) => json(200, format!("{{\"size\":{size}}}")),
                None => json(404, "{}".into()),
            },
            None => bad(),
        },
        "remove" => match q.get("name") {
            Some(name) => {
                if let Ok(b) = state.indexer() {
                    b.remove(&decode(name));
                }
                json(200, "{}".into())
            }
            None => bad(),
        },
        _ => json(404, "{}".into()),
    }
}

fn rpc_route(state: &State, body: &[u8]) -> Option<Response> {
    let v: serde_json::Value = serde_json::from_slice(body).ok()?;
    Some(match state.rpc(v["op"].as_str()?, &v, body) {
        Ok(crate::rpc::Answer::Text(t)) => Response {
            status: 200,
            content_type: "text/plain; charset=utf-8",
            body: t.into_bytes(),
        },
        Ok(crate::rpc::Answer::Bytes(b)) => Response {
            status: 200,
            content_type: "application/octet-stream",
            body: b,
        },
        Err(e) => error(&e),
    })
}

/// `lr/upload?name&off&total[&mtime]`: a piece of a file that reaches the app as bytes; the answer holds the number of the file once the last piece is in.
fn upload_route(state: &State, q: &HashMap<&str, &str>, body: &[u8]) -> Option<Response> {
    let (name, off, total) = (
        q.get("name")?,
        q.get("off")?.parse().ok()?,
        q.get("total")?.parse().ok()?,
    );
    let mtime = q.get("mtime").and_then(|t| t.parse().ok());
    Some(
        match state.upload_chunk(&decode(name), off, total, mtime, body) {
            Ok(Some(id)) => json(200, format!("{{\"id\":{id}}}")),
            Ok(None) => json(200, "{}".into()),
            Err(e) => error(&e),
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A parameter with quotes, a backslash, a newline, a control character and non-ASCII text must still reach the page as valid JSON.
    #[test]
    fn error_body_is_valid_json_for_awkward_params() {
        let text = "a\"b\\c\nd\u{1}e\u{200b}é";
        let r = error(&Error::new("err.file.raw").with("detail", text));
        assert_eq!(r.status, 400);
        let v: serde_json::Value = serde_json::from_slice(&r.body).expect("valid JSON");
        assert_eq!(v["error_key"], "err.file.raw");
        assert_eq!(v["params"]["detail"], text);
    }
}
