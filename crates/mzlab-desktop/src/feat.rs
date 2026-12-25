//! mzFinder in the app: the routes `feat/*` of `rpc`, the native twin of `TP_Mine/files/feat-worker.js`. The steps are the ones the `.wasm` runs (`mzlab_ops::run::feat::run`),
//! over the `.mzidx` of the index folder of the app (`idxbuild.rs`), so the `.mzfeat` has the same bytes as the one of the site. What a step leaves (the `.mzfeatf` of each file,
//! the table, the hypotheses, the Dig) stays in `FeatState`, because the page does not hold bytes of files here: it names the registered files and asks for the next step.
//! The routes `finder/*` are in `feat_finder.rs`. Errors are `{error_key, params}` like the rest of `rpc`.

use std::collections::HashMap;

use mzlab_core::budget::MemBudget;
use mzlab_core::idxread::Index;
use mzlab_core::json::Out;
use mzlab_core::{Error, Result};
use mzlab_feat::legacy::dig::Dig;
use mzlab_feat::legacy::lr::LrDig;
use mzlab_feat::store::Slice;
use mzlab_ops::run::feat::run::{self, HypoRun};
use serde_json::Value;
use sha2::{Digest, Sha256};

#[path = "feat_why.rs"]
mod why;
use crate::engine::State;
use crate::rpc::{map_file, text, Answer, MapAt};

/// The working memory of a feature step: the budget the program chose for this computer (`ram.rs`), as in `mzlab-cli flow run`. The bytes do not depend on it.
pub(crate) fn step_budget() -> MemBudget {
    MemBudget::mb(crate::ram::native_budget_mb())
}

impl State {
    /// The `.mzidx` of the registered mzML `name`.
    pub(crate) fn open_idx(&self, name: &str) -> Result<Index<MapAt>> {
        let (r, size) = map_file(&self.indexer()?.path(name)?)
            .map_err(|_| Error::new("err.engine.index").with("name", name))?;
        Index::open(r, size)
    }

    pub(crate) fn feat_lock(&self) -> std::sync::MutexGuard<'_, FeatState> {
        self.feat.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The `.mzfeatf` held for each of `names`, in that order.
    pub(crate) fn feat_stored(&self, names: &[String]) -> Result<Vec<Vec<u8>>> {
        let g = self.feat_lock();
        names
            .iter()
            .map(|n| {
                g.files
                    .get(n)
                    .cloned()
                    .ok_or_else(|| Error::new("error.featState"))
            })
            .collect()
    }

    fn feat_detect(&self, p: &Value) -> Result<Answer> {
        let name = p["name"].as_str().unwrap_or("");
        let mut ix = self.open_idx(name)?;
        let r = run::recipe_for(p["recipe"].as_str().unwrap_or(""), &mut ix)?;
        mzlab_ops::run::feat::estimate::detect_fits(&mut ix, &r, step_budget().cap())?;
        // The page asks for several files at once: the pool of the index builds (cores - 1, at most 4) bounds how many run together and leaves a core to the window.
        let bytes = self
            .indexer()?
            .pool
            .install(|| run::detect(&mut ix, name, &r))?;
        let a = written(&bytes);
        self.feat_lock().files.insert(name.to_string(), bytes);
        a
    }

    /// `feat/estimate_detect` (`{name, recipe, budget_mb}`, the `.wasm` `estimate_detect`): `{"mb","via"}` of detecting `name` under `budget_mb`, else
    /// under the budget of this computer.
    fn feat_estimate_detect(&self, p: &Value) -> Result<Answer> {
        let mut ix = self.open_idx(p["name"].as_str().unwrap_or(""))?;
        let r = run::recipe_for(p["recipe"].as_str().unwrap_or(""), &mut ix)?;
        let mb = p["budget_mb"]
            .as_f64()
            .unwrap_or_else(crate::ram::native_budget_mb);
        text(mzlab_ops::run::feat::estimate::detect_estimate_json(
            &mut ix, &r, mb,
        )?)
    }

    /// `feat/files`: the names (sorted JSON array) of the files that have an `.mzidx` in the index folder: the series the Pipeline panel can run.
    fn feat_files(&self) -> Result<Answer> {
        let b = self.indexer()?;
        let mut names: Vec<String> = crate::rpc::index_list(&b)
            .into_iter()
            .map(|(n, _)| n)
            .filter(|n| !n.ends_with(".cen"))
            .collect();
        names.sort();
        let mut o = Out::default();
        o.raw("[");
        for (i, n) in names.iter().enumerate() {
            if i > 0 {
                o.raw(",");
            }
            o.str(n);
        }
        o.raw("]");
        text(o.0)
    }

