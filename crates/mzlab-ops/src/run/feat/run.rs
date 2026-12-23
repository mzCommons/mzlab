//! The steps of the pipeline as plain Rust over any `ReadAt`: the bridge (`lib.rs`) gives them JavaScript readers, the native example gives them files, so the
//! `.mzfeat` of the browser and the one of the desktop come from the same code and the same bytes.

#[path = "run_levels.rs"]
mod levels;
#[path = "run_meta.rs"]
pub mod meta;
#[path = "run_preset.rs"]
mod preset;

use super::run_tp::base_params;
use mzlab_core::budget::{MemBudget, WriteAt};
use mzlab_core::elements;
use mzlab_core::error::{Error, Result};
use mzlab_core::idxread::{Index, ReadAt};
use mzlab_core::json::{self, Value};
use mzlab_feat::evid::PointsTable;
use mzlab_feat::facts::{facts_in, FileFacts};
use mzlab_feat::hypo::{generate, HypoParams, Inputs as HypoInputs, Registry, Rules, Structure};
use mzlab_feat::recipe::Recipe;
use mzlab_feat::series::{align_and_fill, analyse_file_with, source_sha256, weak_candidates};
use mzlab_feat::slabs::{align_and_fill_progress, Stored};
use mzlab_feat::spill::Spill;
use mzlab_feat::store::{
    origin_from_meta, read_file, write_file_to, write_table_to, write_table_with_evid, Origin,
    Slice,
};
use mzlab_feat::table::{FileFeatures, RowIdent};
use mzlab_feat::target::{run, TargetParams, TargetResult};
use mzlab_feat::weakfile;

/// Recipe from `{"polarity": 1 | -1 | null, "mode": "ion" | "family"}`; anything else keeps the default of the crate.
pub fn recipe_from_json(text: &str) -> Result<Recipe> {
    recipe_on(text, Recipe::default())
}

/// The layers under `"layers"` of a recipe text, if it has them.
pub(super) fn layers_in(text: &str) -> Result<Option<Vec<Layer>>> {
    if !text.contains("\"layers\"") {
        return Ok(None);
    }
    let v = json::parse(text.as_bytes()).map_err(|_| Error::new("error.badRecipe"))?;
    v.get("layers").map(layers_of).transpose()
}

pub(super) fn apply_layers(r: &mut Recipe, layers: &[Layer]) -> Result<()> {
    for (step, params) in layers {
        mzlab_feat::steps::recipe_map::apply(r, step, params)?;
    }
    Ok(())
}

use levels::recipe_of_layers_levels;
#[cfg(feature = "detect")]
pub(crate) use levels::written_polarity;
pub use levels::{
    recipe_for, recipe_for_detection, recipe_for_estimated, recipe_for_fixed, recipe_of_layers,
    recipe_of_layers_fixed,
};
pub use meta::{with_file_floors, with_file_floors_fixed};
/// The parameters one feature step writes: its id and the (name, value) pairs (`mzlab_core::flow::lineage`).
pub use mzlab_core::flow::Layer;

/// `[{"step": "features.detect", "params": {"min_height": 5e4}}, ...]` as layers; anything else is `error.badRecipe`.
pub fn layers_from_json(text: &str) -> Result<Vec<Layer>> {
    let v = json::parse(text.as_bytes()).map_err(|_| Error::new("error.badRecipe"))?;
    layers_of(&v)
}

fn layers_of(v: &Value) -> Result<Vec<Layer>> {
    let bad = || Error::new("error.badRecipe");
    if !matches!(v, Value::Arr(_)) {
        return Err(bad());
    }
    v.arr()
        .iter()
        .map(|l| {
            let step = l.get("step").and_then(Value::str).ok_or_else(bad)?;
            let params = match l.get("params") {
                Some(Value::Obj(o)) => o.clone(),
                None | Some(Value::Null) => Vec::new(),
                _ => return Err(bad()),
            };
            Ok((step.to_string(), params))
        })
        .collect()
}

pub(super) fn recipe_on(text: &str, base: Recipe) -> Result<Recipe> {
    let v = if text.trim().is_empty() {
        Value::Null
    } else {
        json::parse(text.as_bytes()).map_err(|_| Error::new("error.badRecipe"))?
    };
    let mut r = base;
    r.detect.polarity = match v.get("polarity").and_then(Value::f64) {
        Some(p) if p < 0.0 => Some(-1),
        Some(_) => Some(1),
        None => None,
    };
    preset::named(&mut r, &v)?;
    apply_params(&mut r, &v);
    Ok(r)
}

