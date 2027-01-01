//! The operations of `rpc.rs` about the files of the page's list, the notebook and the methods (`.dam`): the native `lr_*` of `rust-worker.js`.


use mzlab_core::gradient;
use mzlab_core::json::{self, Out};
use mzlab_core::labmethods::{self, Lab};
use mzlab_core::mzmlhead::{Chrom, Mzml};
use mzlab_core::routes::Query;
use mzlab_core::{Error, Result};
use serde_json::{json, Value};
use std::sync::Arc;

use crate::engine::State;
use crate::natives::Src;
use crate::rpc::*;
use crate::store::clean;

mod meth;

impl State {
    pub(crate) fn labs_of(eng: &Eng) -> Vec<Lab> {
        eng.labs.iter().map(|(l, _)| l.clone()).collect()
    }

    /// The methods (`.dam`, `.EXP`) of the store, oldest first, loaded again whenever the set changes.
    pub(crate) fn lab_sync(&self, eng: &mut Eng) -> Result<()> {
        let mut dams: Vec<_> = self.store.lock().unwrap_or_else(|e| e.into_inner()).list()?.into_iter().filter(|(n, _, _)| labmethods::is_kept(n)).collect();
        dams.sort_by(|a, b| (a.1.mtime, a.1.seq, &a.0).cmp(&(b.1.mtime, b.1.seq, &b.0)));
        let sig = dams.iter().map(|(n, e, _)| format!("{n}:{}:{}", e.size, e.mtime)).collect::<Vec<_>>().join("|");
        if eng.labs_sig.as_deref() == Some(sig.as_str()) {
            return Ok(());
        }
        // the `.meth` methods of the session (`lr_meth_put`) are not in the store: they stay through a reload of the `.dam` ones
        let meths: Vec<_> = eng.labs.iter().filter(|(l, _)| l.name.to_ascii_lowercase().ends_with(".meth")).cloned().collect();
        eng.labs = dams.iter().filter_map(|(n, e, _)| std::fs::read(&e.path).ok().map(|b| (Lab::read(n, b.clone()), b.len() as u64))).collect();
        eng.labs.extend(meths);
        eng.labs_sig = Some(sig);
        Ok(())
    }

