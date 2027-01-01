//! What a feature step of the Flow says of itself besides its bytes: the recipe it runs with (the one of the panel on the profile of the first file, then the
//! values the plan writes) and the values it estimated, with their proofs. `flow run` and the browser (`job_meta`) both ask it, so the record of a run
//! (`prov/1`) names the same estimates in both. The lineage it reads comes from `mzlab_core::flow::lineage` (the `rotte` `.wasm` in the browser). Used by
//! `mzlab-cli` (`flow_base.rs`) and the feature `.wasm` (`flow_job_meta`).

use super::{recipe_for_detection, recipe_of_layers};
use mzlab_core::budget::MemBudget;
use mzlab_core::error::{Error, Result};
use mzlab_core::flow::{lineage_from_text, value_text, Job, Layer};
use mzlab_core::idxread::{Index, ReadAt};
use mzlab_core::json::{Out, Value};
use mzlab_feat::lrscreen;
use mzlab_feat::recipe::Recipe;
use mzlab_feat::slabs::{dropped_lobes, rows_of, stima, warp_map_stored, Stored};
use mzlab_feat::steps::recipe_map;

/// Gives `r`, the recipe of the first file of a unit-resolution series, the gap-filling floor each of the `n` files estimates on its own (`recipe_of_layers`
/// on file `k`), so that the gap filling of a file reads the floor that its detection read. The files of a series with one estimate, and the high-resolution
/// ones (no floor of their own), leave `r` as it is, bytes included.
pub fn with_file_floors<R: ReadAt>(
    r: &mut Recipe,
    n: usize,
    open: impl FnMut(usize) -> Result<Index<R>>,
    layers: &[Layer],
) -> Result<()> {
    file_floors(r, n, open, layers, true)
}

/// `with_file_floors` for a recipe with the constants of the unit profile (`recipe_of_layers_fixed`).
pub fn with_file_floors_fixed<R: ReadAt>(
    r: &mut Recipe,
    n: usize,
    open: impl FnMut(usize) -> Result<Index<R>>,
    layers: &[Layer],
) -> Result<()> {
    file_floors(r, n, open, layers, false)
}

fn file_floors<R: ReadAt>(
    r: &mut Recipe,
    n: usize,
    mut open: impl FnMut(usize) -> Result<Index<R>>,
    layers: &[Layer],
    measured: bool,
) -> Result<()> {
    if n < 2 || !(r.detect.axis.is_da() || r.floor_basis.is_some()) {
        return Ok(());
    }
    let own = (0..n)
        .map(|k| super::recipe_of_layers_levels(&mut open(k)?, layers, measured))
        .collect::<Result<Vec<Recipe>>>()?;
    r.screen.set_file_levels(own);
    Ok(())
}

pub use mzlab_core::flow::{job_layers_text, job_lineage_text, written};

/// A value the plan leaves out: name, value, proof.
pub type Estimate = (String, Value, Value);

/// The recipe of `job`: `base` with what the plan writes, and the values the plan leaves out that differ from the canonical ones (the estimates).
pub fn recipe(job: &Job, base: Recipe) -> Result<(Recipe, Vec<Estimate>)> {
    recipe_adjusted(job, base, Ok)
}

/// `recipe`, with `adjust` applied to the recipe the plan wrote before the estimates are read from it: what a file adjusts (`lrscreen::adjusted` on a profile
/// unit-resolution file: floor, axis) is then what the record names, not the value before the adjustment.
pub fn recipe_adjusted(
    job: &Job,
    base: Recipe,
    adjust: impl FnOnce(Recipe) -> Result<Recipe>,
) -> Result<(Recipe, Vec<Estimate>)> {
    let r = &job.resolved;
    let w = written(job);
    recipe_of(job.step.id, &w, (&r.params, &r.noresult), base, adjust)
}

/// What a value the plan leaves out was measured on, as (profile, noise lump): a detection reads its own file, an alignment or a gap filling the first file
/// of the series. Static texts: no formatting code in the `.wasm`.
fn measured_on(step: &str) -> (&'static str, &'static str) {
    if step == "features.detect" {
        (
            "profile of the file it detects",
            "noise lump of the intensities of the file it detects",
        )
    } else {
        (
            "profile of the first file of the series",
            "noise lump of the intensities of the first file of the series",
        )
    }
}

