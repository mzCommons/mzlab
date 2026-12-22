//! The ops `lr_functions` and `lr_functions_set`: how each function of a Waters file is read (lock mass or MS2) and the user's correction of it, written in the index of
//! the app with `mzlab_core::functions` as the site and `mzlab-cli --function` do (parity test: `tests/parity_functions.rs`, `docs/agenti/functions.md`).

use mzlab_core::functions::{self, Correction};
use mzlab_core::idxread::Index;
use mzlab_core::{Error, Result};
use serde_json::Value;
use std::path::Path;

use crate::engine::State;
use crate::rpc::{io_error, text, Answer, LR_BASE};

/// Writes `want` in the index at `path` through a copy that takes its place: a reader that still maps the old file keeps it whole.
fn correct(path: &Path, want: &[Correction]) -> Result<()> {
    let part = path.with_extension("mzidx.functions.part");
    let made = (|| {
        std::fs::copy(path, &part).map_err(|e| io_error(&e))?;
        let mut f = std::fs::File::options()
            .read(true)
            .write(true)
            .open(&part)
            .map_err(|e| io_error(&e))?;
        let size = f.metadata().map_err(|e| io_error(&e))?.len();
        let new = functions::apply(&mut f, size, want)?;
        f.set_len(new).map_err(|e| io_error(&e))?;
        drop(f);
        std::fs::rename(&part, path).map_err(|e| io_error(&e))
    })();
    if made.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    made
}

fn open(path: &Path) -> Result<Index<std::fs::File>> {
    let f = std::fs::File::open(path).map_err(|e| io_error(&e))?;
    let size = f.metadata().map_err(|e| io_error(&e))?.len();
    Index::open(f, size)
}

impl State {
    /// `lr_functions {name}`: the `functions/1` text of the index of a file.
    pub(crate) fn op_functions(&self, p: &Value) -> Result<Answer> {
        let ix = open(&self.indexer()?.path(p["name"].as_str().unwrap_or(""))?)?;
        text(functions::list_json(&functions::list(&ix.scans, &ix.run)))
    }

    /// `lr_functions_set {name, set}`: `set` (`2=ms2`, empty: the automatic reading) becomes the correction of the index of the file and of its index as centroids.
    /// The slots of the session are closed: the page opens them again, as after a new session.
    pub(crate) fn op_functions_set(&self, p: &Value) -> Result<Answer> {
        let name = p["name"].as_str().unwrap_or("");
        let want = functions::for_file(&functions::parse(p["set"].as_str().unwrap_or(""))?, name);
        let indexer = self.indexer()?;
        let mut eng = self.eng.lock().unwrap_or_else(|e| e.into_inner());
        Self::drop_slot(&mut eng, name);
        eng.idx.retain(|k, _| *k >= LR_BASE);
        eng.nat.forget_below(LR_BASE);
        correct(&indexer.path(name)?, &want)?;
        let cen = indexer.path(&format!("{name}.cen"))?;
        if cen.exists() {
            correct(&cen, &want)?;
        }
        drop(eng);
        self.op_functions(p)
    }

    /// The correction of the index of `name` in its index as centroids, just built.
    pub(crate) fn carry_functions(&self, name: &str) -> Result<()> {
        let indexer = self.indexer()?;
        let path = indexer.path(name)?;
        if !path.exists() {
            return Ok(());
        }
        let want = functions::corrections(&open(&path)?.run);
        if want.is_empty() {
            return Ok(());
        }
        correct(&indexer.path(&format!("{name}.cen"))?, &want)
    }
}