    /// The chromatograms of the mzML of `name` and the reader to go on with.
    pub(crate) fn chroms<'a>(&self, eng: &'a mut Eng, name: &str) -> Result<(Mzml<Src<'a>>, Arc<Vec<Chrom>>, u32)> {
        let slot = self.open_lr(eng, name)?;
        let end = eng.idx[&slot].idx.scans.last().map_or(0, |s| s.end);
        let (r, size) = self.src_named(&mut eng.nat, slot, name)?;
        let mut m = Mzml::new(r, size);
        let chroms = eng.idx[&slot].idx.layout.chromatograms(&mut m, end)?;
        Ok((m, chroms, slot))
    }

    /// `lr_peptide_panel`: the peptides of a list in the runs `files` of the session (rust-peptide-panel.js; `mzlab-cli quant peptides`).
    fn peptide_panel(&self, eng: &mut Eng, body: &str) -> Result<Answer> {
        let mut session = mzlab_core::peptide_panel::route::Session::new(body)?;
        let ask = session.request();
        let doc = json::parse(body.as_bytes())?;
        for name in doc.get("files").map_or(&[][..], |v| v.arr()).iter().filter_map(|v| v.str()) {
            let slot = self.open_lr(eng, name)?;
            let idx = &eng.idx[&slot].idx;
            let (rd, size) = self.src_named(&mut eng.nat, slot, name)?;
            let mut m = Mzml::new(rd, size);
            let chroms = idx.layout.chromatograms(&mut m, idx.scans.last().map_or(0, |s| s.end))?;
            session.add(name, &mzlab_core::target_traces::answer(&mut m, &chroms, &idx.scans, &ask)?)?;
        }
        text(session.answer())
    }

    /// `lr_pda_sub`: file `name` minus the DAD of file `ref`: the map, a UV spectrum or a trace, with the report `sub`.
    fn pda_sub(&self, eng: &mut Eng, p: &Value) -> Result<Answer> {
        let s = |k: &str| p[k].as_str().unwrap_or("");
        let f = |k: &str| p[k].as_f64().unwrap_or(0.0);
        let (o, v) = mzlab_core::itemroutes::pda_sub_args(s("view"), f("a"), f("b"), s("scale"), f("shift"), p["auto"].as_bool().unwrap_or(false))?;
        let db = {
            let (mut mb, _, _) = self.chroms(eng, s("ref").split('#').next().unwrap_or(""))?;
            mzlab_core::itemroutes::pda_dad(&mut mb)?
        };
        let (mut m, _, _) = self.chroms(eng, s("name").split('#').next().unwrap_or(""))?;
        Ok(Answer::Text(mzlab_core::itemroutes::pda_subtract(&mut m, &db, &o, v)?))
    }

    /// `lr_pda_purity`: `itemroutes::pda_purity` of the file `name` over `rt0..rt1`; a missing `nm0`/`nm1` is every wavelength, `set` the parameters as JSON.
    fn pda_purity(&self, eng: &mut Eng, p: &Value) -> Result<Answer> {
        let g = |k: &str| p[k].as_f64().unwrap_or(f64::NAN);
        let name = p["name"].as_str().unwrap_or("").split('#').next().unwrap_or("");
        let (mut m, _, _) = self.chroms(eng, name)?;
        let r = mzlab_core::itemroutes::pda_purity(&mut m, g("rt0"), g("rt1"), g("nm0"), g("nm1"), p["set"].as_str().unwrap_or(""))?;
        Ok(Answer::Text(r))
    }

    /// `lr_pda_peaks`: `Routes::pda_peaks_item` of the file `name`; a missing `nm0`, `nm1` or `offset` is the total trace / the delay the engine estimates.
    fn pda_peaks(&self, eng: &mut Eng, p: &Value) -> Result<Answer> {
        let s = |k: &str| p[k].as_str().unwrap_or("");
        let g = |k: &str| p[k].as_f64().unwrap_or(f64::NAN);
        let name = s("name").split('#').next().unwrap_or("");
        let slot = self.open_lr(eng, name)?;
        let end = eng.idx[&slot].idx.scans.last().map_or(0, |s| s.end);
        let (rd, size) = self.src_named(&mut eng.nat, slot, name)?;
        let mut m = Mzml::new(rd, size);
        let chroms = eng.idx[&slot].idx.layout.chromatograms(&mut m, end)?;
        let po = mzlab_core::wiff::dad_peaks::PeakOpts::from_args(g("nm0"), g("nm1"));
        let mo = mzlab_core::pdapeaks::MsOpts::from_args(p["top"].as_u64().unwrap_or(0) as u32, p["level"].as_u64().unwrap_or(0) as u32, g("offset"));
        let r = eng.idx.get_mut(&slot).ok_or_else(bad_index)?;
        Ok(Answer::Text(r.pda_peaks_item(&mut m, &chroms, s("name"), &po, &mo)?))
    }

    /// `lr_pda_uv`: `itemroutes::pda_uv` of file `name`, against the DAD of file `blank` when given (`query` from the table); `delay` in minutes (`user`), else the engine's estimate.
    fn pda_uv(&self, eng: &mut Eng, p: &Value) -> Result<Answer> {
        let s = |k: &str| p[k].as_str().unwrap_or("");
        let blank = match s("blank") {
            "" => None,
            b => {
                let (mut mb, _, _) = self.chroms(eng, b.split('#').next().unwrap_or(""))?;
                Some(mzlab_core::itemroutes::pda_dad(&mut mb)?)
            }
        };
        let name = s("name").split('#').next().unwrap_or("");
        let slot = self.open_lr(eng, name)?;
        let end = eng.idx[&slot].idx.scans.last().map_or(0, |s| s.end);
        let (rd, size) = self.src_named(&mut eng.nat, slot, name)?;
        let mut m = Mzml::new(rd, size);
        let chroms = eng.idx[&slot].idx.layout.chromatograms(&mut m, end)?;
        let (delay, source) = match p["delay"].as_f64().filter(|d| d.is_finite()) {
            Some(d) => (d, "user"),
            None => {
                let r = eng.idx.get_mut(&slot).ok_or_else(bad_index)?;
                let (d, src, _, _) = mzlab_core::uvfeat::delay_from_answer(&r.delay_item(&mut m, &chroms, s("name"))?);
                (d, src)
            }
        };
        Ok(Answer::Text(mzlab_core::itemroutes::pda_uv(&mut m, blank.as_deref(), s("query"), delay, source)?))
    }

    #[allow(unused_variables)]
    pub(crate) fn op_files(&self, eng: &mut Eng, op: &str, p: &Value) -> Result<Answer> {
        let s = |k: &str| p[k].as_str().unwrap_or("");
        let u = |k: &str| p[k].as_u64().unwrap_or(0) as u32;
        let f = |k: &str| p[k].as_f64().unwrap_or(0.0);
        let q = || Query::parse(s("query"));
        match op {
            "lr_boot" => {
                let list = self.store.lock().unwrap_or_else(|e| e.into_inner()).list()?;       // every stored file: one with an index built ahead may be back from the last session
                let mut rows = Vec::new();
                for (name, e, changed) in list {
                    rows.push(self.boot_row(eng, &name, &e, changed)?);
                }
                text(Value::Array(rows).to_string())
            }
            "lr_entry" => {
                let name = s("name");
                let slot = self.open_lr(eng, name)?;
                let (rd, size) = self.src_named(&mut eng.nat, slot, name)?;
                let mut m = Mzml::new(rd, size);
                let r = eng.idx.get_mut(&slot).ok_or_else(bad_index)?;
                let entry = mzlab_core::lr::file_entry(&mut r.idx, &mut m, name, size)?;
                match self.store.lock().unwrap_or_else(|e| e.into_inner()).get(name) {
                    Some(e) if e.nat.is_some() => text(native_entry(&entry, &e)),             // the size of a sample of a maker's file is the one of its members
                    _ => text(entry),
                }
            }
            "lr_same" => {                                                                   // a file given again: was the row `name` made from it?
                let slot = self.open_lr(eng, s("name"))?;
                let mut file = std::fs::File::open(self.picked(u("fid"))?.path).map_err(|e| io_error(&e))?;
                let size = file.metadata().map_err(|e| io_error(&e))?.len();
                let same = eng.idx.get(&slot).ok_or_else(bad_index)?.idx.built_from(&mut file, size)?;
                text(json!({ "same": same }).to_string())
            }
            "lr_items" => {
                use mzlab_core::json::Value as J;
                let name = s("name");
                let slot = self.open_lr(eng, name)?;
                let (rd, size) = self.src_named(&mut eng.nat, slot, name)?;
                let mut m = Mzml::new(rd, size);
                let v = json::parse(p["sample"].to_string().as_bytes())?;
                let st = |k: &str| v.get(k).and_then(J::str).map(String::from);
                let sample = mzlab_core::lr::Sample {
                    label: st("label"),
                    typ: st("type"),
                    time: v.get("time").and_then(J::f64),
                    conc: v.get("conc").and_then(J::f64),
                    cunit: st("cunit"),
                    rep: st("rep"),
                    sha256: st("sha256"),
                };
                let r = eng.idx.get_mut(&slot).ok_or_else(bad_index)?;
                let items = mzlab_core::lr::open_items(&mut r.idx, &mut m, name, &sample)?;
                let body: Vec<String> = items.iter().map(|i| format!("{{\"info\":{},\"hr\":{}}}", i.info, i.hr)).collect();
                text(format!("[{}]", body.join(",")))
            }
            _ => Err(Error::new("rpc.unknown")),
        }
    }

    /// `lr_remove`: the file leaves the list and its indexes leave the folder with it, as on the site.
    fn forget_lr(&self, name: &str) -> Result<()> {
        self.store.lock().unwrap_or_else(|e| e.into_inner()).remove(name)?;
        self.abandon(Some(name))?;
        self.indexer()?.remove_all(name);
        Ok(())
    }

    #[allow(unused_variables)]
    pub(crate) fn op_misc(&self, eng: &mut Eng, op: &str, p: &Value) -> Result<Answer> {
        let s = |k: &str| p[k].as_str().unwrap_or("");
        let u = |k: &str| p[k].as_u64().unwrap_or(0) as u32;
        let f = |k: &str| p[k].as_f64().unwrap_or(0.0);
        let q = || Query::parse(s("query"));
        match op {
            "lr_space" => {
                let (names, sizes): (Vec<String>, Vec<u64>) = self.store.lock().unwrap_or_else(|e| e.into_inner()).list()?.into_iter().map(|(n, e, _)| (n, e.size)).unzip();
                let files: u64 = sizes.iter().sum();
                let b = self.indexer()?;
                let (mut idx, mut gone, mut n_gone) = (0u64, 0u64, 0u64);
                let derived = p["free"].as_str() == Some("derived");                           // every index can be made again from the sources: all of them go
                for (name, size) in index_list(&b) {
                    if names.contains(&name) && !derived {
                        idx += size;
                    } else if derived || p["free"].as_bool().unwrap_or(false) {
                        if let Some(slot) = eng.lr_slot.get(&name).copied() {
                            eng.idx.remove(&slot);                                             // unmapped first: a mapped file cannot be deleted on Windows
                        }
                        b.remove(&name);
                    } else {
                        gone += size;
                        n_gone += 1;
                    }
                }
                text(json!({ "opfs": true, "files": files, "idx": idx + gone, "idx_removed": gone, "n_removed": n_gone, "usage": files + idx + gone, "quota": 0, "persisted": true }).to_string())
            }
            "lr_remove" => {
                let name = s("name");
                State::drop_slot(eng, name);
                crate::heap_rest::soon();
                self.forget_lr(name)?;
                text("{}")
            }
            "lr_isotope_fine" => text(mzlab_core::isofine::isotope_fine_route(s("query"))?),
            "lr_composition" => text(mzlab_core::comproute::composition_route(&q()).unwrap_or_default()),
            "lr_stat" => match mzlab_core::statroute::stat_route(s("path"), s("body")) {
                None => text(""),
                Some(Ok(j)) => text(j),
                Some(Err(j)) => text(format!("E{j}")),
            },
            "lr_curve" => text(mzlab_ops::run::table::curve_route::route(s("body")).unwrap_or_else(|e| format!("E{}", e.to_json()))),
            "lr_samples" if s("cop") == "variables" => text(mzlab_core::samples::route_app("variables", &self.with_folders(s("body"))?)?), // the folders of the disk (`folder_facts.rs`)
            "lr_samples" => text(mzlab_core::samples::route_app(s("cop"), s("body"))?),
            "lr_molecules_archive" => text(self.store.lock().unwrap_or_else(|e| e.into_inner()).molecules(s("mop"), s("body"))?),
            "lr_molecules" => text(mzlab_core::molecules::route(s("mop"), s("body"))?),
            "lr_elements" => text(mzlab_core::periodic::elements_json()), "lr_oplog" => text(mzlab_core::actor::entry(s("body"))?),
            "lr_formula" => text(mzlab_core::elements::formula_mz_ext(s("f"), Some(s("adduct")).filter(|a| !a.is_empty()))?),
            "lr_ion_pattern" => text(mzlab_core::ionpattern::route_mass(s("f"), s("adduct"), s("mass"))?),
            "lr_adduct_table" => text(mzlab_core::adduct_table::table(s("f"), s("obs"), s("tol"), s("delta"))?),
            "lr_flow_command" => text(mzlab_core::flow::command_route(s("body"))?), "lr_flow_defaults" => text(mzlab_core::step::defaults::route(s("body"))?), "lr_estimate" => text(mzlab_core::estimates::route(s("body"))?), "lr_estimate_blank" => text(mzlab_core::estimates_blank::route(s("body"))?), "lr_union" => text(mzlab_core::series_union::route(s("body"))?), "lr_layout_check" => text(mzlab_core::viewlayout::route(s("body"))?),   // the copyable shell command of a mzflow/2 plan, as the `.wasm` of the site and `mzlab-cli flow command`
            "lr_peptide" => text(mzlab_core::peptide::route::route_body(s("body"))?),
            "lr_read" => text(mzlab_core::textread::route(s("body"))?), "lr_querychk" => text(mzlab_feat::interp::querychk_route::route(s("body"))?), "lr_glycan" => text(mzlab_core::glycan::route(s("body"))?), "lr_ms2annot" => text(mzlab_core::composition::annot_route::route(s("body"))?),
            "lr_ricerca" => text(mzlab_core::search::match_number(s("body"))?),
            "lr_cmd_fuzzy" => text(mzlab_core::cmdfuzzy::route(s("body"))?),
            "lr_cascade_figure" => text(mzlab_core::mapcascade::figure_json::from_answer(s("body"))?),
            "lr_search" => text(mzlab_core::search_box::route(s("body"))?),
            "lr_reflist" => text(mzlab_core::reflist::route(s("body"))?),
            "lr_reflist_match" => text(mzlab_core::reflist::lookup::route(s("body"))?),
            "lr_provenance" => text(mzlab_core::provenance::build(s("ctx"))),
            "lr_kv_get" => text(json!({ "value": self.store.lock().unwrap_or_else(|e| e.into_inner()).kv_get(s("key")) }).to_string()),
            "lr_kv_set" => {
                self.store.lock().unwrap_or_else(|e| e.into_inner()).kv_set(s("key"), s("value"))?;
                text("{}")
            }
            "lr_clear" => self.clear_lr(eng, p),
            "lr_session_back" => text(self.session_back(s("pending"))?),                                 // «Reopen last session»: files and notebook of the last run (`session_work.rs`)
            "lr_drawing_back" => text(self.drawing_back()?),                                              // «Reopen last drawing»: the drawing of a run that held no file

            // ---- the methods (.dam) and how an item was acquired
            _ => Err(Error::new("rpc.unknown")),
        }
    }

    /// The work of a file that left the list (of every file with none) stops: its index builds and its conversion.
    fn abandon(&self, name: Option<&str>) -> Result<()> {
        if self.indexer()?.abandon(name) {
            crate::job_signal::note_cancel();
        }
        self.queue.forget(name);
        Ok(())
    }

    /// Empties the store. A cold start first keeps the files of the run that ends as the last session; `stay`: they could not be kept, nothing is cleared.
    fn clear_lr(&self, eng: &mut Eng, p: &Value) -> Result<Answer> {
        eng.idx.retain(|k, _| *k < LR_BASE);
        eng.nat.clear();
        eng.lr_slot.clear();
        eng.labs.clear();
        eng.labs_sig = None;
        eng.wiff_docs.clear();
        crate::heap_rest::soon();
        if !self.clear_store(p)? {
            return text(json!({ "stay": true }).to_string());
        }
        self.abandon(None).and_then(|()| self.forget_all(p)).map(|()| self.queue.reset(p))?;
        text(self.clear_indexes(p)?) // every index goes; a cold start keeps the mzML ones for the next run (`kept.rs`)
    }

    /// «Validate mzML»: the report of `mzlab-cli file validate --json` for a registered mzML (the page's `valida` module gives the same bytes).
    pub(crate) fn validate_mzml(&self, name: &str) -> Result<Answer> {
        let entry = self.store.lock().unwrap_or_else(|e| e.into_inner()).get(name).filter(|e| e.nat.is_none());
        let entry = entry.ok_or_else(|| Error::new("err.file.unknown").with("detail", name))?;
        let file = std::fs::File::open(&entry.path).map_err(|e| Error::new("err.file.unknown").with("detail", e.to_string()))?;
        let report = mzlab_core::mzml_validate::validate(std::io::BufReader::new(file))?;
        text(mzlab_core::mzml_validate::json_un_file(name, &report))
    }

    fn method_or_gradient(&self, eng: &mut Eng, op: &str, item: &str) -> Result<Answer> {
        self.lab_sync(eng)?;
        let name = item.split('#').next().unwrap_or(item);
        let slot = self.open_lr(eng, name)?;
        let (rd, size) = self.src_named(&mut eng.nat, slot, name)?;
        let mut m = Mzml::new(rd, size);
        let data = mzlab_core::itemroutes::item_method(&eng.idx[&slot].idx, &mut m, item)?;
        let labs = Self::labs_of(eng);
        if op == "lr_method" {
            return text(labmethods::method_json(&data, &labs, item)?);
        }
        let pick = labmethods::pick(&data, &labs, item)?;
        match gradient::from_dam(labmethods::lc_of(&labs, pick))? {
            Some(g) => text(tx(&g)),
            None => text("null"),
        }
    }

    #[allow(unused_variables)]
    pub(crate) fn op_lab(&self, eng: &mut Eng, op: &str, p: &Value) -> Result<Answer> {
        let s = |k: &str| p[k].as_str().unwrap_or("");
        let u = |k: &str| p[k].as_u64().unwrap_or(0) as u32;
        let f = |k: &str| p[k].as_f64().unwrap_or(0.0);
        let q = || Query::parse(s("query"));
        match op {
            "lr_meth_put" | "lr_meth_remove" => self.lab_meth(eng, op, p),
            "lr_dam_sync" => {
                self.lab_sync(eng)?;
                let mut o = Out::default();
                o.raw("[");
                for (i, (l, size)) in eng.labs.iter().enumerate() {
                    o.raw(if i > 0 { "," } else { "" });
                    l.write_listed(*size, &mut o);
                }
                o.raw("]");
                text(o.0)
            }
            "lr_grad_make" => {
                let t = s("text");
                let g = match s("fmt") {
                    "course" => gradient::course(),
                    "chromeleon" => mzlab_core::chromeleon::parse(t),
                    "model" => json::parse(t.as_bytes()).and_then(|v| gradient::model_from_json(&v)),
                    _ => gradient::parse_csv(t),
                };
                text(tx(&g?))
            }
            "lr_method_warnings" => {
                self.lab_sync(eng)?;
                let v = json::parse(p["have"].to_string().as_bytes())?;
                let have: Vec<String> = v.arr().iter().filter_map(|x| x.str().map(String::from)).collect();
                text(labmethods::warnings_json(&Self::labs_of(eng), &have))
            }
            "lr_method" | "lr_gradient" => self.method_or_gradient(eng, op, s("name")),
            "lr_analog" => {
                let name = s("name").split('#').next().unwrap_or("");
                let (mut m, chroms, _) = self.chroms(eng, name)?;
                text(mzlab_core::itemroutes::analog(&mut m, &chroms, p["i"].as_i64().unwrap_or(-1), p["n"].as_i64().unwrap_or(2000))?)
            }
            "lr_pda" => {
                let name = s("name").split('#').next().unwrap_or("");
                let (mut m, chroms, _) = self.chroms(eng, name)?;
                text(mzlab_core::itemroutes::pda_trace(&mut m, &chroms)?)
            }
            "lr_pda_map" => {
                let name = s("name").split('#').next().unwrap_or("");
                let (mut m, _, _) = self.chroms(eng, name)?;
                text(mzlab_core::itemroutes::pda_map(&mut m)?)
            }
            "lr_pda_wavelength" => {
                let name = s("name").split('#').next().unwrap_or("");
                let (mut m, _, _) = self.chroms(eng, name)?;
                text(mzlab_core::itemroutes::pda_wavelength(&mut m, p["nm0"].as_f64().unwrap_or(f64::NAN), p["nm1"].as_f64().unwrap_or(f64::NAN))?)
            }
            // the UV spectrum, or the XWC band proposed, of rt0..rt1
            "lr_pda_spectrum" | "lr_pda_propose" => {
                let name = s("name").split('#').next().unwrap_or("");
                let (mut m, _, _) = self.chroms(eng, name)?;
                let (a, b) = (p["rt0"].as_f64().unwrap_or(f64::NAN), p["rt1"].as_f64().unwrap_or(f64::NAN));
                text(if op == "lr_pda_propose" { mzlab_core::itemroutes::pda_propose(&mut m, a, b) } else { mzlab_core::itemroutes::pda_spectrum(&mut m, a, b) }?)
            }
            "lr_pda_sub" => self.pda_sub(eng, p), "lr_pda_purity" => self.pda_purity(eng, p),
            "lr_pda_peaks" => self.pda_peaks(eng, p), "lr_pda_uv" => self.pda_uv(eng, p),
            "lr_peptide_panel" => self.peptide_panel(eng, s("body")),
            "lr_delay" => {
                let name = s("name").split('#').next().unwrap_or("");
                let slot = self.open_lr(eng, name)?;
                let end = eng.idx[&slot].idx.scans.last().map_or(0, |s| s.end);
                let (rd, size) = self.src_named(&mut eng.nat, slot, name)?;
                let mut m = Mzml::new(rd, size);
                let chroms = eng.idx[&slot].idx.layout.chromatograms(&mut m, end)?;
                let r = eng.idx.get_mut(&slot).ok_or_else(bad_index)?;
                text(r.delay_item(&mut m, &chroms, s("name"))?)
            }

            _ => Err(Error::new("rpc.unknown")),
        }
    }
}

