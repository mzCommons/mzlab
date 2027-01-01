// The methods of `Natives` (the slots read straight from the files of a maker) and of `Engine` that attach a slot to its reader (see natives.rs).
use std::rc::Rc;

use js_sys::Function;
use mzlab_core::readers_mzml;
use mzlab_core::readers_session::{attacca, stacca};
use wasm_bindgen::prelude::*;

use crate::natives::{reader, Dataset, Members, Natives, Src, SHELLS};
use crate::{error_json, Engine, JsReader};
use mzlab_core::json::Value;
use mzlab_core::mzmlhead::Mzml;
use mzlab_core::upload;

impl Natives {
    pub(crate) fn forget(&mut self, slot: u32) {
        if let Some(ds) = stacca(&mut self.sets, &mut self.slots, slot) {
            self.drop_shells(&ds);
        }
    }

    /// The cached `guscio` of a dataset that is gone.
    fn drop_shells(&mut self, ds: &str) {
        self.shells.retain(|(d, _), _| d != ds);
        self.order.retain(|(d, _)| d != ds);
    }

    pub(crate) fn clear(&mut self) {
        *self = Natives::default();
    }

    /// What the routes read for `slot`: the `guscio` and the reader of its sample when it is native, else the mzML through `read`; with its size.
    pub(crate) fn src(
        &mut self,
        slot: u32,
        read: Function,
        size: f64,
    ) -> Result<(Src<'_>, u64), JsValue> {
        let Some((ds, c)) = self.slots.get(&slot).cloned() else {
            return Ok((Src::Js(JsReader { read }), size as u64));
        };
        let key = (ds.clone(), c);
        let g = match self.shells.get(&key) {
            Some(g) => g.clone(),
            None => {
                let l = reader(self, ds.clone())?;
                let g = Rc::new(readers_mzml::guscio(l, c).map_err(|e| error_json(&e))?);
                let mut held: usize = self.shells.values().map(|g| g.len()).sum();
                while held + g.len() > SHELLS {
                    let Some(old) = self.order.pop_front() else {
                        break;
                    };
                    held -= self.shells.remove(&old).map_or(0, |g| g.len());
                }
                self.shells.insert(key.clone(), g.clone());
                self.order.push_back(key);
                g
            }
        };
        let len = g.len() as u64;
        let l = reader(self, ds.clone())?;
        Ok((Src::Nat { g, l, c }, len))
    }

    /// The head of the mzML of `slot` (`mzmlhead::Mzml`) over `src`.
    pub(crate) fn mzml(
        &mut self,
        slot: u32,
        read: Function,
        size: f64,
    ) -> Result<Mzml<Src<'_>>, JsValue> {
        let (s, len) = self.src(slot, read, size)?;
        Ok(Mzml::new(s, len))
    }
}

#[wasm_bindgen]
impl Engine {
    /// Makes `slot` sample `c` of the dataset `ds` (`names`, `sizes`, `read(member, offset, length)`): the routes that read the file besides its index
    /// (`open_index`) read it through its reader. `centroid`: the profile scans become centroids (the same value the index was built with).
    /// Refuses (`error.badIndex`) the index of the slot when it was built by an older generation of the readers (`upload::READERS_GENERATION`).
    #[allow(clippy::too_many_arguments)]
    pub fn native_attach(
        &mut self,
        slot: u32,
        ds: &str,
        names: js_sys::Array,
        sizes: &[f64],
        read: Function,
        c: u32,
        centroid: bool,
    ) -> Result<(), JsValue> {
        // an index of an older generation of the readers (another chromatogram list) is refused at every attach until the worker has built it again (`lrIndex`)
        let reader = self.idx.get(&slot).map(|r| {
            r.idx
                .source
                .get("reader")
                .and_then(Value::f64)
                .unwrap_or(0.0)
        });
        if reader.is_some_and(|g| g < f64::from(upload::READERS_GENERATION)) {
            return Err(error_json(&mzlab_core::Error::new("error.badIndex")));
        }
        if self.nat.slots.get(&slot) == Some(&(ds.to_string(), c as usize))
            && self.nat.sets.contains_key(ds)
        {
            return Ok(()); // already attached (the page opens the index of a file again for each route)
        }
        // a slot that moves to another sample of the same dataset keeps the dataset and its open reader (`lettori_sessione`)
        let left = attacca(
            &mut self.nat.sets,
            &mut self.nat.slots,
            slot,
            ds,
            c as usize,
            || {
                Ok::<_, JsValue>(Dataset {
                    members: Members::new(names, sizes, read)?,
                    centroid,
                    l: None,
                    used: 0,
                })
            },
        )?;
        if let Some(old) = left {
            self.nat.drop_shells(&old);
        }
        Ok(())
    }

    /// `method/1` of the sample of `slot` from its reader; `""` when `slot` is not native.
    pub fn native_metodo(&mut self, slot: u32) -> Result<String, JsValue> {
        let Some((ds, c)) = self.nat.slots.get(&slot).cloned() else {
            return Ok(String::new());
        };
        let l = reader(&mut self.nat, ds)?;
        l.method(c).map_err(|e| error_json(&e))
    }
}

/// The provisional TIC of sample `c` of a dataset (`names`, `sizes`, `read` as for `native_samples`), from its scan index alone: `rt[n]` then `tic[n]`
/// (`readers::tic_ms1`). The page reads it from the dropped files while they are copied, before the `.mzidx` exists.
#[wasm_bindgen]
pub fn native_early_tic(
    names: js_sys::Array,
    sizes: &[f64],
    read: Function,
    c: u32,
) -> Result<js_sys::Float64Array, JsValue> {
    let mut l = Members::new(names, sizes, read)?.open(false)?;
    let (mut rt, tic) =
        mzlab_core::readers::tic_ms1(l.index_rows(c as usize).map_err(|e| error_json(&e))?);
    rt.extend(tic);
    Ok(js_sys::Float64Array::from(&rt[..]))
}

/// One scan of sample `c` of a dataset before its index exists (`mzlab_core::early_scan::bytes`; the app's `natscan`): scan `k`, or with a negative
/// `k` the scan of the provisional TIC nearest to the time `rt` (minutes); `centroid` as the list row of the sample says.
#[wasm_bindgen]
pub fn native_early_scan(
    names: js_sys::Array,
    sizes: &[f64],
    read: Function,
    c: u32,
    centroid: bool,
    k: i32,
    rt: f64,
) -> Result<Vec<u8>, JsValue> {
    let mut l = Members::new(names, sizes, read)?.open(centroid)?;
    crate::natives_xic::one(&mut *l, c as usize, k, rt)
}
