//! The recipe of a feature table: every parameter that changes the result, the version of the crate and of its rules, as text and as a fingerprint.
//! The fingerprint (FNV-1a over the text, two 64-bit lanes) names the per-file cache and tells whether a stored table is still the answer to the
//! current parameters; changing only the alignment does not change the fingerprint of the per-file part.

use crate::align::AlignParams;
use crate::famalign::FamAlignParams;
use crate::family::evidence::PROOF_VERSION;
use crate::family::{FamParams, FAMILY_VERSION};
use crate::gapfill::FillParams;
use crate::pipeline_steps::Steps;
use crate::rtmap::RtParams;
use crate::store::RecipeTexts;
use crate::trace::Params;
use crate::FEAT_VERSION;

/// The old path of `fingerprint`, which lives in `store` so that the containers do not depend on the recipe.
pub use crate::store::fingerprint;

/// How the groups of the table are made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// One row per ion (`align::align`).
    Ion,
    /// One row per family of ions (`famalign::align_families`).
    Family,
}

/// All the parameters of a table. `detect.budget` only sizes the slabs and is not part of the text.
#[derive(Debug, Clone)]
pub struct Recipe {
    pub detect: Params,
    pub steps: Steps,
    pub fam: FamParams,
    pub mode: Mode,
    pub align: FamAlignParams,
    pub rt: RtParams,
    pub fill: FillParams,
    /// Fill the gaps of the aligned table with the integration of the raw traces (L6).
    pub fill_gaps: bool,
    /// Keeps only the rows whose RT (minutes) lies in `[min, max]`; common to every file. `None` = all rows.
    pub rt_range: Option<(f64, f64)>,
    /// Weak tier: peaks from `WEAK_RATIO` of `detect.min_height` up are kept as rows only if this many files show them (0 = no weak tier).
    pub weak_files: usize,
    /// How the MS2 spectrum of a row is made for the proofs and the exports; not part of the text, so the `.mzfeatf` keep their fingerprint.
    pub ms2: crate::ms2spec::SpecOpts,
    /// Mode and width (decades) of the noise lump that `detect.min_height` was estimated from (`Recipe::for_index`); `None` = the canonical value.
    /// Not part of the text, so the `.mzfeatf` fingerprint is that of `detect.min_height` alone.
    pub min_height_basis: Option<(f64, f64)>,
    /// Mode and width of the noise lump and the sigmas above the mode where `detect.floor` was put (unit resolution, `Recipe::for_index`); `None` = the constant.
    /// Not part of the text, as `min_height_basis`.
    pub floor_basis: Option<(f64, f64, f64)>,
    /// Algorithm `join` of `features.align` (`None` = the groups of `align`/`famalign`); with it the table has one row per ion whatever `mode` says.
    pub join: Option<crate::align_mzmine::JoinAlign>,
    /// Algorithm `peak_finder` of `features.gapfill` (`None` = the integration of `gapfill`).
    pub peak_finder: Option<crate::align_mzmine::PeakFinder>,
    /// Unit-resolution screening switches (`centroid`, `recenter`, `dedup`) and the collector of what they did; they add to the text only on the unit
    /// axis and only when not `off`.
    pub screen: crate::lrscreen::Screen,
    /// The named profile the user asked for (`nominal`, even when a high-resolution recipe left it unapplied); not part of the text, only reported.
    pub preset: Option<&'static str>,
    /// The m/z tolerances the files decide (`mztol::resolved`, a Flow run at high resolution) and what they were measured from; not part of the text, which
    /// holds the tolerances themselves.
    pub mz_auto: crate::mztol::Auto,
    pub mz_basis: Option<crate::mztol::Measured>,
    /// Robust sigma (ppm) and count of the centroids `Recipe::set_mz_tol` was given by the file (`mzscatter`); `None` = the constant or a written value.
    pub mz_tol_basis: Option<(f64, usize)>,
}

/// The weak tier goes down to this fraction of the minimum height (3 times the noise when the minimum is 10 times).
pub const WEAK_RATIO: f64 = 0.3;
/// Gap of RT, minutes, where the groups with two features of one file are cut (close isomers).
pub const SPLIT_GAP: f64 = 0.03;
/// Largest RT gap, minutes, across which two groups of one m/z that share no file are one compound that drifted.
pub const JOIN_GAP: f64 = 0.3;
/// Files in an unbroken run that must show a weak peak.
pub const WEAK_FILES: usize = 5;