/// The entry of a native sample as the page lists it: the size of the members, `nat` and `source`, the file or folder the user opened (`sourceOf` of rust-nativo.js).
fn native_entry(entry: &str, e: &crate::store::Entry) -> String {
    match serde_json::from_str::<Value>(entry) {
        Ok(mut v) => {
            v["size"] = json!(e.size);
            v["nat"] = json!(true);
            if let Some((first, _)) = e.nat.as_ref().and_then(|n| n.members.first()) {
                v["source"] = json!(first.split('/').next());
            }
            v.to_string()
        }
        Err(_) => entry.to_string(),
    }
}

impl State {
    /// The ops of long file work that must not hold the engine (`None`: not one of them).
    pub(crate) fn off_engine(&self, op: &str, p: &Value) -> Option<Result<Answer>> {
        match op {
            "lr_agilent_batch" => {
                let fid = p["fid"].as_u64().and_then(|id| u32::try_from(id).ok())?;
                Some(self.picked(fid).and_then(|file| {
                    let runs = mzlab_cli::folder_cmd::batch_order::logged_runs(&file.path);
                    text(json!(runs).to_string())
                }))
            }
            "lr_put" => Some(self.lr_put(p)),
            "natscan" => Some(self.nat_scan(p)),                                       // one scan straight from the file, before its index (`early.rs`)
            "lr_kept" => Some(self.lr_kept(p)),                                        // the indexes kept between runs: their size, or emptied (`kept.rs`)
            "pfas" => Some(self.op_pfas(p)),
            "lr_functions" => Some(self.op_functions(p)),                              // lock mass or MS2, function by function, and the user's correction (`rpc_functions.rs`)
            "lr_functions_set" => Some(self.op_functions_set(p)),
            "lr_lock_mass_set" => Some(self.op_lock_mass_set(p)), // the lock mass correction of a maker's file left out, or back (`rpc_functions.rs`)
            "sequence" => Some(self.op_sequence(p)),                                   // the rows of a Thermo sequence file (`rpc_sequence.rs`)
            "lr_estimate_opt" => Some(self.estimate_opt(p)),                           // «Variants» of the map feature table: minutes of detection (`feat_estimate.rs`)
            "peaks" => Some(crate::rpc_peaks::run(p)),                                 // the peak measures of qualita.js, no engine .wasm in the app (`rpc_peaks.rs`)
            "msncomplete" => Some(crate::rpc_peaks::msn_complete(p)),                  // a saved graph without its view (open graph window), no wasm-feat in the app
            "fragatoms" => Some(crate::rpc_peaks::frag_atoms(p)),                      // the atoms behind the matched peaks of a library candidate (ident-atoms.js)
            "lr_valida" => Some(self.validate_mzml(p["name"].as_str().unwrap_or(""))),
            "msngrafo" if self.msn_native(p) => Some(self.msn_native_run(p)),
            _ => None,
        }
    }