    /// `feat/preview {name, recipe}`: the estimates with their proofs, the histograms and three traces of one file (`preview_file` of the `.wasm`).
    fn feat_preview(&self, p: &Value) -> Result<Answer> {
        let name = p["name"].as_str().unwrap_or("");
        let recipe = p["recipe"].as_str().unwrap_or("");
        let mut ix = self.open_idx(name)?;
        let r = run::recipe_for(recipe, &mut ix)?;
        text(run::preview(&mut ix, &r, run::floor_given(recipe))?)
    }

    /// `feat/family {name, recipe}`: the `famiglia/1` record of one file with the proofs of its arcs (`family_record` of the `.wasm`).
    fn feat_family(&self, p: &Value) -> Result<Answer> {
        let mut ix = self.open_idx(p["name"].as_str().unwrap_or(""))?;
        let r = run::recipe_for(p["recipe"].as_str().unwrap_or(""), &mut ix)?;
        let budget = step_budget();
        text(mzlab_ops::run::feat::family::record(
            &mut ix,
            p["name"].as_str().unwrap_or(""),
            &r,
            &budget,
        )?)
    }

    fn feat_align(&self, p: &Value) -> Result<Answer> {
        let ns = names(p);
        let first = ns.first().ok_or_else(|| Error::new("error.featState"))?;
        let r = run::recipe_for(
            p["recipe"].as_str().unwrap_or(""),
            &mut self.open_idx(first)?,
        )?;
        let mut src = self.feat_stored(&ns)?;
        let budget = step_budget();
        let mut out = Vec::new();
        self.align_told(&mut src, &budget, &r, &ns, &mut out)?;
        let a = written(&out);
        let mut g = self.feat_lock();
        g.table = Some(out);
        g.hypo = None;
        g.dig = None;
        g.lr = None;
        a
    }

    fn feat_hypotheses(&self, p: &Value) -> Result<Answer> {
        let ns = names(p);
        let mut ix = ns
            .iter()
            .map(|n| self.open_idx(n))
            .collect::<Result<Vec<_>>>()?;
        let recipe = p["recipe"].as_str().unwrap_or("");
        let r = match ix.first_mut() {
            Some(first) => run::recipe_for_fixed(recipe, first),
            None => run::recipe_from_json(recipe),
        }?;
        let rt = Some(num(&p["parent_rt"])).filter(|t| t.is_finite());
        let mut src = self.feat_stored(&ns)?;
        let h = run::hypotheses_stored(
            &mut ix,
            &mut src,
            p["rules"].as_str().unwrap_or("").as_bytes(),
            p["structure"].as_str().unwrap_or(""),
            p["parent"].as_str().unwrap_or(""),
            rt,
            &r,
        )?;
        let mut o = Out::default();
        o.raw("{\"registry\":")
            .raw(&h.registry.to_json())
            .raw(",\"tried\":")
            .int(i64::from(h.result.tried))
            .raw(",\"found\":")
            .int(i64::from(h.result.found))
            .raw("}");
        self.feat_lock().hypo = Some(h);
        text(o.0)
    }

    fn feat_evidence(&self, p: &Value) -> Result<Answer> {
        let r = run::recipe_from_json(p["recipe"].as_str().unwrap_or(""))?;
        let minutes: Vec<f64> = p["minutes"]
            .as_array()
            .map(|a| a.iter().map(num).collect())
            .unwrap_or_default();
        let (pm, pr) = (num(&p["parent_mz"]), num(&p["parent_rt"]));
        let mut parent = (pm.is_finite() && pr.is_finite()).then_some((pm, pr));
        let mut g = self.feat_lock();
        let (Some(table), Some(h)) = (g.table.as_ref(), g.hypo.as_ref()) else {
            return Err(Error::new("error.featState"));
        };
        // `files` + `parent` (the page's JSON): the parent peak of the aligned table, as the site's worker does (`finder_parent`) before the proofs
        if let (Some(files), Some(par)) = (p["files"].as_str(), p["parent"].as_str()) {
            let m = mzlab_feat::legacy::series::parent(par)
                .map_err(crate::feat_finder::user)?
                .mz;
            parent = mzlab_feat::legacy::parent_peak(files, par, table)
                .map_err(crate::feat_finder::user)?
                .map(|x| (m, x.1));
        }
        let budget = step_budget();
        let mut out = Vec::new();
        run::evidence_to(
            &mut Slice(table),
            table.len() as u64,
            h,
            &minutes,
            parent,
            &r,
            &budget,
            &mut out,
        )?;
        let a = written(&out);
        g.table = Some(out);
        g.dig = None;
        g.lr = None;
        a
    }

