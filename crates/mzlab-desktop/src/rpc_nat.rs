//! The operations of `rpc` about the samples of a maker's file read as they are (`natives.rs`): the samples of a dataset the page describes (`natsamples`) and
//! the samples already registered from the same members (`natsame`), «Download .mzML» (`nat2mzml`: the mzML of one sample written on request to the temporary folder, registered like a picked file; progress by `rawprogress`)
//! and one series of the instrument log of a `.raw` (`natregistro`, the same text as the readers module of the site).

use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::Arc;

use mzlab_core::{readers_mzml, Error, Result};
use serde_json::{json, Value};

use crate::engine::{CountWrite, Picked, Progress, State};
use crate::natives;
use crate::rpc::{io_error, text, Answer, Eng};

/// `natlabels {members: [{file, id, sample}]}` (the column labels, `readers::label`, the twin of `sample_labels`) / `natdefault {ids, sizes, empty?, budget_mb?}`: the answers the page's sample chooser asks of the engine (`readers::selection`, the twins of the
/// site worker's ops; the same bytes as `sample_default` and `mzlab-cli sample select --default`). The budget is the engine's own on each side (the site worker's `BUDGET_MB`, the app's `ram::native_budget_mb`), as the page has no number for it; `budget_mb` overrides it.
pub(crate) fn nat_choose(op: &str, p: &Value) -> Result<Answer> {
    use mzlab_core::readers::selection;
    if op == "natlabels" {
        let body = format!("{{\"members\":{}}}", p["members"]);
        return text(mzlab_core::readers::label::labels_json(&body)?);
    }
    let nums = |k: &str| -> Vec<f64> {
        p[k].as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_f64)
            .collect()
    };
    let ids: Vec<u32> = nums("ids").iter().map(|x| *x as u32).collect();
    let sizes: Vec<u64> = nums("sizes").iter().map(|x| x.max(0.0) as u64).collect();
    let empty: Vec<u32> = nums("empty").iter().map(|x| *x as u32).collect();
    text(selection::suggest_json(
        &ids,
        &sizes,
        &empty,
        selection::budget_bytes(
            p["budget_mb"]
                .as_f64()
                .unwrap_or_else(crate::ram::native_budget_mb),
        ),
    ))
}

impl State {
    /// Closes the slot the file `name` is open in (its index and its reader): the file changed or was replaced.
    pub(crate) fn drop_slot(eng: &mut Eng, name: &str) {
        crate::natives::warm::WARM.release(); // the reader a build kept for the entry may be of this file
        if let Some(slot) = eng.lr_slot.get(name).copied() {
            eng.idx.remove(&slot);
            eng.nat.forget(slot);
        }
    }

    /// `natsamples {members: [{name, fid}], listing?}`: the `samples_list/1` JSON of the dataset the members make (`listing`: from the index alone, the data file is not read).
    pub(crate) fn nat_samples(&self, p: &Value) -> Result<Answer> {
        let mut members: Vec<(String, PathBuf)> = Vec::new();
        for m in p["members"].as_array().map_or(&[][..], |a| a.as_slice()) {
            members.push((
                m["name"].as_str().unwrap_or("").to_string(),
                self.picked(m["fid"].as_u64().unwrap_or(0) as u32)?.path,
            ));
        }
        if members.is_empty() {
            return Err(Error::new("err.file.notAccepted").with("name", ""));
        }
        text(natives::samples(
            &members,
            p["listing"].as_bool().unwrap_or(false),
        )?)
    }

    /// `natsame {members: [{name, fid}], names}`: `{"names"}`, those of `names` that are samples of these very members (same names and paths, unchanged since
    /// they were registered) with their index kept: the same dataset given again, which the page does not list twice (the twin of `natsame` of the site worker).
    pub(crate) fn nat_same(&self, p: &Value) -> Result<Answer> {
        let mut members: Vec<(String, PathBuf)> = Vec::new();
        for m in p["members"].as_array().map_or(&[][..], |a| a.as_slice()) {
            members.push((
                m["name"].as_str().unwrap_or("").to_string(),
                self.picked(m["fid"].as_u64().unwrap_or(0) as u32)?.path,
            ));
        }
        let idx = self.indexer()?;
        let mut store = self.store.lock().unwrap_or_else(|e| e.into_inner());
        let names: Vec<&str> = p["names"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|n| n.as_str())
            .collect();
        let out: Vec<&str> = names
            .into_iter()
            .filter(|n| !members.is_empty() && store.same_nat(n, &members) && idx.size(n).is_some())
            .collect();
        text(json!({ "names": out }).to_string())
    }

