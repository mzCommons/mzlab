//! Untargeted screening at unit resolution across samples: the three switches of the recipe (`centroid` of `features.detect`, `recenter` of
//! `features.align`, `dedup` of `features.gapfill`), the decision to centroid a file, and the evidence the steps leave for a report. `recenter` and
//! `dedup` act only on the unit axis; `centroid` also on a high-resolution profile file (one ion cut in ppm channels). Details in `docs/agenti/mzfeat-lr.md`.

use std::sync::{Arc, Mutex};

use mzlab_core::centroids::{centroid_index, joined, Over};
use mzlab_core::error::Result;
use mzlab_core::idxread::{Index, ReadAt};
pub use mzlab_core::rawinfo::LabelCheck;

use crate::recipe::Recipe;

/// `auto` decides from the data, `on` forces, `off` keeps the path of before (`recenter` and `dedup` have no `on`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Switch {
    #[default]
    Auto,
    On,
    Off,
}

impl Switch {
    pub fn name(self) -> &'static str {
        match self {
            Switch::Auto => "auto",
            Switch::On => "on",
            Switch::Off => "off",
        }
    }

    /// `auto`, `off`, and `on` only when `allow_on`.
    pub fn parse(s: &str, allow_on: bool) -> Option<Switch> {
        match s {
            "auto" => Some(Switch::Auto),
            "off" => Some(Switch::Off),
            "on" if allow_on => Some(Switch::On),
            _ => None,
        }
    }
}

/// The three switches and the optional collector of what they did.
#[derive(Debug, Clone, Default)]
pub struct Screen {
    pub centroid: Switch,
    pub recenter: Switch,
    pub dedup: Switch,
    /// `dedup_overlap` of `features.gapfill`: the least share of the narrower peak two rows must overlap in a file where both were detected for the
    /// `overlap` rule to merge them; `None` is the default (`lrscreen_dedup::DEFAULT_OVERLAP`), 0 turns the rule off.
    pub dedup_overlap: Option<f64>,
    /// Set by `adjusted` when `centroid` acts on the file or the series the recipe was made for (profile scans centroided). Only then does `auto` enter the
    /// text: a file that is centroided already keeps the recipe text, and so the bytes, it had before the switch existed.
    pub centroided: bool,
    /// `mz_offset` of `features.align`: 0, a number of Da, or the known ion to measure it on, per file (`lrscreen_offset`).
    pub mz_offset: mzlab_core::mzcal::Spec,
    /// The offset of each file as resolved for the run in hand (empty: none), subtracted from the features' m/z and added to the fill windows. Set by
    /// `lrscreen_offset::resolve` at the start of a run; never part of the text.
    pub offsets: Offsets,
    /// `rt_ref` of `features.align`: the internal reference ion whose apex gives each file's RT shift (`rtref_align`); `None` = off.
    pub rt_ref: Option<mzlab_core::rtref::Spec>,
    /// The RT shift of each file for the run in hand (empty: none), set by `rtref_align::resolve`; never part of the text.
    pub rt_shifts: Offsets,
    /// Whether `centroid_wanted` said yes to each file, decided where the whole index is open (`series_js::series_recipe`; the page's gap fill reads lean
    /// indexes, which hold no scan table to decide on). Empty: each file decides for itself. Never part of the text.
    pub centroid_files: Vec<bool>,
    /// The gap-filling floor each file estimated on its own profile (`Recipe::fill.floor` of that file), set only when the files differ (`set_file_floors`);
    /// empty: every file fills at `Recipe::fill.floor`. Never part of the text: the files it comes from are the key of every cache that holds the bytes.
    pub file_floors: Vec<f64>,
    /// The detection each file of the series ran with, its own levels included: the weak tier of a file starts where its strong peaks end (`detect_of`).
    /// Empty: every file as `Recipe::detect`. Never part of the text, as `file_floors`.
    pub file_detect: Vec<crate::trace::Params>,
    /// The median of the heights the files ask of a peak that anchors the RT map (`RtParams::min_height`). Not part of the text, as `file_floors`.
    pub anchor_height: Option<f64>,
    pub evidence: Option<Evidence>,
}