    /// `lr_put {name, fid | nat}`: registers the file. The copy of a temporary mzML (it can be GBs) runs before the engine is taken; the engine only drops the old slot.
    fn lr_put(&self, p: &Value) -> Result<Answer> {
        let name = clean(p["name"].as_str().unwrap_or(""))?;
        self.early.close();                                                 // the early reader lets go of a file that may be replaced
        self.indexer()?.resume(name);                                       // a file cancelled before builds afresh
        if p["nat"].is_object() {
            return self.put_native(&mut self.eng.lock().unwrap_or_else(|e| e.into_inner()), name, &p["nat"], p["turn"].as_u64());
        }
        let pk = self.picked(p["fid"].as_u64().unwrap_or(0) as u32)?;
        let path = if self.is_temp(&pk.path) {
            let dest = self.store.lock().unwrap_or_else(|e| e.into_inner()).own_dir()?.join(name);
            std::fs::copy(&pk.path, &dest).map_err(|e| io_error(&e))?;
            dest
        } else {
            pk.path
        };
        // the swap holds the engine so that no reader caches a slot of the old path between the steps; only the copy above is outside it
        let mut eng = self.eng.lock().unwrap_or_else(|e| e.into_inner());
        Self::drop_slot(&mut eng, name);
        self.indexer()?.remove(name);
        let e = self.store.lock().unwrap_or_else(|e| e.into_inner()).put(name, path, p["turn"].as_u64())?;
        drop(eng);
        text(json!({ "size": e.size, "id": self.pick_path(&e.path) }).to_string())
    }

