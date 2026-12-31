//! «mzPeak» and «MGF» of the download menus and of the menu of a file (`mzpeak {name, title, mzml?, fmt?, pid}`): the file of `mzlab-cli file mzpeak` or `file mgf`, written to the temporary folder and
//! registered like a picked file, as the mzML of `rpc_nat.rs` is; the page saves it with `save_mzml`.
use std::sync::atomic::Ordering;
use std::sync::Arc;

use mzlab_core::error::{Error, Result};
use serde_json::{json, Value};

use crate::engine::{Picked, Progress, State};
use crate::rpc::{io_error, text, Answer};

impl State {
    /// `mzml` is the number of an mzML already written for the sample (`nat2mzml`); without it the mzML is the registered file `name`. The archive calls it `title`.
    /// Answers `{"id", "size"}`; `rawprogress` of `pid` counts the percent as scans of 100.
    pub(crate) fn write_mzpeak(&self, p: &Value) -> Result<Answer> {
        let name = p["name"].as_str().unwrap_or("");
        let title = p["title"].as_str().unwrap_or(name);
        let pid = p["pid"].as_u64().unwrap_or(0) as u32;
        let gone = || Error::new("err.session.fileNotFound").with("name", name);
        let path = match p["mzml"].as_u64() {
            Some(id) => {
                let g = self.lock_inner();
                g.picked.get(&(id as u32)).map(|f| f.path.clone())
            }
            None => {
                let mut store = self.store.lock().unwrap_or_else(|e| e.into_inner());
                store
                    .get(name)
                    .filter(|e| e.nat.is_none())
                    .map(|e| e.path.clone())
            }
        };
        let progress = Arc::new(Progress::default());
        progress.scans_total.store(100, Ordering::Relaxed);
        self.lock_inner().progress.insert(pid, progress.clone());
        let mut src = std::fs::File::open(path.ok_or_else(gone)?).map_err(|e| io_error(&e))?;
        let size = src.metadata().map_err(|e| io_error(&e))?.len();
        let mgf = p["fmt"].as_str() == Some("mgf");
        let ext = if mgf { "mgf" } else { "mzpeak" };
        let tmp = std::env::temp_dir().join(format!("mzlab-{}-p{}.{ext}", std::process::id(), pid));
        let mut out = std::io::BufWriter::with_capacity(
            1 << 20,
            std::fs::File::create(&tmp).map_err(|e| io_error(&e))?,
        );
        let guard = crate::temp_mzml::TempMzml::new(&tmp);
        let mut step = |part: f64| {
            progress
                .scans
                .store((part * 100.0) as u64, Ordering::Relaxed)
        };
        let bytes = if mgf {
            mzlab_lettori::mgf_write::write(&mut src, size, &mut out, &mut step)?.bytes
        } else {
            mzlab_lettori::mzpeak_write::write(&mut src, size, title, &mut out, &mut step)?.bytes
        };
        std::io::Write::flush(&mut out).map_err(|e| io_error(&e))?;
        let mut g = self.lock_inner();
        g.next_id += 1;
        let (id, size) = (g.next_id, bytes);
        g.picked.insert(
            id,
            Picked {
                path: tmp.clone(),
                name: title.to_string(),
                size,
            },
        );
        g.temps.push(tmp);
        guard.keep();
        text(json!({ "id": id, "size": size }).to_string())
    }
}