impl Screen {
    /// Keeps the floor each file of the series estimated, but only if two of them differ, so a series with one estimate keeps its recipe, and its bytes.
    pub fn set_file_floors(&mut self, floors: Vec<f64>) {
        let same = floors.windows(2).all(|w| w[0] == w[1]);
        self.file_floors = if same { Vec::new() } else { floors };
    }

    /// The gap-filling floor and the detection of each file from its own recipe, in the order of the series.
    pub fn set_file_levels(&mut self, own: Vec<crate::recipe::Recipe>) {
        self.set_file_floors(own.iter().map(|r| r.fill.floor).collect());
        self.anchor_height = Some(crate::rtmap::nanmedian(own.iter().map(|r| r.rt.min_height)))
            .filter(|h| h.is_finite());
        self.file_detect = own.into_iter().map(|r| r.detect).collect();
    }

    /// The gap-filling floor of file `k`: its own estimate, or `base` when the series has one.
    pub fn fill_floor(&self, k: usize, base: f64) -> f64 {
        self.file_floors.get(k).copied().unwrap_or(base)
    }

    /// The switches (`read`) and the number `dedup_overlap` of the params object `v`; a value outside 0..=1 or a missing key keeps the threshold.
    pub fn read_json(&mut self, v: &mzlab_core::json::Value) {
        use mzlab_core::json::Value;
        self.read(|k| v.get(k).and_then(Value::str));
        if let Some(x) = v
            .get("dedup_overlap")
            .and_then(Value::f64)
            .filter(|x| (0.0..=1.0).contains(x))
        {
            self.dedup_overlap = Some(x);
        }
    }

    /// The switches `get` names (`centroid`, `recenter`, `dedup`) as texts; an unknown text or a missing key keeps the switch. Only `centroid` has `on`.
    pub fn read<'a>(&mut self, get: impl Fn(&str) -> Option<&'a str>) {
        let pick = |k: &str, on: bool, now: Switch| {
            get(k).and_then(|s| Switch::parse(s, on)).unwrap_or(now)
        };
        self.centroid = pick("centroid", true, self.centroid);
        self.recenter = pick("recenter", false, self.recenter);
        self.dedup = pick("dedup", false, self.dedup);
        if let Some(s) = get("mz_offset").and_then(|t| mzlab_core::mzcal::Spec::parse(t).ok()) {
            self.mz_offset = s;
        }
        if let Some(s) = get("rt_ref").and_then(crate::rtref_align::parse) {
            self.rt_ref = s;
        }
    }
}

/// A file counts as profile from half of its MS1 scans, the share at which the recipe takes a per-point floor and the warning of `features` speaks.
pub fn is_profile(profile: usize, scans: usize) -> bool {
    scans > 0 && 2 * profile >= scans
}

/// One automatic choice with the reason the user can read.
#[derive(Debug, Clone, PartialEq)]
pub struct Choice {
    pub key: String,
    pub value: String,
    pub reason: String,
}

/// A file as it was centroided: its name in the `.mzfeatf` and the width the centroider measured.
#[derive(Debug, Clone, PartialEq)]
pub struct Centroided {
    pub name: String,
    pub fwhm: f64,
}

/// The shift of one file's m/z measured against the series: Da, the anchor rows it rests on, and whether it was subtracted.
#[derive(Debug, Clone, PartialEq)]
pub struct Shift {
    pub mz_da: f64,
    pub anchors: usize,
    pub applied: bool,
}