    /// `nat2mzml {name, pid, compression?, dad_delay?}`: the mzML of the sample `name` in the temporary folder; `{"id", "size"}` of the new file (read with `file`, saved with `save_mzml`),
    /// with `dad_delay` (the evidence of `mzLab dad delay`) when a delay was asked (`auto` or minutes; a bad value is `err.conv.dadDelay`).
    /// `pid` is the number the page polls `rawprogress` with.
    pub(crate) fn nat_to_mzml(&self, p: &Value) -> Result<Answer> {
        let name = p["name"].as_str().unwrap_or("");
        let pid = p["pid"].as_u64().unwrap_or(0) as u32;
        let nat = self
            .store
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(name)
            .and_then(|e| e.nat)
            .ok_or_else(|| Error::new("err.session.fileNotFound").with("name", name))?;
        let progress = Arc::new(Progress::default());
        self.lock_inner().progress.insert(pid, progress.clone());
        let mut l = natives::open_whole(&nat.members, nat.shape, nat.id)?;
        let tmp = std::env::temp_dir().join(format!("mzlab-{}-n{}.mzML", std::process::id(), pid));
        // an error from here on removes the half-written file
        let guard = crate::temp_mzml::TempMzml::new(&tmp);
        let pr = progress.clone();
        let mut tell = move |done: usize, total: usize| {
            pr.scans.store(done as u64, Ordering::Relaxed);
            pr.scans_total.store(total as u64, Ordering::Relaxed);
        };
        let mut opz = mzlab_core::mzmlwrite::compression_options(
            p["compression"].as_str().unwrap_or("standard"),
        )
        .ok_or_else(|| Error::new("err.file.mzmlWrite"))?;
        // the detector delay of «Download .mzML» (`file convert --dad-delay`): absent or empty, the file without a delay, byte for byte
        let asked = p["dad_delay"].as_str().filter(|v| !v.is_empty());
        if let Some(v) = asked {
            opz.dad_delay = mzlab_core::dad_delay::parse_param(v)?;
        }
        // the UV spectra of the diode array (`--set conv.dad=true`)
        opz.dad = p["dad"].as_bool().unwrap_or(false);
        // the indexedmzML form of `file convert` and the site's `to_mzml_with` (offsets and checksum): the same bytes in the three
        let mut conv = readers_mzml::Conversion {
            opz,
            steps: Some(&[]),
            ..readers_mzml::Conversion::default()
        };
        conv.delay = conv.delay_choice(&mut *l, nat.c)?;
        // written twice when a scan is found damaged only while it is decoded (`write_whole`)
        let mut open = |_| {
            progress.written.store(0, Ordering::Relaxed);
            Ok(CountWrite {
                inner: std::io::BufWriter::new(
                    std::fs::File::create(&tmp).map_err(|e| io_error(&e))?,
                ),
                progress: progress.clone(),
                stop: None,
            })
        };
        let (mut out, _) = conv.write_whole(&mut *l, nat.c, &mut open, &mut tell)?;
        std::io::Write::flush(&mut out).map_err(|e| io_error(&e))?;
        drop(out);
        // the same check as `mzlab-cli file convert`: an mzML the validator calls INVALID is not handed out
        let back = std::fs::File::open(&tmp).map_err(|e| io_error(&e))?;
        if let Err(e) = mzlab_core::mzml_validate::check_written(std::io::BufReader::new(back)) {
            let _ = std::fs::remove_file(&tmp);
            return Err(e);
        }
        let size = std::fs::metadata(&tmp).map_err(|e| io_error(&e))?.len();
        let mut g = self.lock_inner();
        g.next_id += 1;
        let id = g.next_id;
        g.picked.insert(
            id,
            Picked {
                path: tmp.clone(),
                name: name.to_string(),
                size,
            },
        );
        g.temps.push(tmp);
        guard.keep();
        let mut a = json!({ "id": id, "size": size });
        if let Some(d) = conv.delay {
            a["dad_delay"] = serde_json::from_str(&d.json()).unwrap_or(Value::Null);
        }
        text(a.to_string())
    }

    /// `natregistro {name, serie}`: one series of the instrument log (`status:…`, `trailer:…`) of the sample `name`, as the readers module of the site
    /// answers it (`registroDi` of `rust-nativo.js`): `{id, kind, q1, q3, unit, time, intensity}`, its points computed now. The reader is opened for the
    /// request and closed after it (the site keeps its session 30 s because a copy of the file sits in memory; here the members are mapped).
    pub(crate) fn nat_registry(&self, p: &Value) -> Result<Answer> {
        let name = p["name"]
            .as_str()
            .unwrap_or("")
            .split('#')
            .next()
            .unwrap_or("");
        let nat = self
            .store
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(name)
            .and_then(|e| e.nat)
            .ok_or_else(|| Error::new("err.session.fileNotFound").with("name", name))?;
        let mut l = natives::open_one(&nat.members, crate::shape::Shape::default(), nat.id)?;
        let c = l.chromatogram(nat.c, p["serie"].as_str().unwrap_or(""))?;
        text(mzlab_lettori::json::chromatogram_json(&c))
    }
}
