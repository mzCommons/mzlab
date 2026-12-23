//! The mzTab-M of a Flow plan with the library hits and the levels of the plan (`export.mztab` with its ports `annot` and `candidates`). The same file without
//! them is `export_table_auto` of the `table` `.wasm`, which every table loads: this rare part stays out of it.
use js_sys::{Function, Uint8Array};
use mzlab_core::budget::WriteAt;
use mzlab_core::error::{Error, Result};
use mzlab_core::idxread::{Index, ReadAt};
use mzlab_feat::export_mztab_evidence::Files;
use mzlab_feat::flow_export_annot::unpack;
use mzlab_feat::store::Slice;
use mzlab_ops::run::table::{core, mztab::mztab_file_to, pol, sink};
use wasm_bindgen::prelude::*;

/// Bytes of file `k` held by JavaScript: `read(k, offset, length) -> Uint8Array`.
struct JsReader(Function, u32);

impl ReadAt for JsReader {
    fn read_at(&mut self, off: u64, buf: &mut [u8]) -> Result<()> {
        let (off, len) = ((off as f64).into(), (buf.len() as f64).into());
        let v = self.0.call3(&JsValue::NULL, &self.1.into(), &off, &len);
        let v = v.ok().and_then(|v| v.dyn_into::<Uint8Array>().ok());
        let v = v.ok_or_else(|| Error::new("error.io"))?;
        if v.length() as usize != buf.len() {
            return Err(Error::new("error.badIndex"));
        }
        v.copy_to(buf);
        Ok(())
    }
}

/// An output file held by JavaScript: `write(offset, Uint8Array)`.
struct JsSink(Function);

impl WriteAt for JsSink {
    fn write_at(&mut self, off: u64, data: &[u8]) -> Result<()> {
        let (off, data) = ((off as f64).into(), Uint8Array::from(data));
        let r = self.0.call2(&JsValue::NULL, &off, &data);
        r.map(|_| ()).map_err(|_| Error::new("error.io"))
    }
}

fn js_err(e: Error) -> JsValue {
    JsValue::from_str(&e.to_json())
}

/// The arguments and the answer of `export_table_auto` (`kind` is `mztab` or `mztab_state`), and the files of the two ports as `manifest` and `blob`
/// (`flow_export_annot::unpack`).
#[wasm_bindgen]
#[allow(clippy::too_many_arguments)]
pub fn export_mztab_evidence(
    table: &[u8],
    samples_json: &str,
    table_sha256: &str,
    kind: &str,
    view_json: &str,
    index_read: Function,
    index_sizes: Vec<f64>,
    manifest: &str,
    blob: &[u8],
    write: Function,
) -> std::result::Result<String, JsValue> {
    let mut spec = String::new();
    if !view_json.trim().is_empty() {
        let (sha, of_view) = core::view_origin(view_json).map_err(js_err)?;
        if sha != table_sha256 {
            return Err(js_err(Error::new("err.flow.export.view")));
        }
        spec = of_view;
    }
    let open = |(k, size): (usize, &f64)| {
        Index::open(JsReader(index_read.clone(), k as u32), *size as u64).ok()
    };
    let indexes: Vec<_> = index_sizes.iter().enumerate().filter_map(open).collect();
    let size = table.len() as u64;
    let pol = pol::of_table(&mut Slice(table), size, &indexes).map_err(js_err)?;
    let packed = unpack(manifest, blob).map_err(js_err)?;
    let of = |port: &str| -> Vec<&[u8]> {
        let mine = packed.iter().filter(|f| f.0 == port);
        mine.map(|f| f.2).collect()
    };
    let hits = of("candidates");
    let files = Files {
        annot: of("annot").first().copied(),
        candidates: &hits,
    };
    let r = &mut Slice(table);
    sink::write_to_sink(&mut JsSink(write), |emit| {
        mztab_file_to(
            r,
            size,
            samples_json,
            &spec,
            table_sha256,
            pol,
            kind,
            &files,
            emit,
        )
    })
    .map_err(js_err)
}