/// Two decimals, for a proof.
fn two_decimals(x: f64) -> f64 {
    (x * 100.0).round() / 100.0
}

/// What a value the plan leaves out is estimated from: the noise lump of the file (`lump`) for a measured floor or minimum height, else its profile (`proof`).
fn proof_of(k: &str, base: &Recipe, proof: &Value, lump: &str) -> Value {
    let basis = || ("basis".to_string(), Value::Str(lump.into()));
    let num = |k: &str, v: f64| (k.to_string(), Value::Num(v));
    if matches!(k, "ppm" | "max_ppm_span")
        && let Some(m) = &base.mz_basis
    {
        return m.proof();
    }
    if let ("mz_tol", Some((sigma, n))) = (k, base.mz_tol_basis) {
        return Value::Obj(vec![
            (
                "basis".into(),
                Value::Str("scatter of the weak centroids of the ions the detection keeps".into()),
            ),
            num("sigma_ppm", two_decimals(sigma)),
            num("centroids", n as f64),
        ]);
    }
    match (k, base.min_height_basis, base.floor_basis) {
        ("floor", _, Some((mode, sigma, sigmas))) => Value::Obj(vec![
            basis(),
            num("sigmas", sigmas),
            num("mode", mode),
            num("sigma", sigma),
        ]),
        ("min_height", Some((mode, sigma)), _) => {
            use mzlab_feat::params_height::{MIN_HEIGHT_FACTOR, UNIT_HEIGHT_FACTOR};
            let f = if base.detect.axis.is_da() {
                UNIT_HEIGHT_FACTOR
            } else {
                MIN_HEIGHT_FACTOR
            };
            Value::Obj(vec![
                basis(),
                num("factor", f),
                num("mode", mode),
                num("sigma", sigma),
            ])
        }
        _ => proof.clone(),
    }
}

/// `recipe` of a step `step` with what the plan writes `w`, its canonical values and the names that do not change the result.
fn recipe_of(
    step: &str,
    w: &[(String, Value)],
    (resolved, noresult): (&[(String, Value)], &[String]),
    mut base: Recipe,
    adjust: impl FnOnce(Recipe) -> Result<Recipe>,
) -> Result<(Recipe, Vec<Estimate>)> {
    recipe_map::apply(&mut base, step, w)?;
    let mut base = adjust(base)?;
    // a floor the plan writes is the floor of every file
    if step == "features.gapfill" && w.iter().any(|x| x.0 == "floor") {
        base.screen.file_floors.clear();
    }
    let (profile, lump) = measured_on(step);
    let proof = Value::Str(profile.into());
    let mut estimates: Vec<Estimate> = recipe_map::values(&base, step)
        .into_iter()
        .filter(|(k, v)| {
            !w.iter().any(|x| x.0 == *k)
                && !noresult.contains(k)
                && resolved.iter().find(|x| x.0 == *k).map(|x| &x.1) != Some(v)
        })
        .map(|(k, v)| {
            let why = proof_of(&k, &base, &proof, lump);
            (k, v, why)
        })
        .collect();
    if step == "features.gapfill" && !base.screen.file_floors.is_empty() {
        // the files of the series estimated different floors: each one fills at its own, and the record lists them in the order of the series
        let why = Value::Obj(vec![
            (
                "basis".into(),
                Value::Str(
                    "profile floor of each file of the series, as its detection read it".into(),
                ),
            ),
            (
                "files".into(),
                Value::Arr(
                    base.screen
                        .file_floors
                        .iter()
                        .map(|&f| Value::Num(f))
                        .collect(),
                ),
            ),
        ]);
        estimates.retain(|e| e.0 != "floor");
        estimates.push(("floor".into(), Value::Num(base.fill.floor), why));
    }
    Ok((base, estimates))
}

