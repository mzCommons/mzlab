//! The alignment with its gap filling over several workers of the page (`mzlab_feat::slabs::split`): `align_series_begin` in the worker that aligns,
//! `align_fill_cells` for each file in any worker, `AlignHeld::finish` in the first. The bytes of `align_series_to`.

use js_sys::{Array, Function, Uint8Array};
use mzlab_core::budget::MemBudget;
#[cfg(target_family = "wasm")]
use mzlab_core::idxread::Index;
use mzlab_feat::slabs::split::fill_cells;
use mzlab_ops::run::feat::run::split::{align_begin, Held};
use wasm_bindgen::prelude::*;

use super::{series_recipe, WithWeak};
#[cfg(target_family = "wasm")]
use crate::blocks_of;
use crate::{js_err, open_one, progress_js, spill_js, to_sink, JsStored};

/// An alignment waiting for the cells of its files.
#[wasm_bindgen]
pub struct AlignHeld {
    held: Option<Held>,
    src: WithWeak,
}

/// `align_series_to` up to its gap filling: `undefined` when the table needs none and is already written to `write`.
#[wasm_bindgen]
#[allow(clippy::too_many_arguments)]
pub fn align_series_begin(
    files: Array,
    read: Function,
    sizes: Vec<f64>,
    recipe: &str,
    write: Function,
    budget_mb: f64,
    spill: Option<js_sys::Object>,
    weak: Option<Array>,
    progress: Option<Function>,
) -> std::result::Result<Option<AlignHeld>, JsValue> {
    let mut spill = spill_js::of(spill.as_ref())?;
    let (r, facts) = series_recipe(&read, &sizes, recipe).map_err(js_err)?;
    let budget = MemBudget::from_request(budget_mb);
    let mut src = WithWeak {
        files: JsStored { files },
        weak,
    };
    let open = |k| open_one(&read, k, sizes[k]);
    let mut tell = progress_js::calling(progress);
    let mut pace = mzlab_core::pace::Pace::new(&mut tell);
    // as `series_into`
    #[cfg(target_family = "wasm")]
    let lean = |k: usize| Index::open_lean(blocks_of(&read, k, sizes[k], 1), sizes[k] as u64);
    #[cfg(target_family = "wasm")]
    let fill: Option<&mzlab_feat::series::FillOpen<_>> = Some(&lean);
    #[cfg(not(target_family = "wasm"))]
    let fill = None;
    let mut held = None;
    to_sink(write, |sink| {
        held = align_begin(
            &mut src,
            &budget,
            &r,
            facts,
            open,
            sink,
            spill_js::borrow(&mut spill),
            fill,
            &mut |d, t| pace.at(d, t),
        )?;
        Ok(())
    })?;
    Ok(held.map(|held| AlignHeld {
        held: Some(held),
        src,
    }))
}

#[wasm_bindgen]
impl AlignHeld {
    /// What `align_fill_cells` needs, the same for every file.
    pub fn context(&self) -> Vec<u8> {
        self.held.as_ref().map_or_else(Vec::new, Held::context)
    }

    /// Applies the cells (`cells[k]` = `align_fill_cells` of file `k`) and writes the `.mzfeat` to `write(offset, bytes)`: `{"bytes", "sha256"}`.
    pub fn finish(
        &mut self,
        cells: Array,
        write: Function,
    ) -> std::result::Result<String, JsValue> {
        let held = self
            .held
            .take()
            .ok_or_else(|| JsValue::from_str("error.badIndex"))?;
        let cells: Vec<Vec<u8>> = cells.iter().map(|c| Uint8Array::new(&c).to_vec()).collect();
        to_sink(write, |sink| held.finish(&mut self.src, &cells, sink))
    }
}

/// The cells file `k` of the series fills; `read(0, offset, length)` reads its index of `size` bytes.
#[wasm_bindgen]
pub fn align_fill_cells(
    context: &[u8],
    k: usize,
    read: Function,
    size: f64,
) -> std::result::Result<Vec<u8>, JsValue> {
    #[cfg(target_family = "wasm")]
    let index = Index::open_lean(blocks_of(&read, 0, size, 1), size as u64);
    #[cfg(not(target_family = "wasm"))]
    let index = open_one(&read, 0, size);
    index
        .and_then(|mut ix| fill_cells(context, k, &mut ix))
        .map_err(js_err)
}