    /// `lr_put` of a sample of a maker's file: `nat` = `{key, c, id, centroid, members: [{name, fid}]}`; the members stay where they are on the disk.
    fn put_native(&self, eng: &mut Eng, name: &str, nat: &Value, turn: Option<u64>) -> Result<Answer> {
        let mut members = Vec::new();
        for m in nat["members"].as_array().map_or(&[][..], |a| a.as_slice()) {
            let n = m["name"].as_str().unwrap_or("");
            members.push((n.to_string(), self.picked(m["fid"].as_u64().unwrap_or(0) as u32)?.path));
        }
        if let Some(slot) = eng.lr_slot.get(name).copied() {
            eng.idx.remove(&slot);
            eng.nat.forget(slot);
        }
        crate::natives::warm::WARM.forget(&members); // the files may have been written again
        self.indexer()?.remove(name);
        let n = crate::store::Nat {
            ds: nat["key"].as_str().unwrap_or("").to_string(),
            c: nat["c"].as_u64().unwrap_or(0) as usize,
            id: nat["id"].as_u64().unwrap_or(0) as u32,
            shape: crate::shape::Shape::from_json(nat),
            members,
        };
        let e = self.store.lock().unwrap_or_else(|e| e.into_inner()).put_nat(name, n, turn)?;
        text(json!({ "size": e.size, "id": self.pick_path(&e.path) }).to_string())
    }