/// A row dropped because it is the same ion as the one kept: (m/z, RT) of each, the distances and the evidence of the rule that merged them. `r` (Pearson
/// r of the areas) and `overlap` (median share of the narrower peak the two cover, over the files where both were detected) are NaN when not computable.
#[derive(Debug, Clone, PartialEq)]
pub struct Merge {
    pub kept: (f64, f64),
    pub dropped: (f64, f64),
    pub dmz_da: f64,
    pub drt_min: f64,
    pub r: f64,
    /// `correlation` (r at or above `MIN_R`) or `overlap` (overlap at or above `threshold`).
    pub rule: &'static str,
    pub overlap: f64,
    /// Median share of the wider peak the two cover (the `overlap` rule needs half the threshold).
    pub overlap_wide: f64,
    /// Files where both rows were detected / have an area, and the threshold of the rule that decided.
    pub shared: usize,
    pub threshold: f64,
    /// Highest cell height of the kept and the dropped row.
    pub height: (f64, f64),
}

/// Two rows left within the dedup window: the numbers `dedup` saw and why neither rule merged them.
#[derive(Debug, Clone, PartialEq)]
pub struct Near {
    pub a: (f64, f64),
    pub b: (f64, f64),
    pub dmz_da: f64,
    pub drt_min: f64,
    pub r: f64,
    pub overlap: f64,
    pub overlap_wide: f64,
    pub shared: usize,
}

#[derive(Debug, Default)]
pub struct Log {
    pub centroided: Vec<Centroided>,
    pub shifts: Vec<Shift>,
    /// The m/z offset of each file (`mz_offset` of `features.align`), in the order of the files.
    pub offsets: Vec<mzlab_core::mzcal::Offset>,
    /// What the reference ion of `rt_ref` said in each file, in the order of the files.
    pub rt_refs: Vec<mzlab_core::rtref::Shift>,
    pub merged: Vec<Merge>,
    /// Pairs of rows still within the dedup window after the merges (the hint that `dedup_overlap` exists).
    pub near: Vec<Near>,
    pub choices: Vec<Choice>,
}

/// The per-file m/z offsets of the run in hand, shared by the clones of a recipe (a cell, so the run sets them without copying the recipe).
#[derive(Debug, Clone, Default)]
pub struct Offsets(Arc<Mutex<Vec<f64>>>);

impl Offsets {
    pub(crate) fn set(&self, v: Vec<f64>) {
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = v;
    }

    /// The offset of file `k` (0 when there is none).
    pub(crate) fn get(&self, k: usize) -> f64 {
        let g = self.0.lock().unwrap_or_else(|e| e.into_inner());
        g.get(k).copied().unwrap_or(0.0)
    }

    /// The offsets of all the files (empty: none).
    pub(crate) fn all(&self) -> Vec<f64> {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
}

/// What the steps did, shared by the threads of one run. Not part of the recipe text: it never changes a byte of a table.
#[derive(Debug, Clone, Default)]
pub struct Evidence(Arc<Mutex<Log>>);

impl Evidence {
    pub fn new() -> Evidence {
        Evidence::default()
    }

    pub(crate) fn with(&self, f: impl FnOnce(&mut Log)) {
        f(&mut self.0.lock().unwrap_or_else(|e| e.into_inner()));
    }

    /// A copy of what was collected.
    pub fn take(&self) -> Log {
        let mut g = self.0.lock().unwrap_or_else(|e| e.into_inner());
        std::mem::take(&mut *g)
    }
}

impl Recipe {
    /// Whether this is the unit axis, the only one the switches act on.
    pub fn is_lr(&self) -> bool {
        self.detect.axis.is_da()
    }