/// The numbers of the panel "Pipeline" (`floor`, `min_height`, `min_points`, `ppm`, `rt_tol`, `fill`), the choices of the MS2 spectrum of a row
/// (`ms2_spectrum`, `ms2_background`) and the unit-resolution switches (`centroid`, `recenter`, `dedup`); a missing key keeps the default.
fn apply_params(r: &mut Recipe, v: &Value) {
    let num = |k: &str| {
        v.get(k)
            .and_then(Value::f64)
            .filter(|x| x.is_finite() && *x > 0.0)
    };
    if let Some(x) = num("floor") {
        r.detect.floor = x;
        r.fill.floor = x;
        r.floor_basis = None;
    }
    if let Some(x) = num("min_height") {
        r.detect.min_height = x;
        r.min_height_basis = None;
    }
    if let Some(x) = num("min_points") {
        r.detect.min_points = x as u32;
        r.fill.min_points = x as usize;
    }
    if let Some(x) = num("ppm").filter(|_| r.align.ion.ppm > 0.0) {
        r.align.ion.ppm = x;
        r.fill.ppm = x;
    }
    if let Some(x) = num("rt_tol") {
        r.align.ion.rt_gap = x;
        r.fill.rt_tol = x;
    }
    if let Some(b) = v.get("fill").and_then(Value::bool) {
        r.fill_gaps = b;
    }
    r.screen.read_json(v);
    r.ms2.consensus = v.get("ms2_spectrum").and_then(Value::str) == Some("consensus");
    r.ms2.background = v.get("ms2_background").and_then(Value::bool) == Some(true);
}

/// The file a detection writes in the meta: its name and, for an index made from a copy (`spectra.centroid`), the SHA-256 of the file before it (empty: no
/// copy, or not known). A plain name is a file that is no copy.
#[derive(Clone, Copy)]
pub struct Source<'a> {
    pub name: &'a str,
    pub original: &'a str,
}

impl<'a, S: AsRef<str> + ?Sized> From<&'a S> for Source<'a> {
    fn from(name: &'a S) -> Self {
        Source {
            name: name.as_ref(),
            original: "",
        }
    }
}

/// Layer L1-L3 of one file written to `sink`: the `.mzfeatf` (the name and SHA-256 of the source go in the meta; no times, so the bytes repeat).
pub fn detect_to<'a, R: ReadAt, W: WriteAt>(
    index: &mut Index<R>,
    source: impl Into<Source<'a>>,
    r: &Recipe,
    sink: &mut W,
) -> Result<()> {
    detect_to_with(index, source, r, sink, &mut |_, _| {})
}

/// `detect_to` telling `progress(done, total)` how far the detection is; the bytes written are the same with any `progress`.
pub fn detect_to_with<'a, R: ReadAt, W: WriteAt>(
    index: &mut Index<R>,
    source: impl Into<Source<'a>>,
    r: &Recipe,
    sink: &mut W,
    progress: &mut dyn FnMut(usize, usize),
) -> Result<()> {
    let f = analyse_file_with(index, r, progress)?;
    let s: Source = source.into();
    let o = Origin::of_file(s.name, source_sha256(index), s.original);
    write_file_to(sink, &f, r, &o)
}

/// Layer L1-L3 of one file: the `.mzfeatf` bytes.
pub fn detect<'a, R: ReadAt>(
    index: &mut Index<R>,
    source: impl Into<Source<'a>>,
    r: &Recipe,
) -> Result<Vec<u8>> {
    let mut v = Vec::new();
    detect_to(index, source, r, &mut v)?;
    Ok(v)
}

/// The weak candidates of one file as `weakfile` bytes, to store beside its `.mzfeatf`: the alignment of the series reads them instead of detecting the
/// file again (the same table, whatever makes it).
pub fn detect_weak<R: ReadAt>(index: &mut Index<R>, r: &Recipe) -> Result<Vec<u8>> {
    let weak = mzlab_feat::prof::time("detect: weak candidates", || weak_candidates(index, r))?;
    Ok(weakfile::to_bytes(&weak, &r.weak_hash()))
}

/// The per-file tables and the origin of a list of `.mzfeatf` (name and SHA-256 from their meta).
pub fn read_files<B: AsRef<[u8]>>(
    files: impl IntoIterator<Item = B>,
) -> Result<(Vec<FileFeatures>, Origin)> {
    let (mut out, mut origin) = (Vec::new(), Origin::default());
    for b in files {
        let (f, meta) = read_file(b.as_ref())?;
        origin.add_inputs(origin_from_meta(&meta));
        out.push(f);
    }
    Ok((out, origin))
}