    /// One row of `lr_boot`: a file changed on disk, or whose bytes are not those of its index (same size and date), loses its index.
    fn boot_row(&self, eng: &mut Eng, name: &str, e: &crate::store::Entry, changed: bool) -> Result<Value> {
        let mzml = e.nat.is_some() || name.to_ascii_lowercase().ends_with(".mzml");
        if changed {
            self.indexer()?.remove(name);
            Self::drop_slot(eng, name);
            self.store.lock().unwrap_or_else(|e| e.into_inner()).restamp(name, (e.size, e.mtime))?;
        }
        let mut indexed = mzml && self.open_lr(eng, name).is_ok();
        if indexed && e.nat.is_none() && !self.index_belongs(eng, name, e) {
            self.indexer()?.remove(name);
            Self::drop_slot(eng, name);
            indexed = false;
        }
        Ok(json!({ "name": name, "size": e.size, "indexed": indexed, "nat": e.nat.is_some(), "id": self.pick_path(&e.path) }))
    }

    /// Whether the open index of `name` was built from the file of `e` (`Index::built_from`: size and probe); a file that cannot be read keeps it.
    fn index_belongs(&self, eng: &Eng, name: &str, e: &crate::store::Entry) -> bool {
        let (Some(slot), Ok(mut f)) = (eng.lr_slot.get(name), std::fs::File::open(&e.path)) else { return true };
        eng.idx.get(slot).is_none_or(|r| r.idx.built_from(&mut f, e.size).unwrap_or(true))
    }
}