impl Default for Recipe {
    /// The high-resolution recipe. Unlike the bare `Params`/`QParams` defaults (kept for the frozen parity answers), it integrates the area of a row by
    /// trapezoid on the real retention times and stitches touching pieces of neighbouring channels at any height (`area_from` = `xic`, `stitch` = `wide`):
    /// on ions whose m/z wanders across a channel border the channel area and the strict stitch lose area and split rows (`mzfeat-tests.md`, MISURA
    /// bordo_canale), and the sum of `window` is about 2 times low on MS1 scans spaced unevenly by MS2 events (`study-science.md` B1); `area_from` =
    /// `window` keeps the former default. The area counts from the base of the peak (`area_base` = `foot`, `peak_base`): down to zero the background under a
    /// weak peak is most of its area, and more so in a filled cell.
    fn default() -> Self {
        let mut steps = Steps::default();
        steps.quality.area_xic = true;
        steps.quality.area_foot = true;
        Recipe {
            detect: Params {
                stitch_wide: true,
                ..Params::default()
            },
            steps,
            fam: FamParams::default(),
            mode: Mode::Family,
            align: FamAlignParams {
                ion: AlignParams {
                    split_gap: Some(SPLIT_GAP),
                    join_gap: Some(JOIN_GAP),
                    ..AlignParams::default()
                },
                ..FamAlignParams::default()
            },
            rt: RtParams::default(),
            fill: FillParams {
                xic: true,
                foot: true,
                ..FillParams::default()
            },
            fill_gaps: true,
            rt_range: None,
            weak_files: WEAK_FILES,
            ms2: crate::ms2spec::SpecOpts::default(),
            min_height_basis: None,
            floor_basis: None,
            join: None,
            peak_finder: None,
            screen: crate::lrscreen::Screen::default(),
            preset: None,
            mz_auto: Default::default(),
            mz_basis: None,
            mz_tol_basis: None,
        }
    }
}

/// Version of the crate and of the rules that make the tables.
fn versions() -> String {
    format!(
        "crate={} feat={} family={} proof={}",
        env!("CARGO_PKG_VERSION"),
        FEAT_VERSION,
        FAMILY_VERSION,
        PROOF_VERSION
    )
}

/// Half window of m/z (ppm) the trace of an ion is read with at high resolution, made for an Orbitrap.
pub const MZ_TOL: f64 = 6.0;

impl Recipe {
    /// The m/z tolerance of the detection at high resolution: `tol` is the half window of the trace of an ion, and every other tolerance inside one file (the
    /// channels, the steps of the isotopes and of the families) keeps its ratio to it.
    pub fn set_mz_tol(&mut self, tol: f64) {
        let k = tol / MZ_TOL;
        let of = Recipe::default();
        self.detect.mz_scale = k;
        self.steps.quality.window_ppm = tol;
        self.steps.resolve.window_ppm = of.steps.resolve.window_ppm * k;
        self.steps.iso.tol_ppm = of.steps.iso.tol_ppm * k;
        self.fam.trace_ppm = of.fam.trace_ppm * k;
        self.fam.rules.ppm = of.fam.rules.ppm * k;
    }

    /// Window of m/z in which the summaries of a row look for the peak of a file (`rowmeta`): the Da of the alignment at unit resolution, else 15 ppm;
    /// the join also accepts a distance in Da, wider than that at low m/z.
    pub fn row_window(&self) -> crate::rowmeta::Window {
        let da = self.join.as_ref().map_or(0.0, |j| j.tol_da);
        if self.align.ion.ppm < 0.0 {
            crate::rowmeta::Window {
                tol: self.align.ion.ppm.min(-da),
                da: 0.0,
            }
        } else {
            crate::rowmeta::Window {
                tol: crate::rowmeta::WINDOW_PPM.max(1.5 * self.align.ion.ppm),
                da: 1.5 * da,
            }
        }
    }

    /// Text of what the table of one file depends on: the versions and the parameters of detection, quality, isotopes, MS2 and families.
    pub fn file_text(&self) -> String {
        let detect = Params {
            budget: Params::default().budget,
            ..self.detect.clone()
        };
        format!(
            "{}\ndetect={:?}\nsteps={:?}\nfamilies={:?}",
            versions(),
            detect,
            self.steps,
            self.fam
        ) + &self.screen_file_text()
    }