/// Alignment and gap filling of a series: the `.mzfeat` bytes with an empty `evid` section. `open(k)` gives the index of file `k`.
pub fn align<R: ReadAt>(
    feats: &[FileFeatures],
    origin: &Origin,
    r: &Recipe,
    mut open: impl FnMut(usize) -> Result<Index<R>>,
) -> Result<Vec<u8>> {
    let origin = Origin {
        facts: facts_of(feats.len(), r.detect.polarity, &mut open)?,
        ..origin.clone()
    };
    let r = &mzlab_feat::mztol::resolved_tables(feats, r)?;
    let (table, _) = align_and_fill(feats, r, open)?;
    Ok(write_table_with_evid(&table, r, &origin, &[]))
}

/// How each of the `n` inputs was acquired in the scans of `polarity`, read from its index.
fn facts_of<R: ReadAt>(
    n: usize,
    polarity: Option<i8>,
    open: &mut impl FnMut(usize) -> Result<Index<R>>,
) -> Result<Vec<FileFacts>> {
    (0..n).map(|k| Ok(facts_in(&open(k)?, polarity))).collect()
}

/// The origin (name and SHA-256 of every input) of a stored series, from the meta of its files.
pub fn origin_of(src: &mut dyn Stored) -> Result<Origin> {
    let mut origin = Origin::default();
    for k in 0..src.count() {
        let (meta, _) = mzlab_feat::slabs::meta_rows_of(src, k)?;
        origin.add_inputs(origin_from_meta(&meta));
    }
    Ok(origin)
}

/// Alignment and gap filling of a stored series under `budget`, written to `sink` as the `.mzfeat` with an empty `evid` section. The same bytes as
/// `align` whatever the budget (in memory, in slabs of m/z) or an orderly `error.memoryBudget`.
pub fn align_to<R: ReadAt, W: WriteAt>(
    src: &mut dyn Stored,
    budget: &MemBudget,
    r: &Recipe,
    open: impl FnMut(usize) -> Result<Index<R>>,
    sink: &mut W,
) -> Result<()> {
    align_to_spilling(src, budget, r, None, open, sink, None, None, &mut |_, _| {})
}

/// `align_to` with a `Spill` for the weak tables of the files (the page keeps them outside the memory of the module) and the `facts` of the
/// files when the caller has them (`series_js::series_recipe`), so their scan tables are not parsed again for them; `fill` opens a file for the gap
/// filling in place of `open`; `progress(done, total)` as `slabs::align_and_fill_progress` tells it (the same bytes with any `progress` or `fill`).
#[allow(clippy::too_many_arguments)]
pub fn align_to_spilling<R: ReadAt, W: WriteAt>(
    src: &mut dyn Stored,
    budget: &MemBudget,
    r: &Recipe,
    facts: Option<Vec<FileFacts>>,
    mut open: impl FnMut(usize) -> Result<Index<R>>,
    sink: &mut W,
    spill: Option<&mut dyn Spill>,
    fill: Option<&mzlab_feat::series::FillOpen<R>>,
    progress: &mut dyn FnMut(usize, usize),
) -> Result<()> {
    let mut origin = origin_of(src)?;
    origin.facts = match facts {
        Some(f) => f,
        None => facts_of(src.count(), r.detect.polarity, &mut open)?,
    };
    let r = &mzlab_feat::mztol::resolved(src, r.clone())?;
    let (table, _) = align_and_fill_progress(src, budget, r, open, spill, fill, progress)?;
    write_table_to(sink, &table, r, &origin, &mut (&[][..]))
}

mod par;
pub use par::{align_to_par, align_to_par_progress};

/// What the targeted pass leaves for the proofs: the registry of the hypotheses with their outcomes and the rows found.
pub struct HypoRun {
    pub registry: Registry,
    pub result: TargetResult,
    /// The rules as read (bytes of the file) and the profile chosen: the proofs look for their differences of mass among the rows (`tp::network`).
    pub rules_src: Vec<u8>,
    pub profile: Option<String>,
    /// Neutral formula of the parent: the formula candidates of the rows formed and not explained start from it (empty = none).
    pub parent: String,
}