    /// `feat/table`: the table held by the last `feat/align` or `feat/evidence`, or one the page holds with `hold` (`feat_held.rs`). `kind` = `view`, `report`, `qc`, `check` (`tabcheck/1`; `polarity`, `options`), `plausible` (`plausible/1`; `options`), `samples`, `export` (`export_kind`; written to a file the page reads with `export_bytes` and drops with `export_drop`, `feat_export.rs`), `ms2`
    /// (`export_kind`, the indexes of `names`) as the Pipeline panel asks of `mzlab-feat-table-wasm`; `bytes` = a piece (`off`, `len`) of the `.mzfeat`.
    fn feat_table(&self, p: &Value) -> Result<Answer> {
        use mzlab_ops::run::table::core as t;
        let s = |k: &str| p[k].as_str().unwrap_or("");
        let kind = s("kind");
        if kind == "samples" {
            return text(t::samples_json(s("files"))?);
        }
        let mut g = self.feat_lock();
        if kind == "export_bytes" || kind == "export_drop" {
            return g.parts.op(kind, p);
        }
        if kind == "hold" {
            return crate::feat_held::hold(&mut g, p);
        }
        // the page names the table it means by its SHA-256: the one of the last step of mzFinder, or one it opened from a file (`feat_held.rs`)
        let FeatState {
            table, parts, held, ..
        } = &mut *g;
        let step = table.as_deref();
        let (table, sha) = crate::feat_held::pick(step, held, s("sha256"))?;
        if kind == "bytes" {
            let (off, len) = (
                p["off"].as_u64().unwrap_or(0) as usize,
                p["len"].as_u64().unwrap_or(0) as usize,
            );
            return Ok(Answer::Bytes(
                table
                    .get(off..off.saturating_add(len).min(table.len()))
                    .unwrap_or_default()
                    .to_vec(),
            ));
        }
        let sha = crate::feat_held::provenance(s("table_sha256"), sha, table);
        let (mut at, size) = (Slice(table), table.len() as u64);
        let pol = p["polarity"].as_i64().unwrap_or(1) as i32;
        text(match kind {
            "view" => t::view_json(&mut at, size, s("samples"), s("spec"))?,
            "report" => t::report_json(&mut at, size, s("samples"), s("spec"), &sha)?,
            "qc" => t::qc_json(&mut at, size, s("samples"), s("spec"))?,
            "tp_table" => t::tp_table_json(&mut at, size, s("samples"), s("spec"))?,
            "diff" => crate::feat_held::diff(table, step, held, p)?,
            "background" => crate::feat_background::text(table, p)?,
            "check" | "plausible" => Self::check_text(kind, &mut at, size, p, pol)?,
            "export" => {
                return parts.write(table, s("samples"), s("spec"), &sha, pol, s("export_kind"))
            }
            "ms2" => {
                let ns = names(p);
                t::ms2_file(
                    &mut at,
                    size,
                    s("samples"),
                    s("spec"),
                    &sha,
                    pol,
                    s("export_kind"),
                    |k| self.open_idx(ns.get(k).map_or("", |n| n.as_str())),
                )?
            }
            "row" | "find_mass" | "slots" | "tags" | "mobility" | "attrib" | "kinetics"
            | "uv_query" | "card" | "card_docs" => super::feat_row::text(kind, &mut at, size, p)?,
            "why" => why::text(&mut at, size, p, |n| self.open_idx(n))?,
            "row_traces" | "row_traces_set" | "row_iso_spectra" => {
                let ns = names(p);
                super::feat_row::traces(kind, &mut at, size, p, |k| {
                    self.open_idx(ns.get(k).map_or("", |n| n.as_str()))
                })?
            }
            _ => return Err(Error::new("rpc.unknown")),
        })
    }

