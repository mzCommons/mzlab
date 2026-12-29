//! The ops of `rpc` that the site serves with the `msngrafo` and centroid code of `rust-worker.js`: `msngrafo` (the fragmentation graph, its exports
//! and the library entry/search of `api/msn_grafo*`, `api/msnlib/*`), `mzml2cen` (a profile mzML as a centroid copy), `lr_index_cen` and `natsrm`.
//! `msngrafo` is the twin of `crates/mzlab-msngrafo-wasm` (same `mzlab-core` / `mzlab-feat` calls, files read through memory maps); `tests/parity_msn.rs` holds the bytes together.

use std::sync::atomic::Ordering;
use std::sync::Arc;

use mzlab_core::budget::{sha256_hex_at, MemBudget};
use mzlab_core::idxread::{Index, ReadAt};
use mzlab_core::json::Out;
use mzlab_core::msngraph::{
    aggiungi, cerca, esporta, from_export_request, from_request, graph_json, library_text,
    opzioni_cerca, tabella_regole, table_text, with_interpretation, Graph, Options, PPM_PERDITA,
};
use mzlab_core::routes::Query;
use mzlab_core::source::ReaderSource;
use mzlab_core::{readers_mzml, Error, Result};
use mzlab_feat::chem::structures::strutture_testo;
use serde_json::{json, Value};

use crate::engine::{CountWrite, Picked, Progress, State};
use crate::natives;
use crate::rpc::{io_error, map_file, text, Answer, Eng, MapAt};
use crate::shape::Shape;
use crate::store::Nat;

/// Default window of the cleavages (`struct_ppm`), ppm; as in the `.wasm`.
const STRUCTURE_PPM: f64 = 10.0;

impl State {
    /// `msngrafo {slot, name, fid, query, export?, library_search?, library?, molecule?}`: the graph of the file `name` (its `.mzidx` and the mzML at `slot`), or its export as text,
    /// or the library text with an entry added (`library` given), or the library search (`library_search`). A sample of a maker's file is read from the mzML made from it (`derived_mzml`:
    /// written once to the temporary folder with its own index), as the `.wasm` does with its copy on OPFS.
    pub(crate) fn op_msngraph(&self, eng: &mut Eng, p: &Value) -> Result<Answer> {
        let s = |k: &str| p[k].as_str().unwrap_or("");
        let slot = p["slot"].as_u64().unwrap_or(0) as u32;
        let name = s("name");
        if eng.nat.is_native(slot) {
            let (key, mut mzml) = self.derived_mzml(name, None)?;
            return self.msn_run(p, &key, &mut mzml);
        }
        let (mut mzml, _) =
            self.src_slot(&mut eng.nat, slot, p["fid"].as_u64().unwrap_or(0) as u32)?;
        self.msn_run(p, name, &mut mzml)
    }

    /// True when the sample of `msngrafo` is a maker's file (the engine is held only for this lookup).
    pub(crate) fn msn_native(&self, p: &Value) -> bool {
        let slot = p["slot"].as_u64().unwrap_or(0) as u32;
        self.eng
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .nat
            .is_native(slot)
    }

    /// `msngrafo` of a native sample without the engine: the conversion and the index (`derived_mzml`) can take minutes.
    /// `pid` (optional) names a `rawprogress` entry; «Cancel» of the sample (`lr_cancel`) stops it.
    pub(crate) fn msn_native_run(&self, p: &Value) -> Result<Answer> {
        let (key, mut mzml) = self.derived_mzml(
            p["name"].as_str().unwrap_or(""),
            p["pid"].as_u64().map(|v| v as u32),
        )?;
        self.msn_run(p, &key, &mut mzml)
    }

    /// The graph, export, library entry or search of `msngrafo` over the index `idx_name` and the mzML `mzml`; the graph carries the name the page gave.
    fn msn_run(&self, p: &Value, idx_name: &str, mzml: &mut dyn ReadAt) -> Result<Answer> {
        let s = |k: &str| p[k].as_str().unwrap_or("");
        let (idx_map, idx_size) = map_file(&self.indexer()?.path(idx_name)?)?;
        let mut q = Query::parse(s("query"));
        add_expected(&mut q);
        let name = s("name");
        let mut run = || graph(MapAt(idx_map.0.clone()), idx_size, &mut *mzml, name, &q);
        if p["library_search"].as_bool().unwrap_or(false) {
            let o = opzioni_cerca(&|k| q.get(k).map(String::from))?;
            let (_, j, _) = run()?;
            return text(cerca(s("library"), &j, &o)?);
        }
        if p["library"].is_null() {
            return if p["export"].as_bool().unwrap_or(false) {
                text(export(&q, &mut run)?)
            } else {
                text(graph_text(&q, &mut run)?)
            };
        }
        let (g, j, _) = run()?;
        let (l, duplicate) = aggiungi(s("library"), s("molecule"), &g, &j)?;
        let mut o = Out::default();
        o.raw("{\"library\":").str(&l).raw(",\"duplicate\":");
        o.raw(if duplicate { "true}" } else { "false}" });
        text(o.0)
    }