impl HypoRun {
    /// The rules of the run, parsed again from their bytes; None when the run has none.
    pub fn rules(&self) -> Result<Option<Rules>> {
        if self.rules_src.is_empty() {
            return Ok(None);
        }
        Rules::parse_profile(&self.rules_src, self.profile.as_deref()).map(Some)
    }
}

/// Offset of the calibration of a unit-resolution instrument, measured on the parent (0 when the parent is not seen or the formula is not valid).
fn parent_offset(
    feats: &[&FileFeatures],
    parent: &str,
    (polarity, adduct): (i8, Option<&str>),
    rt: Option<f64>,
) -> f64 {
    let adduct = adduct.unwrap_or(if polarity < 0 { "[M-H]-" } else { "[M+H]+" });
    elements::parse_formula(parent)
        .ok()
        .and_then(|f| elements::ion_mz(elements::mass(&f), adduct))
        .and_then(|mz| mzlab_feat::target::offset::estimate(feats, mz, rt))
        .unwrap_or(0.0)
}

/// The registry of the hypotheses of the parent (rules as the bytes of `regole_tp_3.json`; `structure` is the `grafo/1` JSON of its SMILES, or empty) and
/// the parameters of the targeted pass. `imported`: the compounds of the imported lists (`hypo::biot`) the registry was made with.
fn hypotheses_setup(
    rules: &[u8],
    structure: &str,
    parent: &str,
    parent_rt: Option<f64>,
    hp: &HypoParams,
    imported: &[mzlab_feat::hypo::Imported],
) -> Result<(Registry, TargetParams, Option<String>)> {
    let (polarity, unit) = (hp.polarity, hp.nominal);
    let st = Structure::parse(structure)?;
    st.check_parent(parent)?;
    let hp = &st.ion_params(hp)?;
    let inp = HypoInputs {
        parent,
        suspects: None,
        families: &[],
        imported,
        fragments: &st.fragments,
        groups: st.groups.as_deref(),
    };
    let registry = generate(
        &Rules::parse_profile(rules, st.profile.as_deref())?,
        &inp,
        hp,
    )?;
    let tp = TargetParams {
        polarity,
        parent_rt,
        ..if unit {
            TargetParams::lr(mzlab_feat::trace::FLOOR)
        } else {
            TargetParams::default()
        }
    };
    Ok((registry, tp, st.profile))
}

/// Hypotheses of the parent searched in every file. `parent_rt` narrows the windows of RT.
pub fn hypotheses<R: ReadAt>(
    indexes: &mut [Index<R>],
    feats: &[&FileFeatures],
    rules: &[u8],
    structure: &str,
    parent: &str,
    parent_rt: Option<f64>,
    r: &Recipe,
) -> Result<HypoRun> {
    let (mut registry, mut tp, profile) =
        hypotheses_setup(rules, structure, parent, parent_rt, &base_params(r), &[])?;
    if r.align.ion.ppm < 0.0 {
        let own = Structure::parse(structure)?
            .ion_params(&base_params(r))?
            .adduct;
        tp.mz_offset = parent_offset(feats, parent, (tp.polarity, own), parent_rt);
    }
    let result = run(indexes, feats, &mut registry, &tp)?;
    Ok(HypoRun {
        registry,
        result,
        rules_src: rules.to_vec(),
        profile,
        parent: parent.to_string(),
    })
}

/// `hypotheses` with the detection tables read from the stored files one at a time.
pub fn hypotheses_stored<R: ReadAt>(
    indexes: &mut [Index<R>],
    src: &mut dyn Stored,
    rules: &[u8],
    structure: &str,
    parent: &str,
    parent_rt: Option<f64>,
    r: &Recipe,
) -> Result<HypoRun> {
    let hp = base_params(r);
    hypotheses_stored_with(indexes, src, rules, structure, parent, parent_rt, &hp, &[])
}