    /// `feat/table` with `kind` = `check`: the `tabcheck/1` of the held table under the view `spec`; `options` is the JSON text of `core::tabcheck_json`. `plausible`: the `plausible/1` read with the `options` text of `plausible::Limits::from_json`.
    fn check_text(kind: &str, at: &mut Slice, size: u64, p: &Value, pol: i32) -> Result<String> {
        if kind == "plausible" {
            return mzlab_ops::run::table::core::plausible_json(
                at,
                size,
                p["options"].as_str().unwrap_or(""),
            );
        }
        let s = |k: &str| p[k].as_str().unwrap_or("");
        mzlab_ops::run::table::core::tabcheck_json(
            at,
            size,
            s("samples"),
            s("spec"),
            pol,
            s("options"),
        )
    }

    /// `feat/interp/build`: the interpretation of the rows of the held table (`interp/1`); the table with its block replaces it. Answers `{bytes, sha256}`; the table it replaces stays held (`feat_held::replace_step`).
    fn feat_interp_build(&self, p: &Value) -> Result<Answer> {
        let s = |k: &str| p[k].as_str().unwrap_or("");
        let ns = names(p);
        let table = self
            .feat_lock()
            .table
            .clone()
            .ok_or_else(|| Error::new("error.featState"))?;
        let infusion = p["infusion"]
            .as_i64()
            .filter(|&k| k >= 0)
            .map(|k| k as usize);
        let mut inf = match infusion {
            Some(k) => Some(self.open_idx(ns.get(k).map_or("", |n| n.as_str()))?),
            None => None,
        };
        let mut out = Vec::new();
        mzlab_feat::interp::run::run_to(
            &mut Slice(&table),
            table.len() as u64,
            s("parent"),
            s("registry"),
            p["polarity"].as_i64().unwrap_or(1).signum() as i8,
            &mut |k| self.open_idx(ns.get(k).map_or("", |n| n.as_str())),
            inf.as_mut(),
            &mut out,
        )?;
        let answer = written(&out)?;
        crate::feat_held::replace_step(&mut self.feat_lock(), out);
        Ok(answer)
    }

    /// `feat/interp/row`: the `interp/1` of row `id` of the held table, `null` when it was not interpreted.
    fn feat_interp_row(&self, p: &Value) -> Result<Answer> {
        let g = self.feat_lock();
        let table = g
            .table
            .as_deref()
            .ok_or_else(|| Error::new("error.featState"))?;
        let id = p["id"].as_u64().unwrap_or(0) as u32;
        let row = mzlab_feat::interp::store::read_row(&mut Slice(table), table.len() as u64, id)?;
        text(row.unwrap_or_else(|| "null".into()))
    }

    /// `feat/polpair`: the proof of the other polarity. `step` = `stash` (keep the table and the files of the run just done) or `pair` (the held table is the run of the
    /// other polarity: pair it with the kept one, `pol` = polarity of the kept run, and hold the kept run again; `params` = the JSON text of the
    /// tolerances, as `mzlab-cli table polpair --set`, absent = defaults). Answers the `polpair/1` text.
    fn feat_polpair(&self, p: &Value) -> Result<Answer> {
        let mut g = self.feat_lock();
        if p["step"].as_str() == Some("stash") {
            g.keep = g.table.clone().map(|t| (t, g.files.clone()));
            return text("null");
        }
        let ((main, files), other) = match (g.keep.take(), g.table.take()) {
            (Some(k), Some(o)) => (k, o),
            (k, o) => {
                g.keep = k;
                g.table = o;
                return Err(Error::new("error.featState"));
            }
        };
        let (pos, neg) = if p["pol"].as_i64().unwrap_or(1) < 0 {
            (&other, &main)
        } else {
            (&main, &other)
        };
        let out = mzlab_feat::polpair::cross_polarity(
            &mut Slice(pos),
            pos.len() as u64,
            &mut Slice(neg),
            neg.len() as u64,
            p["params"].as_str().unwrap_or(""),
        );
        g.table = Some(main);
        g.files = files;
        g.hypo = None;
        text(out?)
    }

    /// The routes of mzFinder (`feat/*`, `finder/*`).
    pub(crate) fn op_feat(&self, op: &str, p: &Value) -> Result<Answer> {
        let r = self.op_feat_job(op, p);
        // the runs that take their time tell the icon when they fail (a probe or a read of the table does not)
        if matches!(
            op,
            "feat/detect" | "feat/align" | "feat/untargeted/detect" | "feat/untargeted/align"
        ) {
            crate::job_signal::note_result(&r);
        }
        r
    }

