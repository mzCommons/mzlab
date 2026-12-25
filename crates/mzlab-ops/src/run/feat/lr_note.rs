//! What the feature recipe chose by itself for a file: its mass axis and, on unit resolution, the channel defect, the floor and the minimum height, with
//! the notices a reader of the table needs (profile scans at unit resolution cut one peak at a channel border). One function for the page, the app and
//! the CLI: `estimate_of` puts the notices in `estimates/1`, `mzlab-cli features` says them on stderr and in `features-notes/1` (`--notes`, or beside `--out`).

use mzlab_core::flow::value_text;
use mzlab_core::idxread::{Index, ReadAt};
use mzlab_core::json::Value;
use mzlab_feat::axis::MassAxis;
use mzlab_feat::params_height::UnitLevels;
use mzlab_feat::recipe::Recipe;

/// Key of the notice for unit-resolution data that are mostly profile scans; its parameters are `profile` and `scans`.
pub const PROFILE_UNIT: &str = "warn.features.profileUnit";

/// Key of the note that says the profile scans of a unit-resolution file were centroided before detection (`centroid` of `features.detect`); same parameters.
pub const CENTROIDED: &str = "note.features.centroided";

/// Key of the notice for high-resolution data that are mostly profile scans detected as they are (`centroid` off); parameters `profile` and `scans`.
pub const PROFILE_HR: &str = "warn.features.profileHr";

/// Key of the note that says the profile scans of a high-resolution file were centroided before detection; same parameters.
pub const CENTROIDED_HR: &str = "note.features.centroidedHr";

/// Key of the note that says the MS1 scans keep one point per bin of the detector (a timsTOF frame) and the points of one peak were joined before
/// detection; parameter `scans`.
pub const BINS_JOINED: &str = "note.features.binsJoined";

/// Key of the notice for a file whose scans are labelled profile but whose points are sparse ion counts: `auto` did not centroid it. Parameters `profile`,
/// `scans`, `runs` (share of points in runs, %) and `fine` (share of fine-grid spacings, %).
pub const LABEL_MISMATCH: &str = "warn.features.profileLabel";

/// Key of the notice for a high-resolution file whose counts are far below the levels in use (a time-of-flight file under the constants of an Orbitrap):
/// parameters `floor` and `min_height` in use, `own_floor` and `own_min` measured on the noise of the file.
pub const LEVELS_HIGH: &str = "warn.features.levelsHigh";
/// The minimum height in use is far above the measured one from this ratio.
const LEVELS_RATIO: f64 = 10.0;