/// `hypotheses_stored` under `hp` and the `imported` compounds (a `tp.generate` with steps, cap, log or lists set); `hp.nominal` is the unit resolution.
#[allow(clippy::too_many_arguments)]
pub fn hypotheses_stored_with<R: ReadAt>(
    indexes: &mut [Index<R>],
    src: &mut dyn Stored,
    rules: &[u8],
    structure: &str,
    parent: &str,
    parent_rt: Option<f64>,
    hp: &HypoParams,
    imported: &[mzlab_feat::hypo::Imported],
) -> Result<HypoRun> {
    let (mut registry, mut tp, profile) =
        hypotheses_setup(rules, structure, parent, parent_rt, hp, imported)?;
    let n = indexes.len().min(src.count());
    let mut load = |k: usize| Ok(read_file(&src.bytes(k)?)?.0);
    if hp.nominal {
        let feats = (0..n).map(&mut load).collect::<Result<Vec<_>>>()?;
        let refs: Vec<&FileFeatures> = feats.iter().collect();
        let own = Structure::parse(structure)?.ion_params(hp)?.adduct;
        tp.mz_offset = parent_offset(&refs, parent, (hp.polarity, own), parent_rt);
    }
    let result = mzlab_feat::target::run_loading(indexes, n, &mut load, &mut registry, &tp)?;
    Ok(HypoRun {
        registry,
        result,
        rules_src: rules.to_vec(),
        profile,
        parent: parent.to_string(),
    })
}

/// Bytes of the memory that an identity of the graph takes while the graph is built whole (its proofs, members and arcs), for the estimate.
pub(crate) const IDENTITY_BYTES: usize = 2400;

/// Graph of the proofs on the table of a series (`.mzfeat` bytes): `minutes[k]` is the treatment time of file `k` (NaN = a control).
/// Returns the same table with the `evid/1` document in its `evid` section. The family arcs are not stored in the files, so the graph has none.
pub fn evidence(
    table_bytes: &[u8],
    hypo: &HypoRun,
    minutes: &[f64],
    parent: Option<(f64, f64)>,
    r: &Recipe,
) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    let budget = MemBudget::mb(mzlab_core::budget::NATIVE_BUDGET_MB as f64);
    let mut at = Slice(table_bytes);
    let size = table_bytes.len() as u64;
    evidence_to(&mut at, size, hypo, minutes, parent, r, &budget, &mut out)?;
    Ok(out)
}

/// True when the recipe in the meta of the table is the unit-resolution one.
pub(crate) fn is_unit(meta: &Value) -> bool {
    meta.get("recipe")
        .and_then(Value::str)
        .is_some_and(mzlab_feat::recipe::is_unit_text)
}

/// Computes the identity columns of the table and gives the table of points: the unit-resolution one (windows in Da) when the recipe in the meta says so.
pub(crate) fn points_and_identity(
    aligned: &mut mzlab_feat::table::Aligned,
    hypo: &HypoRun,
    meta: &Value,
) -> Result<PointsTable> {
    let unit = is_unit(meta);
    let win = if unit {
        mzlab_feat::axis::da(mzlab_feat::axis::LR_TOL)
    } else {
        mzlab_feat::evid::HYPOTHESIS_PPM
    };
    aligned.ident = RowIdent::compute_in(aligned, &hypo.registry.hyps, hypo.registry.polarity, win);
    let points = PointsTable::bundled()?;
    Ok(if unit { points.with_unit() } else { points })
}

/// `evidence` over a table read by offsets and an output written to `sink`. The graph is built whole and written when its estimate fits in half of the
/// budget; else its identities are made twice, once for the order and the length, once for the bytes (`GraphStream`), and only one is held. Same bytes.
#[allow(clippy::too_many_arguments)]
pub fn evidence_to<R: ReadAt, W: WriteAt>(
    table: &mut R,
    size: u64,
    hypo: &HypoRun,
    minutes: &[f64],
    parent: Option<(f64, f64)>,
    r: &Recipe,
    budget: &MemBudget,
    sink: &mut W,
) -> Result<()> {
    evidence_roles_to(table, size, hypo, minutes, None, parent, r, budget, sink)
}

pub use super::run_evid::{evidence_roles_to, evidence_sources_to, RowSources};

/// Preview of one file (see `mzlab_feat::params`): the floor of the recipe is used if it was given, else the one estimated from the intensities.
pub fn preview<R: ReadAt>(index: &mut Index<R>, r: &Recipe, floor_given: bool) -> Result<String> {
    let mut p = r.detect.clone();
    if !floor_given && let Some(si) = index.survey_of(p.polarity) {
        let h = mzlab_feat::params::intensity_hist(index, si)?;
        if let Some(n) = mzlab_feat::params_height::noise_of(index, si, &h)? {
            p.floor = n.floor;
        }
    }
    mzlab_feat::params::preview(index, &p)
}

/// True if the recipe text names a `floor` (else the preview estimates it).
pub fn floor_given(text: &str) -> bool {
    json::parse(text.as_bytes()).is_ok_and(|v| v.get("floor").and_then(Value::f64).is_some())
}
