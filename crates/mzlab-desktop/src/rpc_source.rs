//! The mzML of a slot is read where the user keeps it, while its index is a file of the app: before a route reads the first, it must still be the file the second was built
//! from. A file replaced after it was opened (a synced folder, a new export over the old one) would answer with its own scans under the traces of the other.

use mzlab_core::{Error, Result};
use serde_json::Value;

use crate::engine::State;
use crate::rpc::Eng;
use crate::store::stamp;

impl State {
    /// Before the request `op`: `err.file.gone` when the picked file `fid` it reads is no longer there or is not the one the index in its slot was built
    /// from (`Index::built_from`: size, first and last 64 KB).
    /// The bytes are compared once per size and date of the file.
    pub(crate) fn same_source(&self, eng: &mut Eng, op: &str, p: &Value) -> Result<()> {
        let of = |k: &str| p[k].as_u64().map(|n| n as u32);
        let Some(slot) = of("slot") else {
            return Ok(());
        };
        if ["idxopen", "open"].contains(&op) {
            eng.sources.remove(&slot); // another file comes into the slot
            return Ok(());
        }
        let Some(fid) = of("fid") else {
            return Ok(());
        };
        if eng.nat.is_native(slot) {
            return Ok(());
        }
        let Some(r) = eng.idx.get(&slot) else {
            return Ok(());
        };
        let p = self.picked(fid)?;
        let gone = || Error::new("err.file.gone").with("name", &p.name);
        let now = stamp(&p.path).ok_or_else(gone)?;
        if eng.sources.get(&slot) == Some(&(fid, now)) {
            return Ok(());
        }
        let mut file = std::fs::File::open(&p.path).map_err(|_| gone())?;
        if !r.idx.built_from(&mut file, now.0)? {
            return Err(gone());
        }
        eng.sources.insert(slot, (fid, now));
        Ok(())
    }
}