    /// Text of what the aligned table depends on: the text of the files and the alignment, the RT map and the filling; the algorithms `join` and
    /// `peak_finder` are written only when chosen, so the text of the default is unchanged.
    pub fn table_text(&self) -> String {
        format!(
            "{}\nmode={:?}\nalign={:?}\nrt={:?}\nfill={:?}\nweak={}{}",
            self.file_text(),
            self.mode,
            self.align,
            self.rt,
            self.fill,
            self.weak_files,
            if self.fill_gaps { "" } else { "\nfill=off" }
        ) + &self
            .rt_range
            .map_or(String::new(), |r| format!("\nrt_range={r:?}"))
            + &self
                .join
                .as_ref()
                .map_or(String::new(), |j| format!("\njoin={j:?}"))
            + &self
                .peak_finder
                .as_ref()
                .map_or(String::new(), |p| format!("\npeak_finder={p:?}"))
            + &if self.screen.mz_offset.is_zero() {
                String::new()
            } else {
                format!("\nmz_offset={}", self.screen.mz_offset)
            }
            + &self.screen.rt_ref.map_or(String::new(), |s| {
                format!("\nrt_ref={}", crate::rtref_align::text(&s))
            })
    }

    /// The recipe of file `k` of the series: this one, detecting as the file's own levels say (`Screen::file_detect`).
    pub fn of_file(&self, k: usize) -> Recipe {
        let mut own = self.clone();
        if let Some(d) = self.screen.file_detect.get(k) {
            own.detect = d.clone();
        }
        own
    }

    /// The parameters of the RT map of the series: its anchors are as high as the files ask (`Screen::anchor_height`), not as the first one does.
    pub fn series_rt(&self) -> RtParams {
        RtParams {
            min_height: self.screen.anchor_height.unwrap_or(self.rt.min_height),
            ..self.rt
        }
    }

    /// Fingerprint (16 hex digits) of `file_text`: the name of the per-file cache.
    pub fn file_hash(&self) -> String {
        fingerprint(&self.file_text())[..16].to_string()
    }

    /// Fingerprint (32 hex digits) of what the weak candidates of a file depend on (`series::weak_candidates`): versions, detection, quality and isotopes
    /// (the grouper and the finder of mzmine written only when chosen).
    pub fn weak_hash(&self) -> String {
        let detect = Params {
            budget: Params::default().budget,
            ..self.detect.clone()
        };
        fingerprint(
            &(format!(
                "{}\nweak={WEAK_RATIO}\ndetect={:?}\nquality={:?}\niso={:?}",
                versions(),
                detect,
                self.steps.quality,
                self.steps.iso
            ) + &if self.steps.use_grouper {
                format!("\ngrouper={:?}", self.steps.grouper)
            } else {
                String::new()
            } + &if self.steps.use_finder {
                format!("\nfinder={:?}", self.steps.finder)
            } else {
                String::new()
            } + &self.screen_file_text()),
        )
    }

    /// Fingerprint (32 hex digits) of `table_text`.
    pub fn table_hash(&self) -> String {
        fingerprint(&self.table_text())
    }
}

impl RecipeTexts for Recipe {
    fn file_text(&self) -> String {
        Recipe::file_text(self)
    }

    fn table_text(&self) -> String {
        Recipe::table_text(self)
    }
}

/// True when the recipe text stored in the meta of a file or a table is the one of the unit-resolution profile (m/z axis in Da).
pub fn is_unit_text(text: &str) -> bool {
    text.contains("axis: Da {")
}

/// The Da window of the alignment of a unit-resolution table, as minus Da, read from the recipe text stored in its meta (`align=FamAlignParams { ion:
/// AlignParams { ppm: -0.35, ..`); `None` for a high-resolution table or a text that does not carry it.
pub fn unit_window_text(text: &str) -> Option<f64> {
    const KEY: &str = "align=FamAlignParams { ion: AlignParams { ppm: ";
    let rest = &text[text.find(KEY)? + KEY.len()..];
    let end = rest.find([',', ' '])?;
    rest[..end].parse::<f64>().ok().filter(|v| *v < 0.0)
}

/// The polarity a table was detected in (`1` or `-1`), read from the recipe text stored in its meta; `None` when the detection took the file as it came.
pub fn polarity_text(text: &str) -> Option<i8> {
    if text.contains("polarity: Some(-1)") {
        Some(-1)
    } else if text.contains("polarity: Some(1)") {
        Some(1)
    } else {
        None
    }
}