    fn op_feat_job(&self, op: &str, p: &Value) -> Result<Answer> {
        let _busy = crate::busy::for_op(op); // long calls hold a mark: an app update waits for them
        match op {
            "feat/detect" => self.feat_detect(p),
            "feat/estimate_detect" => self.feat_estimate_detect(p),
            "feat/align" => self.feat_align(p),
            "feat/progress" => crate::feat_progress::route(&self.feat_at),
            "feat/untargeted/detect" => self.feat_unt_detect(p),
            "feat/untargeted/align" => self.feat_unt_align(p),
            "feat/formula_id" => self.feat_formula_id(p),
            "feat/hypotheses" => self.feat_hypotheses(p),
            "feat/evidence" => self.feat_evidence(p),
            "feat/table" => self.feat_table(p),
            "feat/interp/build" => self.feat_interp_build(p),
            "feat/interp/row" => self.feat_interp_row(p),
            "feat/interp/fukui_sites" => crate::feat_fukui_sites::route(p),
            "feat/polpair" => self.feat_polpair(p),
            "feat/version" => text(format!("\"{}\"", mzlab_feat::CRATE_VERSION)),
            "feat/preview" => self.feat_preview(p),
            "feat/estimate" => self.feat_estimate(p),
            "feat/family" => self.feat_family(p),
            "feat/files" => self.feat_files(),
            "feat/import" => self.op_import(p),
            "feat/attributio/annotate" => self.feat_attributio(p),
            "feat/attributio/review" => self.feat_attributio_review(p),
            "feat/attributio/export" => self.feat_attributio_export(p),
            "feat/attributio/ms2" => self.feat_attributio_ms2(p),
            "feat/grafo" => self.op_graph(p),
            "feat/clear" => {
                *self.feat_lock() = FeatState::default();
                text("{}")
            }
            _ => self.op_finder(op, p),
        }
    }
}

pub(crate) fn sha_hex(b: &[u8]) -> String {
    Sha256::digest(b)
        .iter()
        .map(|x| format!("{x:02x}"))
        .collect::<String>()
}

/// `{"bytes", "sha256"}`: what a step that wrote bytes answers (the `.wasm` answers the same).
pub(crate) fn written(b: &[u8]) -> Result<Answer> {
    let mut o = Out::default();
    o.raw("{\"bytes\":")
        .int(b.len() as i64)
        .raw(",\"sha256\":")
        .str(&sha_hex(b))
        .raw("}");
    text(o.0)
}

pub(crate) fn names(p: &Value) -> Vec<String> {
    p["names"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|v| v.as_str().unwrap_or("").to_string())
                .collect()
        })
        .unwrap_or_default()
}

/// A number of the page; `null` and missing are NaN (a control has no time, no parent has no m/z).
fn num(v: &Value) -> f64 {
    v.as_f64().unwrap_or(f64::NAN)
}

/// The results of the steps, by the name of the file (the `.mzfeatf`) or one only (the rest).
/// A held run set aside: its `.mzfeat` and its `.mzfeatf` by file name.
pub(crate) type Kept = (Vec<u8>, HashMap<String, Vec<u8>>);

#[derive(Default)]
pub struct FeatState {
    pub(crate) files: HashMap<String, Vec<u8>>,
    pub(crate) table: Option<Vec<u8>>,
    /// the table and the files of a run set aside while the run of the other polarity is done (`feat/polpair`)
    pub(crate) keep: Option<Kept>,
    pub(crate) hypo: Option<HypoRun>,
    pub(crate) dig: Option<Dig>,
    /// the Dig of a low-resolution series (`finder/lr_dig`); `dig` and `lr` are never both held, and `lr` holds the names of its columns
    pub(crate) lr: Option<(LrDig, Vec<String>)>,
    /// the MSn tree of the standard of the last `finder/dig` (none without an MSn file)
    pub(crate) msn: Option<crate::feat_msn::Msn>,
    /// the files of `feat/table` `export` the page has not read and dropped yet (`feat_export.rs`)
    pub(crate) parts: crate::feat_export::Parts,
    /// the tables the page opened from a file (`feat/table` `hold`)
    pub(crate) held: crate::feat_held::Held,
}

#[cfg(test)]
#[path = "feat_polpair_tests.rs"]
mod polpair_tests;

#[cfg(test)]
mod tests_budget {
    /// The feature steps of the app work within the budget the program chose for this computer, like `mzlab-cli flow run` (not a fixed 1 GB).
    #[test]
    fn a_step_works_within_the_budget_chosen_for_this_computer() {
        let mb = crate::ram::native_budget_mb();
        assert_eq!(
            super::step_budget().cap(),
            mzlab_core::budget::MemBudget::mb(mb).cap()
        );
    }
}