    /// The part of the file text the switch adds: `centroid=on` when forced (high resolution: only when it centroided) and `centroid=auto` when it
    /// centroided the profile scans (the cache of a file made on the profile points must not answer for its centroids). Nothing for `off` and for a
    /// file that needed no centroiding, so a centroid high-resolution file keeps its text and bytes. `recenter` and `dedup` act on the table only, so they add nothing to the text of a file.
    pub(crate) fn screen_file_text(&self) -> String {
        let s = &self.screen;
        match s.centroid {
            Switch::On if self.is_lr() || s.centroided => "\ncentroid=on".into(),
            Switch::Auto if s.centroided => "\ncentroid=auto".into(),
            _ => String::new(),
        }
    }
}

/// An MS1 scan share of profile mode, the way the warning counts it (all the MS1 scans).
fn ms1_share<R: ReadAt>(index: &Index<R>) -> (usize, usize) {
    let ms1 = || index.scans.iter().filter(|s| s.level == 1);
    (ms1().filter(|s| s.profile).count(), ms1().count())
}

/// The cut-offs behind `LabelCheck::sparse`, the ones of `raw info` (`spectrum_type`): whole numbers for the notice, the report and the log.
pub struct Cuts {
    /// Sparse below this share of the points in runs (percent); a fine grid from this share of the spacings (percent).
    pub runs_pct: usize,
    pub fine_pct: usize,
    /// A run: at least this many points, no further apart than this (mDa) on average; a fine spacing: under this (mDa).
    pub run_points: usize,
    pub run_step_mda: usize,
    pub fine_step_mda: usize,
    /// The peak-width cue: sparse only below this share (percent) of the points in short runs of this many points.
    pub short_pct: usize,
    pub short_points: usize,
    /// A short run's points are at least this far apart on average (mDa).
    pub short_step_mda: usize,
    /// Points in short runs a profile needs at least.
    pub short_min: usize,
}

pub fn cuts() -> Cuts {
    use mzlab_core::spectrum_type as t;
    let pct = |v: f64| (v * 100.0).round() as usize;
    let mda = |v: f64| (v * 1000.0).round() as usize;
    Cuts {
        runs_pct: pct(t::SPARSE_BELOW),
        fine_pct: pct(t::FINE_SHARE),
        run_points: t::RUN_POINTS,
        run_step_mda: mda(t::MAX_STEP),
        fine_step_mda: mda(t::FINE_STEP),
        short_pct: pct(t::SHORT_SHARE),
        short_points: t::SHORT_POINTS,
        short_step_mda: mda(t::SHORT_MIN_STEP),
        short_min: t::SHORT_MIN_POINTS,
    }
}

/// The label of an MS1 level against its points: `None` unless at least half of its scans are labelled profile (a centroid label is never questioned).
pub fn label_check<R: ReadAt>(index: &mut Index<R>) -> Option<LabelCheck> {
    let (profile, scans) = ms1_share(index);
    if !is_profile(profile, scans) {
        return None;
    }
    // probed once per index (a read of up to 64 scans); the share above is cheap and decides first, as a lean index has no scans yet
    if let Some(done) = &index.label {
        return done.clone();
    }
    let got = probed(index, profile, scans);
    index.label = Some(got.clone());
    got
}

fn probed<R: ReadAt>(index: &mut Index<R>, profile: usize, scans: usize) -> Option<LabelCheck> {
    let p = mzlab_core::rawinfo::probe_index(index, 1, None, mzlab_core::rawinfo::PROBE).ok()?;
    let (_, _, runs) = mzlab_core::rawinfo::spectrum_type(Some(&p));
    let pct = |v: Option<f64>| v.map_or(0, |v| (v * 100.0).round() as usize);
    Some(LabelCheck {
        profile,
        scans,
        probed: p.scans.len(),
        points: runs.points(),
        spacings: runs.spacings(),
        runs_pct: pct(runs.runs_share()),
        fine_pct: pct(runs.fine_share()),
        short_pct: pct(runs.short_share()),
        sparse: runs.runs_share().is_some() && runs.sparse(),
    })
}

/// The bin of the detector the MS1 points of this file are on (`mzlab_core::centroids::bin_of`), looked for once per index.
pub fn bin_of<R: ReadAt>(index: &mut Index<R>) -> Option<f64> {
    // a lean index has no scan table to say that its scans are profile: the answer waits for it
    if index.scans.is_empty() {
        return None;
    }
    if let Some(done) = index.bin {
        return done;
    }
    let got = mzlab_core::centroids::bin_of(index);
    index.bin = Some(got);
    got
}

/// Whether `r` centroids this file before detecting, at either resolution: `on`, or `auto` with at least half of the MS1 scans labelled profile whose
/// points are not sparse ion counts (the label alone never decides: centroiding counts that are centroids already costs time and counts), or with one
/// point per bin of a time-of-flight detector under a centroid label (a timsTOF frame).
pub fn centroid_wanted<R: ReadAt>(index: &mut Index<R>, r: &Recipe) -> bool {
    match r.screen.centroid {
        Switch::Off => false,
        Switch::On => true,
        Switch::Auto => label_check(index).is_some_and(|c| !c.sparse) || bin_of(index).is_some(),
    }
}

/// The centroids of a file, read like any index (`None`: the recipe does not centroid it, or its scans are peak lists). The reader is
/// the boxed one the `.wasm` opens every index with, so the detection of a file and of its centroids is one compiled copy there.
pub struct Centroids<'a> {
    pub index: Index<Box<dyn ReadAt + 'a>>,
}