    /// The mzML made from the native sample `name` and the name of its index: written once to the temporary folder and indexed, kept for the next request while the
    /// sample (its members' sizes and times, the scan reading) is the same.
    fn derived_mzml(&self, name: &str, pid: Option<u32>) -> Result<(String, MapAt)> {
        let nat = self.nat_of(name)?;
        let mut sig = format!("{}|{}", nat.c, nat.shape.sign());
        for (n, path) in &nat.members {
            let m = std::fs::metadata(path).map_err(|e| io_error(&e))?;
            let t = m
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok());
            sig += &format!("|{n}:{}:{}", m.len(), t.map_or(0, |d| d.as_nanos()));
        }
        let h = sig
            .bytes()
            .fold(5381u32, |h, b| h.wrapping_mul(33) ^ b as u32);
        let safe: String = name
            .chars()
            .map(|c| {
                if c.is_alphanumeric() || "._-".contains(c) {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        let key = format!("msn~{safe}~{h:x}");
        let tmp = std::env::temp_dir().join(format!("mzlab-{}-{key}.mzML", std::process::id()));
        let indexer = self.indexer()?;
        // one conversion per key at a time: a second caller waits here, then finds the file ready
        let turn = building(&key);
        let _turn = turn.lock().unwrap_or_else(|e| e.into_inner());
        let ready =
            std::fs::metadata(&tmp).is_ok_and(|m| m.len() > 0) && indexer.size(&key).is_some();
        if !ready {
            let mut l = natives::open_one(&nat.members, nat.shape, nat.id)?;
            let progress = Arc::new(Progress::default());
            if let Some(pid) = pid {
                self.lock_inner().progress.insert(pid, progress.clone());
            }
            // a «Cancel» of an earlier call must not stop this one: the flag of the conversion starts clear
            let stop = indexer.stop_flag(&format!("{name}.msn"));
            // counted as a running build (so «Cancel» of the sample notes its cancel) in the same step that clears the flag
            let active =
                crate::idxbuild::ActiveBuild::begin(&indexer, &format!("{name}.msn"), &stop);
            let mut out = CountWrite {
                inner: std::io::BufWriter::new(
                    std::fs::File::create(&tmp).map_err(|e| io_error(&e))?,
                ),
                progress: progress.clone(),
                stop: Some(stop),
            };
            // an error before the index is built removes the half-written file
            let guard = crate::temp_mzml::TempMzml::new(&tmp);
            let pr = progress.clone();
            let mut tell = move |done: usize, total: usize| {
                pr.scans.store(done as u64, Ordering::Relaxed);
                pr.scans_total.store(total as u64, Ordering::Relaxed);
            };
            let r =
                readers_mzml::write_with(&mut *l, nat.c, &mut out, &mut tell, Default::default());
            if let Some(pid) = pid {
                self.lock_inner().progress.remove(&pid);
            }
            if stop_set(&indexer, name) {
                return Err(crate::idxbuild::cancelled());
            }
            // the index build below watches another flag: a «Cancel» from here on is not reported as a stop
            drop(active);
            r?;
            std::io::Write::flush(&mut out).map_err(|e| io_error(&e))?;
            drop(out);
            indexer.build(&tmp, &key, None)?;
            let mut g = self.lock_inner();
            if !g.temps.contains(&tmp) {
                g.temps.push(tmp.clone());
            }
            guard.keep();
        }
        Ok((key, map_file(&tmp)?.0))
    }

    /// `lr_index_cen {name}`: the index of a sample of a maker's file with its scans as centroids, as `<name>.cen.mzidx` apart from the one of the Data tab.
    pub(crate) fn lr_index_cen(&self, name: &str) -> Result<Answer> {
        let nat = self.nat_of(name)?;
        self.indexer()?.build_nat(
            &Nat {
                shape: Shape {
                    centroid: true,
                    ..nat.shape
                },
                ..nat
            },
            &format!("{name}.cen"),
        )?;
        self.carry_functions(name)?;
        text("{}")
    }

    /// `natsrm {name}`: the SRM traces of a sample of a maker's file as `srm::impacchetta` writes them.
    pub(crate) fn nat_srm(&self, p: &Value) -> Result<Answer> {
        let nat = self.nat_of(p["name"].as_str().unwrap_or(""))?;
        let mut l = natives::open_one(&nat.members, nat.shape, nat.id)?;
        let mut t = ReaderSource {
            l: &mut *l,
            c: nat.c,
        };
        Ok(Answer::Bytes(mzlab_core::srm::impacchetta(
            &mzlab_core::srm::leggi(&mut t)?,
        )))
    }

    /// `mzml2cen {name, pid}`: a profile mzML of the store as a copy with one point per peak in the temporary folder, registered like a picked file: `{"id", "size"}`;
    /// `{"none": true}` when the file has no profile spectrum. Progress by `rawprogress?id=pid`.
    pub(crate) fn mzml_to_cen(&self, p: &Value) -> Result<Answer> {
        let name = p["name"].as_str().unwrap_or("");
        let pid = p["pid"].as_u64().unwrap_or(0) as u32;
        let (map, size) = self.mzml_named(name)?;
        let progress = Arc::new(Progress::default());
        progress.total.store(size, Ordering::Relaxed);
        self.lock_inner().progress.insert(pid, progress.clone());
        let tmp = std::env::temp_dir().join(format!("mzlab-{}-c{}.mzML", std::process::id(), pid));
        let mut out = CountWrite {
            inner: std::io::BufWriter::new(std::fs::File::create(&tmp).map_err(|e| io_error(&e))?),
            progress: progress.clone(),
            stop: None,
        };
        let pr = progress.clone();
        let mut tell = move |done: usize, total: usize| {
            pr.scans.store(done as u64, Ordering::Relaxed);
            pr.scans_total.store(total as u64, Ordering::Relaxed);
        };
        let bytes = map.0.clone();
        let did = mzlab_core::centroids::mzml_to_centroids(
            || Ok(std::io::Cursor::new(bytes.bytes())),
            &mut out,
            name,
            &mut tell,
        );
        let flushed = std::io::Write::flush(&mut out);
        drop(out);
        let did = bytes.check().and(did);
        let did = match did {
            Ok(d) => d,
            Err(e) => {
                let _ = std::fs::remove_file(&tmp);
                return Err(e);
            }
        };
        flushed.map_err(|e| io_error(&e))?;
        if !did {
            let _ = std::fs::remove_file(&tmp);
            return text(json!({ "none": true }).to_string());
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
        text(json!({ "id": id, "size": size }).to_string())
    }

    /// The reader description of the native sample `name`.
    pub(crate) fn nat_of(&self, name: &str) -> Result<Nat> {
        self.store
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(name)
            .and_then(|e| e.nat)
            .ok_or_else(|| Error::new("err.session.fileNotFound").with("name", name))
    }
}

/// The lock of the conversion of `key`: callers of one native sample take turns (a map that only grows, one small entry per sample read).
fn building(key: &str) -> Arc<std::sync::Mutex<()>> {
    static MAP: std::sync::OnceLock<
        std::sync::Mutex<std::collections::HashMap<String, Arc<std::sync::Mutex<()>>>>,
    > = std::sync::OnceLock::new();
    let mut g = MAP
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    g.entry(key.to_string()).or_default().clone()
}

/// «Cancel» was pressed for the sample `name` while its conversion ran.
fn stop_set(indexer: &crate::idxbuild::IdxBuilder, name: &str) -> bool {
    indexer
        .stop_flag(&format!("{name}.msn"))
        .load(Ordering::Relaxed)
}

/// `regole=1` with a `smiles`: the expectations of the structure rules go into the query as `attese` (the `.wasm` `msngrafo`); a SMILES that does not parse is left to the graph.
fn add_expected(q: &mut Query) {
    if q.get("rules") != Some("1") || q.some("smiles").is_none() || q.some("expected").is_some() {
        return;
    }
    let Ok(a) = mzlab_feat::chem::rules::attese(q.get("smiles").unwrap_or(""), tabella_regole())
    else {
        return;
    };
    let mut o = Out::default();
    o.raw("[");
    for (i, x) in a.iter().enumerate() {
        o.raw(if i > 0 { "," } else { "" })
            .raw("[")
            .str(&x.rule)
            .raw(",")
            .str(&x.formula);
        o.raw(if x.ione { ",1]" } else { ",0]" });
    }
    o.raw("]");
    q.0.push(("expected".to_string(), o.0));
}

type Computed = Result<(Graph, String, Options)>;

/// The graph of the query over the index and the mzML (`calcola_con` of the `.wasm`).
fn graph(mut idx: MapAt, idx_size: u64, mzml: &mut dyn ReadAt, name: &str, q: &Query) -> Computed {
    let mut req = from_request(&|k| q.get(k).map(String::from))?;
    // as the site, with the budget of this machine: a consensus over it is the calm `error.memoryBudget`
    req.0.budget = MemBudget::mb(crate::ram::native_budget_mb()).cap();
    let sha = sha256_hex_at(&mut idx, idx_size)?;
    let scans = Index::open(idx, idx_size)?.scans;
    let (g, j) = graph_json(&scans, &mut DynRead(mzml), (name, &sha), (&req.0, &req.1))?;
    let j = with_keys(&g, j, &req.0, q)?;
    Ok((g, j, req.0))
}

/// A `&mut dyn ReadAt` as a sized `ReadAt`.
struct DynRead<'a>(&'a mut dyn ReadAt);

impl ReadAt for DynRead<'_> {
    fn read_at(&mut self, off: u64, buf: &mut [u8]) -> Result<()> {
        self.0.read_at(off, buf)
    }
}

/// The optional keys of the query on the graph text: `interpret=1`, `breaks=1` and `loss_groups=1`, shared by the graph and its exports.
fn with_keys(g: &Graph, mut j: String, o: &Options, q: &Query) -> Result<String> {
    if q.get("interpret") == Some("1") {
        let ppm = match q.some("loss_ppm") {
            None => PPM_PERDITA,
            Some(v) => v
                .parse::<f64>()
                .ok()
                .filter(|p| p.is_finite() && *p >= 0.0)
                .ok_or_else(|| Error::new("err.request.badNumber").with("name", "loss_ppm"))?,
        };
        j = with_interpretation(&j, g, ppm);
    }
    if q.get("breaks") == Some("1") {
        let num = |k: &str, d: f64| -> Result<f64> {
            match q.some(k) {
                None => Ok(d),
                Some(v) => v
                    .parse::<f64>()
                    .ok()
                    .filter(|p| p.is_finite() && *p >= 0.0)
                    .ok_or_else(|| Error::new("err.request.badNumber").with("name", k)),
            }
        };
        let par = mzlab_feat::chem::breaks::Params {
            ppm: num("struct_ppm", STRUCTURE_PPM)?,
            h_max: num("h_max", 2.0)?.min(4.0) as u8,
            max_bonds: num("max_bonds", 2.0)?.clamp(1.0, 2.0) as u8,
        };
        j = mzlab_feat::chem::breaks::breaks_text(g, &j, o.smiles.as_deref(), par)?;
    }
    if o.retain_source {
        j = mzlab_feat::chem::loss_report::groups_text(&j, g, o)?;
    }
    Ok(j)
}

/// `msn_graph` of the `.wasm`: the graph text, with the cleavages of a node when `structures` asks.
fn graph_text(q: &Query, run: &mut dyn FnMut() -> Computed) -> Result<String> {
    let (g, j, o) = run()?;
    match q.some("structures") {
        None => Ok(j),
        Some(node) => {
            let ppm = match q.some("struct_ppm") {
                None => STRUCTURE_PPM,
                Some(v) => v
                    .parse::<f64>()
                    .ok()
                    .filter(|p| p.is_finite() && *p >= 0.0)
                    .ok_or_else(|| {
                        Error::new("err.request.badNumber").with("name", "struct_ppm")
                    })?,
            };
            strutture_testo(&g, &j, o.smiles.as_deref(), (node, ppm))
        }
    }
}

/// `msn_graph_export` of the `.wasm`: the spectra of the graph as text, a table of it (`view`) or the tree as a library (`format=massbank`, `library=1`).
fn export(q: &Query, run: &mut dyn FnMut() -> Computed) -> Result<String> {
    let clean = q.get("clean") == Some("1");
    if let Some(view) = q.some("view") {
        let (_, j, _) = run()?;
        return Ok(table_text(
            &mzlab_core::json::parse(j.as_bytes())?,
            view,
            clean,
        ));
    }
    let format = q.get("format").unwrap_or("");
    if format == "massbank" || q.get("library") == Some("1") {
        let (_, j, _) = run()?;
        let v = mzlab_core::json::parse(j.as_bytes())?;
        let get = |k: &str, d: &'static str| q.some(k).unwrap_or(d);
        let format = if format == "massbank" {
            "massbank"
        } else {
            "msp"
        };
        return library_text(
            &v,
            &j,
            (
                get("id", ""),
                format,
                get("levels", "all"),
                clean,
                get("annotate", "1") != "0",
            ),
        );
    }
    let (f, clean, node) = from_export_request(&|k| q.get(k).map(String::from))?;
    let (g, _, _) = run()?;
    Ok(esporta(&g, f, clean, node.as_deref()))
}
