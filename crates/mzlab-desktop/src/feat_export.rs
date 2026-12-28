//! `feat/table` `export` in the app: the table file (`core::table_file_to`, the writer of the site's `.wasm` `export_table` sink and of the flow exports) goes in its
//! 64 KiB pieces to a temporary file, hashed on the way, so no whole file is ever one `String`. The answer is `{"bytes","sha256","part"}`; the page reads the file
//! by ranges (`export_bytes`: `part`, `off`, `len`) and drops it (`export_drop`). A few parts are kept at most; the oldest goes first, and all go with the state.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};

use mzlab_core::json::Out;
use mzlab_core::{Error, Result};
use mzlab_feat::store::Slice;
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::rpc::{text, Answer};

/// Files the page has not dropped yet: two buttons may run at once, a page closed in the middle leaves one behind.
const KEEP: usize = 4;
/// The largest range one `export_bytes` answers.
const MAX_RANGE: u64 = 32 << 20;

/// The temporary files of the exports, by number; removed when replaced, dropped or when the state goes.
#[derive(Default)]
pub struct Parts {
    files: BTreeMap<u64, File>,
    next: u64,
}

impl Parts {
    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.files.len()
    }

    #[cfg(test)]
    pub(crate) fn is_empty(&self) -> bool {
        self.files.is_empty()
    }

    /// The file `kind` of `table` under the view `spec`, written in pieces; answers its number, size and SHA-256. A failed write is `error.io` and leaves no file.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn write(
        &mut self,
        table: &[u8],
        samples: &str,
        spec: &str,
        table_sha: &str,
        pol: i32,
        kind: &str,
    ) -> Result<Answer> {
        let io = |e: std::io::Error| Error::new("error.io").with("detail", e.to_string());
        self.next += 1;
        let id = self.next;
        // Part numbers are local to a state. A private handle keeps concurrent exports
        // separate and closes the temporary file on failure, eviction or drop.
        let mut file = tempfile::tempfile().map_err(io)?;
        let mut f = std::io::BufWriter::new(&mut file);
        let (mut h, mut n, mut failed) = (Sha256::new(), 0u64, None);
        let made = mzlab_ops::run::table::core::table_file_to(
            &mut Slice(table),
            table.len() as u64,
            samples,
            spec,
            table_sha,
            pol,
            kind,
            &mut |p| {
                if failed.is_none() {
                    failed = f.write_all(p.as_bytes()).err();
                    h.update(p.as_bytes());
                    n += p.len() as u64;
                }
            },
        );
        let flushed = f.flush();
        drop(f);
        let fail = made.err().or(failed.map(io)).or(flushed.err().map(io));
        if let Some(e) = fail {
            return Err(e);
        }
        self.files.insert(id, file);
        while self.files.len() > KEEP {
            self.files.pop_first();
        }
        let sha: String = h.finalize().iter().map(|x| format!("{x:02x}")).collect();
        let mut o = Out::default();
        o.raw("{\"bytes\":")
            .int(n as i64)
            .raw(",\"sha256\":")
            .str(&sha)
            .raw(",\"part\":")
            .int(id as i64)
            .raw("}");
        text(o.0)
    }

    /// `export_bytes` (`part`, `off`, `len`: at most 32 MiB) and `export_drop` (`part`). A part the app does not hold is `error.featState`.
    pub(crate) fn op(&mut self, kind: &str, p: &Value) -> Result<Answer> {
        let id = p["part"].as_u64().unwrap_or(0);
        if kind == "export_drop" {
            self.files.remove(&id);
            return text("{}");
        }
        let f = self
            .files
            .get_mut(&id)
            .ok_or_else(|| Error::new("error.featState"))?;
        let io = |e: std::io::Error| Error::new("error.io").with("detail", e.to_string());
        let size = f.metadata().map_err(io)?.len();
        let off = p["off"].as_u64().unwrap_or(0).min(size);
        let len = p["len"]
            .as_u64()
            .unwrap_or(0)
            .min(MAX_RANGE)
            .min(size - off);
        f.seek(SeekFrom::Start(off)).map_err(io)?;
        let mut b = vec![0u8; len as usize];
        f.read_exact(&mut b).map_err(io)?;
        Ok(Answer::Bytes(b))
    }
}

#[cfg(test)]
#[path = "feat_export_tests.rs"]
mod tests;