pub fn centroids_of<'a, R: ReadAt>(
    index: &'a mut Index<R>,
    r: &Recipe,
) -> Result<Option<Centroids<'a>>> {
    if !centroid_wanted(index, r) {
        return Ok(None);
    }
    centroids_built(index)
}

/// `centroids_of` for file `k` of a series: the decision kept in `Screen::centroid_files` when there is one (so an index opened lean, with no scan table
/// to decide on, gets the answer of the whole one), and the scan table loaded now for the file that is centroided.
pub fn centroids_of_file<'a, R: ReadAt>(
    index: &'a mut Index<R>,
    r: &Recipe,
    k: usize,
) -> Result<Option<Centroids<'a>>> {
    let Some(&wanted) = r.screen.centroid_files.get(k) else {
        return centroids_of(index, r);
    };
    centroids_decided(index, wanted)
}

/// `centroids_of_file` when the decision is in hand.
pub(crate) fn centroids_decided<R: ReadAt>(
    index: &mut Index<R>,
    wanted: bool,
) -> Result<Option<Centroids<'_>>> {
    if !wanted {
        return Ok(None);
    }
    index.load_scans()?;
    centroids_built(index)
}

fn centroids_built<R: ReadAt>(index: &mut Index<R>) -> Result<Option<Centroids<'_>>> {
    if let Some(bin) = bin_of(index) {
        return Ok(Some(Centroids {
            index: joined(index, bin)?,
        }));
    }
    let Some(c) = centroid_index(index, Over::default())? else {
        return Ok(None);
    };
    Ok(Some(Centroids { index: c.index }))
}

/// `r` for the centroids of the file when it is centroided: the channel defect and the floors come from the centroid points (a per-point floor of a
/// profile file would cut the centroid areas), unless the recipe holds a value of its own. The same recipe is used to detect, to fill and to rebuild.
pub fn adjusted<R: ReadAt>(index: &mut Index<R>, mut r: Recipe) -> Result<Recipe> {
    if r.screen.centroid == Switch::Auto
        && let Some(c) = label_check(index).filter(|c| c.sparse)
    {
        choose(&r, "centroid", "off", label_reason(&c));
    }
    if !centroid_wanted(index, &r) {
        return Ok(r);
    }
    let was = own_levels(index, &r)?;
    let Some(mut c) = centroids_of(index, &r)? else {
        return Ok(r);
    };
    r.screen.centroided = true;
    moved(&mut c.index, r, &was)
}

/// The recipe the file itself suggests, to tell a value of its own in `r` from a suggested one. A recipe with measured levels is compared with the
/// measured ones of the file and of its centroids; the Dig keeps the constants.
fn own_levels<R: ReadAt>(index: &mut Index<R>, r: &Recipe) -> Result<Recipe> {
    let measured = r.is_lr() && (r.floor_basis.is_some() || r.min_height_basis.is_some());
    if measured {
        Recipe::for_index_measured_in(index, r.detect.polarity)
    } else {
        Recipe::for_index_in(index, r.detect.polarity)
    }
}