/// A notice: a lang key and its whole-number parameters, in the order the text names them.
#[derive(Debug, Clone, PartialEq)]
pub struct Notice {
    pub key: &'static str,
    pub params: Vec<(&'static str, usize)>,
}

/// The recipe numbers of a file and what was counted on it.
#[derive(Debug, Clone, PartialEq)]
pub struct Note {
    /// `true` for the 1 Da channel axis; `false` for the ppm axis.
    pub unit: bool,
    pub defect: f64,
    pub floor: f64,
    pub min_height: f64,
    /// MS1 scans in profile mode, and all MS1 scans.
    pub profile: usize,
    pub scans: usize,
    pub notices: Vec<Notice>,
    /// Floor and minimum height the file suggests, when `LEVELS_HIGH` holds.
    pub own: Option<(f64, f64)>,
}

/// The notices of `profile` profile scans among `scans` MS1 scans at unit resolution: the file counts as profile from half of its MS1 scans, the share
/// at which the recipe itself takes a per-point floor.
pub fn notices_of(profile: usize, scans: usize) -> Vec<Notice> {
    notices_keyed(profile, scans, PROFILE_UNIT)
}

fn notices_keyed(profile: usize, scans: usize, key: &'static str) -> Vec<Notice> {
    if mzlab_feat::lrscreen::is_profile(profile, scans) {
        vec![Notice {
            key,
            params: vec![("profile", profile), ("scans", scans)],
        }]
    } else {
        Vec::new()
    }
}

/// The numbers of a label mismatch and the cut-offs they were judged by, whole numbers: what the notice, the report and the log say.
fn label_params(c: &mzlab_feat::lrscreen::LabelCheck) -> Vec<(&'static str, usize)> {
    let k = mzlab_feat::lrscreen::cuts();
    vec![
        ("profile", c.profile),
        ("scans", c.scans),
        ("probed", c.probed),
        ("points", c.points),
        ("spacings", c.spacings),
        ("runs", c.runs_pct),
        ("fine", c.fine_pct),
        ("short", c.short_pct),
        ("runs_cut", k.runs_pct),
        ("fine_cut", k.fine_pct),
        ("run_points", k.run_points),
        ("run_step", k.run_step_mda),
        ("fine_step", k.fine_step_mda),
        ("short_cut", k.short_pct),
        ("short_points", k.short_points),
        ("short_step", k.short_step_mda),
        ("short_min", k.short_min),
    ]
}

/// The warning of profile scans becomes the note `done` (they were centroided) when the recipe centroids this file; with `centroid` off the warning
/// stays; when the label is contradicted by the points (sparse ion counts) and `auto` left the file alone, the notice says that with the numbers.
fn screened<R: ReadAt>(
    mut n: Vec<Notice>,
    recipe: &Recipe,
    index: &mut Index<R>,
    done: &'static str,
) -> Vec<Notice> {
    if n.is_empty() {
        return n;
    }
    if recipe.screen.centroid == mzlab_feat::lrscreen::Switch::Auto
        && let Some(c) = mzlab_feat::lrscreen::label_check(index).filter(|c| c.sparse)
    {
        return vec![Notice {
            key: LABEL_MISMATCH,
            params: label_params(&c),
        }];
    }
    if mzlab_feat::lrscreen::centroid_wanted(index, recipe) {
        n.iter_mut().for_each(|x| x.key = done);
    }
    n
}

/// The levels a high-resolution file suggests on its own noise.
fn own_levels<R: ReadAt>(recipe: &Recipe, index: &mut Index<R>) -> Option<UnitLevels> {
    let si = index.survey_of(recipe.detect.polarity)?;
    mzlab_feat::params_height::high_levels(index, si).ok()?
}

/// The notice `LEVELS_HIGH` of a high-resolution file, when it holds. A profile file is judged on the centroids it is detected on, whose heights are areas
/// several times the points of the profile; they are made only when the points call for the notice.
fn levels_high<R: ReadAt>(recipe: &Recipe, index: &mut Index<R>) -> Option<(Notice, (f64, f64))> {
    let d = &recipe.detect;
    let high = |own: &UnitLevels| d.min_height >= LEVELS_RATIO * own.min_height;
    let mut own = own_levels(recipe, index).filter(high)?;
    if let Some(mut c) = mzlab_feat::lrscreen::centroids_of(index, recipe).ok()? {
        own = own_levels(recipe, &mut c.index).filter(high)?;
    }
    let whole = |x: f64| x.round().max(1.0) as usize;
    let notice = Notice {
        key: LEVELS_HIGH,
        params: vec![
            ("floor", whole(d.floor)),
            ("min_height", whole(d.min_height)),
            ("own_floor", whole(own.floor)),
            ("own_min", whole(own.min_height)),
        ],
    };
    Some((notice, (own.floor, own.min_height)))
}

/// The note of the file `index` measured with `recipe`.
pub fn note_of<R: ReadAt>(recipe: &Recipe, index: &mut Index<R>) -> Note {
    let ms1 = || index.scans.iter().filter(|s| s.level == 1);
    let (profile, scans) = (ms1().filter(|s| s.profile).count(), ms1().count());
    let d = &recipe.detect;
    match d.axis {
        MassAxis::Da { defect } => Note {
            unit: true,
            defect,
            floor: d.floor,
            min_height: d.min_height,
            profile,
            scans,
            notices: screened(notices_of(profile, scans), recipe, index, CENTROIDED),
            own: None,
        },
        MassAxis::Ppm => {
            let (notices, own) = notices_hr(recipe, index, (profile, scans));
            Note {
                unit: false,
                defect: 0.0,
                floor: d.floor,
                min_height: d.min_height,
                profile,
                scans,
                notices,
                own,
            }
        }
    }
}

/// The notices of a high-resolution file with `profile` profile scans among `scans`, and the levels of `Note::own`. A profile file cut in ppm channels splits one
/// ion into several rows: centroided by `auto`, warned with `off`.
fn notices_hr<R: ReadAt>(
    recipe: &Recipe,
    index: &mut Index<R>,
    (profile, scans): (usize, usize),
) -> (Vec<Notice>, Option<(f64, f64)>) {
    let mut n = screened(
        notices_keyed(profile, scans, PROFILE_HR),
        recipe,
        index,
        CENTROIDED_HR,
    );
    if n.is_empty()
        && mzlab_feat::lrscreen::centroid_wanted(index, recipe)
        && mzlab_feat::lrscreen::bin_of(index).is_some()
    {
        n.push(Notice {
            key: BINS_JOINED,
            params: vec![("scans", scans)],
        });
    }
    let (high, own) = levels_high(recipe, index).unzip();
    n.extend(high);
    (n, own)
}

/// The notices as the JSON value `[{"key", "params": {name: number}}]`, the one shape of `estimates/1` and of the notes file of the CLI.
pub fn notices_value(notices: &[Notice]) -> Value {
    Value::Arr(
        notices
            .iter()
            .map(|n| {
                let params = n
                    .params
                    .iter()
                    .map(|(k, v)| (k.to_string(), Value::Num(*v as f64)))
                    .collect();
                Value::Obj(vec![
                    ("key".into(), Value::Str(n.key.into())),
                    ("params".into(), Value::Obj(params)),
                ])
            })
            .collect(),
    )
}

/// The JSON text of the notices (`notices_value`).
pub fn notices_text(notices: &[Notice]) -> String {
    value_text(&notices_value(notices))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_share_of_profile_scans_is_tested_on_both_sides_of_one_half() {
        assert!(notices_of(19, 40).is_empty());
        assert_eq!(notices_of(20, 40).len(), 1);
        assert_eq!(notices_of(21, 40).len(), 1);
        assert!(notices_of(0, 40).is_empty());
        assert!(notices_of(0, 0).is_empty());
        assert_eq!(
            notices_of(1, 1)[0].params,
            vec![("profile", 1), ("scans", 1)]
        );
    }

    #[test]
    fn the_notices_are_the_json_array_the_estimate_carries() {
        assert_eq!(notices_text(&[]), "[]");
        assert_eq!(
            notices_text(&notices_of(20, 40)),
            r#"[{"key":"warn.features.profileUnit","params":{"profile":20,"scans":40}}]"#
        );
    }
}

#[cfg(test)]
#[path = "lr_note_tests.rs"]
mod levels_tests;