/// What a job says of itself: the values it estimated and, for the alignment and the gap filling, the memory it asks for and the way it takes.
pub struct Meta {
    pub estimates: Vec<Estimate>,
    pub mem: Option<(f64, &'static str)>,
    /// The preset the files decided (`lr` for a detection on unit-resolution files), as `flow run` records it.
    pub preset: Option<&'static str>,
    /// What an alignment or a gap filling says of its series (`lobes_note`), the `file` of its record.
    pub file: Option<Value>,
    /// The `warn.*` keys of the series (`warn.feat.rtwarp.*`), as `flow run` records them for the step.
    pub warnings: Vec<String>,
}

/// The note of an alignment that drops side lobes, `{"side_lobes_dropped": [rows per file, in series order]}` (`slabs::dropped_lobes`); `None` when it drops
/// none, so a unit-resolution or time-of-flight series records nothing new. `flow run` and the page record it as the `file` of the step.
pub fn lobes_note(src: &mut dyn Stored, recipe: &Recipe) -> Result<Option<Value>> {
    let Some(n) = dropped_lobes(src, recipe)?.filter(|n| n.iter().any(|&x| x > 0)) else {
        return Ok(None);
    };
    let counts = n.iter().map(|&x| Value::Num(x as f64)).collect();
    Ok(Some(Value::Obj(vec![(
        "side_lobes_dropped".to_string(),
        Value::Arr(counts),
    )])))
}

/// What the record says of the RT correction of a series (`rt_warp` other than `off`): `{"rt_warp":{method, state, anchors, files, active_files,
/// per_file}}`, `state` = `applied` or `off`; when it is off the key `warn.feat.rtwarp.noAnchors` (fewer than 3 anchors) or
/// `warn.feat.rtwarp.oneRt` (anchors enough, all at one RT). `None` when the recipe asks
/// for no correction, or the series cannot be read for it. Files that count are the ones with a feature near the batch's own height (blanks do not);
/// `per_file` is the anchors each file shows.
pub fn rt_warp_note(
    src: &mut dyn Stored,
    recipe: &Recipe,
    budget_mb: f64,
) -> Option<(Value, Option<&'static str>)> {
    let budget = MemBudget::mb(budget_mb.max(64.0));
    let map = warp_map_stored(src, &budget, recipe).ok().flatten()?;
    let on = map.ok();
    let num = |x: usize| Value::Num(x as f64);
    let note = Value::Obj(vec![(
        "rt_warp".to_string(),
        Value::Obj(vec![
            (
                "method".into(),
                Value::Str(recipe.align.warp.method.name().into()),
            ),
            (
                "state".into(),
                Value::Str(if on { "applied" } else { "off" }.into()),
            ),
            ("anchors".into(), num(map.n_anchors)),
            ("files".into(), num(map.n_files)),
            ("active_files".into(), num(map.n_active)),
            (
                "per_file".into(),
                Value::Arr(map.per_file.iter().map(|&n| num(n)).collect()),
            ),
        ]),
    )]);
    let warn = if on {
        None
    } else if map.flat() {
        Some("warn.feat.rtwarp.oneRt")
    } else {
        Some("warn.feat.rtwarp.noAnchors")
    };
    Some((note, warn))
}

/// With correction off, estimate the spread of file shifts at the middle of the anchor range.
/// This is a diagnostic only. Do not change alignment, fail the run on a tight budget or
/// extrapolate a shift for files with fewer than three shared anchors.
fn drift_note(src: &mut dyn Stored, recipe: &Recipe, budget_mb: f64) -> Option<Value> {
    if recipe.fill_gaps || src.count() < 2 || recipe.align.warp.on() || recipe.join.is_some() {
        return None;
    }
    let mut probe = recipe.clone();
    probe.align.warp.method = mzlab_feat::rtwarp::Method::Piecewise;
    let budget = MemBudget::mb(budget_mb.max(64.0));
    let map = warp_map_stored(src, &budget, &probe).ok().flatten()?;
    if !map.ok() || map.n_active < 2 {
        return None;
    }
    let rt = (map.grid.first()? + map.grid.last()?) / 2.0;
    let mut shifts = map
        .per_file
        .iter()
        .enumerate()
        .filter(|(_, n)| **n >= 3)
        .map(|(k, _)| map.at(k, rt))
        .filter(|x| x.is_finite());
    let first = shifts.next()?;
    let (low, high) = shifts.fold((first, first), |(lo, hi), x| (lo.min(x), hi.max(x)));
    let span = high - low;
    let gap = recipe.align.ion.rt_gap;
    if span <= 0.0 || span < gap {
        return None;
    }
    Some(Value::Obj(vec![
        ("span_min".into(), Value::Num(span)),
        ("at_min".into(), Value::Num(rt)),
        ("gap_min".into(), Value::Num(gap)),
        ("anchors".into(), Value::Num(map.n_anchors as f64)),
    ]))
}

/// The files too far apart in RT for one table (`rtfar`): `{"file","reference"` (1-based)`,"far","shared","limit_min"}`. A tight budget says nothing.
fn far_note(src: &mut dyn Stored, recipe: &Recipe, budget_mb: f64) -> Option<Value> {
    let budget = MemBudget::mb(budget_mb.max(64.0));
    let f = mzlab_feat::rtfar::far_files(src, &budget, recipe)
        .ok()
        .flatten()?;
    let num = |x: usize| Value::Num(x as f64);
    Some(Value::Obj(vec![
        ("file".into(), num(f.file + 1)),
        ("reference".into(), num(f.reference + 1)),
        ("far".into(), num(f.far)),
        ("shared".into(), num(f.shared)),
        ("limit_min".into(), Value::Num(f.limit)),
    ]))
}

/// The notes of a series in one object, the `file` of its record: what the correction of RT did and the side lobes dropped.
pub fn series_note(
    src: &mut dyn Stored,
    recipe: &Recipe,
    budget_mb: f64,
) -> Result<(Option<Value>, Vec<String>)> {
    let mut items = Vec::new();
    if let Some(Value::Obj(kv)) = lobes_note(src, recipe)? {
        items.extend(kv);
    }
    let mut warnings = Vec::new();
    if let Some(far) = far_note(src, recipe, budget_mb) {
        items.push(("rt_far".into(), far));
        warnings.push("warn.feat.rtfar".into());
    }
    if let Some((Value::Obj(kv), warn)) = rt_warp_note(src, recipe, budget_mb) {
        items.extend(kv);
        warnings.extend(warn.map(String::from));
    } else if let Some(drift) = drift_note(src, recipe, budget_mb) {
        items.push(("rt_drift".into(), drift));
    }
    Ok(((!items.is_empty()).then_some(Value::Obj(items)), warnings))
}

/// The meta of the job of `lineage` (the text of `job_lineage_text`): `own` is the index of the file a detection is about, `first` the first index of the series,
/// `stored` the `.mzfeatf` an alignment reads; `budget_mb` the memory of the alignment. The same recipe as `flow run` builds (`recipe`), so the same estimates
/// and memory.
pub fn job_meta<R: ReadAt>(
    lineage: &str,
    indexes: (&mut Index<R>, &mut Index<R>),
    stored: Option<&mut dyn Stored>,
    budget_mb: f64,
) -> Result<Meta> {
    job_meta_series(
        lineage,
        indexes,
        (0, |_| Err(Error::new("error.badIndex"))),
        stored,
        budget_mb,
    )
}

/// `job_meta` of a step of the alignment on a series of `n` files that `open(k)` gives (the indexes of the files its `.mzfeatf` were detected on), so that
/// the floor each file estimated is in the recipe and in the record, as `flow run` writes it (`with_file_floors`).
pub fn job_meta_series<R: ReadAt>(
    lineage: &str,
    (first, own): (&mut Index<R>, &mut Index<R>),
    (n, open): (usize, impl FnMut(usize) -> Result<Index<R>>),
    stored: Option<&mut dyn Stored>,
    budget_mb: f64,
) -> Result<Meta> {
    let l = lineage_from_text(lineage)?;
    #[cfg(feature = "detect")]
    if l.step == "features.estimate" {
        return Ok(Meta {
            estimates: crate::run::feat::run_estimate::decided_of(own, &l.params)?,
            mem: None,
            preset: None,
            file: None,
            warnings: Vec::new(),
        });
    }
    let detect = l.step == "features.detect";
    let base = if detect {
        recipe_for_detection(&l.params, own)?
    } else {
        let mut r = recipe_of_layers(first, &l.layers)?;
        with_file_floors(&mut r, n, open, &l.layers)?;
        r
    };
    let mut stored = stored;
    // a detection reads the floor and the axis its file adjusts (`lrscreen::adjusted`), an alignment the m/z tolerances its files give (`mztol`), as `flow run`
    let adjust = |r| match (detect, stored.as_deref_mut()) {
        (true, _) => lrscreen::adjusted(own, r),
        (false, Some(src)) => mzlab_feat::mztol::resolved(src, r),
        (false, None) => Ok(r),
    };
    let (mut recipe, estimates) =
        recipe_of(&l.step, &l.params, (&l.resolved, &l.noresult), base, adjust)?;
    recipe.fill_gaps = l.step == "features.gapfill";
    let (mem, file, warnings) = match stored {
        Some(src) if !detect => {
            let way = stima(&rows_of(src)?, &recipe, (budget_mb * 1048576.0) as usize);
            let mem = (way.bytes as f64 / 1048576.0, way.via.name());
            let (file, warnings) = series_note(src, &recipe, budget_mb)?;
            (Some(mem), file, warnings)
        }
        _ => (None, None, Vec::new()),
    };
    let preset = (detect && recipe.detect.axis.is_da()).then_some("lr");
    Ok(Meta {
        estimates,
        mem,
        preset,
        file,
        warnings,
    })
}

/// A sink that keeps nothing: `Hashing` over it only hashes what passes.
struct Discard;

impl mzlab_core::budget::WriteAt for Discard {
    fn write_at(&mut self, _off: u64, _data: &[u8]) -> Result<()> {
        Ok(())
    }
}

/// SHA-256 (hex) of the `size` bytes `r` holds, read in pieces of 1 MiB so that a big index is never loaded whole (the browser hashes the files of a run this way).
pub fn file_sha<R: ReadAt>(r: &mut R, size: u64) -> Result<String> {
    use mzlab_core::budget::{Hashing, WriteAt};
    let (mut out, mut buf, mut at) = (Hashing::new(Discard), vec![0u8; 1 << 20], 0u64);
    while at < size {
        let n = (size - at).min(buf.len() as u64) as usize;
        r.read_at(at, &mut buf[..n])?;
        out.write_at(at, &buf[..n])?;
        at += n as u64;
    }
    Ok(out.finish().2)
}

/// `job_meta` as JSON: `{"estimates":[{"name","value","proof"}],"mem":{"mb","via"}|null,"preset":"lr"?,"file":{...}?}`.
pub fn meta_json(m: &Meta) -> String {
    let mut o = Out::default();
    o.raw("{\"estimates\":[");
    for (i, (name, value, proof)) in m.estimates.iter().enumerate() {
        o.raw(if i > 0 { "," } else { "" })
            .raw("{\"name\":")
            .str(name);
        o.raw(",\"value\":").raw(&value_text(value));
        o.raw(",\"proof\":").raw(&value_text(proof)).raw("}");
    }
    o.raw("],\"mem\":");
    match m.mem {
        Some((mb, via)) => o.raw("{\"mb\":").num(mb).raw(",\"via\":").str(via).raw("}"),
        None => o.raw("null"),
    };
    if let Some(p) = m.preset {
        o.raw(",\"preset\":").str(p);
    }
    if let Some(f) = &m.file {
        o.raw(",\"file\":").raw(&value_text(f));
    }
    if !m.warnings.is_empty() {
        o.raw(",\"warnings\":[");
        for (i, w) in m.warnings.iter().enumerate() {
            o.raw(if i > 0 { "," } else { "" }).str(w);
        }
        o.raw("]");
    }
    o.raw("}").0.clone()
}

#[cfg(test)]
#[path = "run_meta_tests.rs"]
mod tests;