/// `r` with the values it shares with `was` (those of the file) taken from its centroids `c` instead.
fn moved<R: ReadAt>(c: &mut Index<R>, mut r: Recipe, was: &Recipe) -> Result<Recipe> {
    let now = own_levels(c, &r)?;
    let was_fill = r.fill.floor;
    if r.detect.axis == was.detect.axis {
        r.detect.axis = now.detect.axis;
    }
    if r.detect.floor == was.detect.floor {
        r.detect.floor = now.detect.floor;
        r.floor_basis = now.floor_basis;
    }
    if r.detect.min_height == was.detect.min_height {
        r.detect.min_height = now.detect.min_height;
        r.min_height_basis = now.min_height_basis;
    }
    if r.fill.floor == was.fill.floor {
        r.fill.floor = now.fill.floor;
    }
    if !r.is_lr() {
        again_on_centroids(&mut r, c, was_fill)?;
    }
    Ok(r)
}

/// High resolution: the levels estimated on the profile noise (those with a basis: a written one has none) are estimated again on the centroids `c`.
/// `fill` is the gap-filling floor the recipe had: one that differs from the floor of the detection was written, and stays.
fn again_on_centroids<R: ReadAt>(r: &mut Recipe, c: &mut Index<R>, fill: f64) -> Result<()> {
    if r.floor_basis.is_none() && r.min_height_basis.is_none() {
        return Ok(());
    }
    let Some(si) = c.survey_of(r.detect.polarity) else {
        return Ok(());
    };
    let Some(l) = crate::params_height::high_levels(c, si)? else {
        return Ok(());
    };
    let own = r.clone();
    r.set_high_levels(&l);
    if own.mz_tol_basis.is_some() || own.steps.quality.window_ppm == crate::recipe::MZ_TOL {
        r.set_mz_tol(crate::recipe::MZ_TOL);
        r.mz_tol_basis = None;
        r.measure_mz_tol(c, si)?;
    }
    if own.floor_basis.is_none() {
        (r.detect.floor, r.floor_basis) = (own.detect.floor, None);
    }
    if own.floor_basis.is_none() || fill != own.detect.floor {
        r.fill.floor = fill;
    }
    if own.min_height_basis.is_none() {
        (r.detect.min_height, r.min_height_basis) = (own.detect.min_height, None);
        r.rt.min_height = own.rt.min_height;
    }
    Ok(())
}

/// The reason logged when `auto` leaves a profile-labelled file as it is: the numbers, the cut-offs they were judged by, and what the user can do instead.
pub fn label_reason(c: &LabelCheck) -> String {
    let k = cuts();
    format!(
        "{} of {} MS1 scans are labelled profile but their points are sparse ion counts: of {} points in {} scans probed, {} % are in runs (at least {} points, {} mDa apart at most; sparse below {} %) and {} % of the {} spacings are under {} mDa (a fine grid from {} %) and {} % are in short runs of {} points at least {} mDa apart (a profile from {} % and {} points); centroid skipped; centroid=on forces it, file convert --spectrum centroid relabels",
        c.profile, c.scans, c.points, c.probed, c.runs_pct, k.run_points, k.run_step_mda, k.runs_pct, c.fine_pct, c.spacings, k.fine_step_mda, k.fine_pct, c.short_pct, k.short_points, k.short_step_mda, k.short_pct, k.short_min
    )
}

/// Adds a choice to the evidence of the recipe, if it has one.
pub(crate) fn choose(r: &Recipe, key: &str, value: impl Into<String>, reason: impl Into<String>) {
    if let Some(e) = &r.screen.evidence {
        e.with(|l| {
            l.choices.push(Choice {
                key: key.into(),
                value: value.into(),
                reason: reason.into(),
            })
        });
    }
}
