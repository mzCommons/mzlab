//! `features-report/1` (`features --report PATH`: what the unit-resolution steps did by themselves) and `features-plan/1` (`features --dry-run`: what they
//! would do, from the indexes alone). The decisions are the engine's (`mzlab_feat::lrscreen`, `lr_note`); this module only says them. stdout (the CSV) is not touched.

use std::path::PathBuf;

use mzlab_core::error::Result;
use mzlab_core::flow::value_text;
use mzlab_core::json::{Out, Value};
use mzlab_feat::axis::MassAxis;
use mzlab_feat::lrscreen::{centroid_wanted, is_profile, label_reason, LabelCheck, Log};
use mzlab_feat::nominal_hint::{signature, Cuts, Signature};
use mzlab_feat::recipe::Recipe;
use mzlab_ops::run::feat::lr_note::{self, note_of, Note};
use mzlab_ops::run::feat::nominal_note::sentence;

use crate::convert::Notice;

/// One member of the series: how it is called, what the index says and whether its profile scans are centroided.
struct Member {
    name: String,
    /// The column of the table, only where it is not the file name: a sample chosen with `--sample` (`sample_label`), a file with a twin (`told_apart`).
    column: Option<String>,
    note: Note,
    centroid: bool,
    /// The nominal-resolution signature (one more detection, so only for the report, never for the plan).
    signature: Option<Signature>,
}

fn members(
    recipe: &Recipe,
    idxs: &[PathBuf],
    files: &[PathBuf],
    labels: &[String],
    measure: bool,
) -> Vec<Member> {
    idxs.iter()
        .enumerate()
        .filter_map(|(k, idx)| {
            let mut index = crate::open(idx).ok()?;
            // a chosen sample is `FILE@ID` (the identity) with its column apart; a label is `COLUMN@ID`
            let (name, column) = match labels.get(k).map(|l| crate::flow_set::split_sample(l)) {
                Some((c, Some(id))) => (
                    format!(
                        "{}@{id}",
                        files[k]
                            .file_name()
                            .map_or(String::new(), |n| n.to_string_lossy().into_owned())
                    ),
                    Some(c.to_string()),
                ),
                // a file whose name another one has: its label is the whole name of the column
                Some((c, None)) if !c.is_empty() => {
                    (files[k].display().to_string(), Some(c.to_string()))
                }
                _ => (files[k].display().to_string(), None),
            };
            let signature = if measure {
                signature(&mut index, recipe, Cuts::default())
                    .ok()
                    .flatten()
            } else {
                None
            };
            Some(Member {
                column,
                centroid: centroid_wanted(&mut index, recipe),
                note: note_of(recipe, &mut index),
                signature,
                name,
            })
        })
        .collect()
}

/// The label check behind a member's notice (its numbers), when the file is labelled profile but holds sparse ion counts.
fn label_of(x: &Member) -> Option<LabelCheck> {
    let n = x
        .note
        .notices
        .iter()
        .find(|n| n.key == lr_note::LABEL_MISMATCH)?;
    let p = |k: &str| n.params.iter().find(|(q, _)| *q == k).map(|(_, v)| *v);
    Some(LabelCheck {
        profile: p("profile")?,
        scans: p("scans")?,
        probed: p("probed")?,
        points: p("points")?,
        spacings: p("spacings")?,
        runs_pct: p("runs")?,
        fine_pct: p("fine")?,
        short_pct: p("short")?,
        sparse: true,
    })
}

/// Why the centroid switch is what it is for a member: the numbers of the label check, else the share of profile scans.
fn centroid_why(x: &Member) -> String {
    match label_of(x) {
        Some(c) => format!("{}: {}", x.name, label_reason(&c)),
        None if x.note.notices.iter().any(|n| n.key == lr_note::BINS_JOINED) => format!(
            "{}: the MS1 scans keep one point per bin of the detector, so the points of one peak are joined",
            x.name
        ),
        None => format!(
            "{}: {} of {} MS1 scans in profile mode",
            x.name, x.note.profile, x.note.scans
        ),
    }
}

fn num(x: f64) -> String {
    value_text(&Value::Num(x))
}

/// The note that rows are still close after the duplicate merge, with the first pair's numbers: the hint that `dedup_overlap` exists.
pub(crate) fn near_notice(log: &Log) -> Option<Notice> {
    let n = log.near.first()?;
    Some(Notice {
        key: "note.features.nearDup",
        params: vec![
            ("n", log.near.len().to_string()),
            ("mz_a", format!("{:.3}", n.a.0)),
            ("mz_b", format!("{:.3}", n.b.0)),
            ("rt_a", format!("{:.2}", n.a.1)),
            ("rt_b", format!("{:.2}", n.b.1)),
        ],
    })
}

/// A number that may be missing (NaN): `null` then.
fn opt(x: f64) -> String {
    if x.is_finite() {
        num(x)
    } else {
        "null".into()
    }
}

fn share(n: &Note) -> f64 {
    if n.scans == 0 {
        0.0
    } else {
        n.profile as f64 / n.scans as f64
    }
}

/// The recipe of the series in one line: the axis with the numbers of the first file and, on the unit axis, the three switches.
fn recipe_line(recipe: &Recipe, first: Option<&Note>) -> String {
    let line = recipe_base(recipe, first);
    let line = match recipe.screen.mz_offset {
        s if s.is_zero() => line,
        s => format!("{line}, mz_offset={s}"),
    };
    match &recipe.screen.rt_ref {
        None => line,
        Some(s) => format!("{line}, rt_ref={}", mzlab_feat::rtref_align::text(s)),
    }
}

/// The stderr lines of the internal RT reference of one member: the shift and, when it moved nothing, why.
fn rt_ref_lines(name: &str, s: &mzlab_core::rtref::Shift) -> String {
    let mut out = format!("{}\n", s.line(name));
    if let Some(k) = s.warning() {
        let text = crate::error_text::catalog_text(k).unwrap_or_default();
        out += &format!("warning: {name}: {text} ({k})\n");
    }
    out
}

fn recipe_base(recipe: &Recipe, first: Option<&Note>) -> String {
    let (floor, min_height) = first.map_or((recipe.detect.floor, recipe.detect.min_height), |n| {
        (n.floor, n.min_height)
    });
    match recipe.detect.axis {
        MassAxis::Da { defect } => format!(
            "unit resolution (1 Da channels centred on n{defect:+.3}), floor {} counts, minimum height {} counts, centroid={}, recenter={}, dedup={}",
            num(floor),
            num(min_height),
            recipe.screen.centroid.name(),
            recipe.screen.recenter.name(),
            recipe.screen.dedup.name()
        ),
        MassAxis::Ppm => format!(
            "high resolution (ppm axis), floor {} counts, minimum height {} counts",
            num(floor),
            num(min_height)
        ),
    }
}

fn defect_of(recipe: &Recipe) -> f64 {
    match recipe.detect.axis {
        MassAxis::Da { defect } => defect,
        MassAxis::Ppm => 0.0,
    }
}

/// `features-plan/1`: the decision of each member from its index; nothing is detected, except that an `auto:` m/z offset and the `--rt-ref` shift are measured on the index
/// (its evidence is in the plan, and its lines go to stderr as in a run).
pub(crate) fn plan_text(
    recipe: &Recipe,
    idxs: &[PathBuf],
    files: &[PathBuf],
    labels: &[String],
) -> Result<String> {
    let m = members(recipe, idxs, files, labels, false);
    let mut o = Out::default();
    o.raw("{\"schema\":\"features-plan/1\",\"recipe\":")
        .str(&recipe_line(recipe, m.first().map(|x| &x.note)));
    o.raw(",\"members\":[");
    for (k, x) in m.iter().enumerate() {
        o.raw(if k > 0 { "," } else { "" })
            .raw("{\"member\":")
            .str(&x.name);
        column(&mut o, x);
        o.raw(&format!(
            ",\"unit\":{},\"profile_fraction\":{},\"centroid\":{}",
            x.note.unit,
            num(share(&x.note)),
            x.centroid
        ));
        let spec = recipe.screen.mz_offset;
        if !spec.is_zero() {
            let f = spec.resolve(
                &mut crate::idx_open::open(&idxs[k])?,
                recipe.detect.polarity,
            )?;
            crate::said::say(&crate::mz_offset::lines(&x.name, &f));
            o.raw(",").raw(&f.members());
        }
        if let Some(spec) = recipe.screen.rt_ref {
            // measured as the run does: the alignment's m/z window, the polarity and the file's m/z offset
            let mut routes = mzlab_core::routes::Routes::new(crate::idx_open::open(&idxs[k])?);
            routes.pol = recipe.detect.polarity;
            routes.mz_off = match recipe.screen.mz_offset {
                s if s.is_zero() => 0.0,
                s => s.resolve(&mut routes.idx, recipe.detect.polarity)?.da,
            };
            let tol = mzlab_feat::rtref_align::tol(recipe, &spec);
            let sh = routes.rt_shift(spec, tol, 1)?;
            crate::said::say(&rt_ref_lines(&x.name, &sh));
            o.raw(",").raw(&sh.members());
        }
        o.raw("}");
    }
    o.raw("]}\n");
    Ok(o.0)
}

/// `,"column":"..."` of a member whose column is not its file name: the label the column has in the table.
fn column(o: &mut Out, x: &Member) {
    if let Some(c) = &x.column {
        o.raw(",\"column\":").str(c);
    }
}

fn row(o: &mut Out, r: (f64, f64)) {
    o.raw(&format!("{{\"mz\":{},\"rt\":{}}}", num(r.0), num(r.1)));
}

/// The `files` array of the report: one entry per file with what the screening did to it.
fn files_json(o: &mut Out, recipe: &Recipe, m: &[Member], log: &Log, rows: &[usize]) {
    o.raw(",\"files\":[");
    for (k, x) in m.iter().enumerate() {
        let s = log.shifts.get(k);
        o.raw(if k > 0 { "," } else { "" })
            .raw("{\"member\":")
            .str(&x.name);
        column(o, x);
        o.raw(&format!(
            ",\"unit\":{},\"profile_fraction\":{},\"centroided\":{},\"defect\":{},\"mz_shift_da\":{},\"recentred\":{},\"rows\":{}{}",
            x.note.unit,
            num(share(&x.note)),
            x.centroid,
            num(defect_of(recipe)),
            num(s.map_or(0.0, |s| s.mz_da)),
            s.is_some_and(|s| s.applied),
            rows.get(k).copied().unwrap_or(0),
            // only with `--mz-offset`, so the report of a run without it keeps its bytes
            log.offsets
                .get(k)
                .map_or(String::new(), |f| format!(",{}", f.members()))
        ));
        // only with `--rt-ref`: the shift and what the reference showed in this file
        if let Some(sh) = log.rt_refs.get(k) {
            o.raw(",").raw(&sh.members());
        }
        o.raw("}");
    }
}

/// The `merged` array of the report: every row `dedup` dropped, with the rule, its threshold and both rows' numbers.
fn merged_json(o: &mut Out, log: &Log) {
    for (k, g) in log.merged.iter().enumerate() {
        o.raw(if k > 0 { "," } else { "" }).raw("{\"kept\":");
        row(o, g.kept);
        o.raw(",\"dropped\":");
        row(o, g.dropped);
        o.raw(&format!(
            ",\"dmz_da\":{},\"drt_min\":{},\"r\":{},\"rule\":\"{}\",\"overlap\":{},\"overlap_wide\":{},\"shared_files\":{},\"threshold\":{},\"height_kept\":{},\"height_dropped\":{}}}",
            num(g.dmz_da),
            num(g.drt_min),
            opt(g.r),
            g.rule,
            opt(g.overlap),
            opt(g.overlap_wide),
            g.shared,
            num(g.threshold),
            num(g.height.0),
            num(g.height.1)
        ));
    }
}

/// Pairs listed in the `near` array of the report; `near_total` has the count of all of them.
const NEAR_MAX: usize = 20;

/// The `near` array: the pairs still within the dedup window that neither rule merged (the hint that `dedup_overlap` exists), the first `NEAR_MAX`.
fn near_json(o: &mut Out, log: &Log) {
    for (k, g) in log.near.iter().take(NEAR_MAX).enumerate() {
        o.raw(if k > 0 { "," } else { "" }).raw("{\"a\":");
        row(o, g.a);
        o.raw(",\"b\":");
        row(o, g.b);
        o.raw(&format!(
            ",\"dmz_da\":{},\"drt_min\":{},\"r\":{},\"overlap\":{},\"overlap_wide\":{},\"shared_files\":{}}}",
            num(g.dmz_da),
            num(g.drt_min),
            opt(g.r),
            opt(g.overlap),
            opt(g.overlap_wide),
            g.shared
        ));
    }
}

/// A noise level in whole counts, or to six figures when it is under 100.
fn shown(v: f64) -> f64 {
    if v < 100.0 {
        mzlab_core::smallint::rounded_one(v)
    } else {
        v.round()
    }
}

/// The levels measured on the file, with their proof (a value written in the params has no basis and is the user's).
fn measured_levels(
    o: &mut Out,
    recipe: &Recipe,
    choice: &mut impl FnMut(&mut Out, &str, &str, &str),
) {
    let d = &recipe.detect;
    if let Some((mode, sigma, sigmas)) = recipe.floor_basis {
        let why = format!(
            "measured on the noise lump of the intensities (mode {}, width {sigma:.3} decades): the mode plus {sigmas} sigma; every file is measured on its own; set floor in --params to choose",
            shown(mode)
        );
        choice(o, "floor", &d.floor.to_string(), &why);
    }
    if let Some((mode, _)) = recipe.min_height_basis {
        let why = format!(
            "measured: {} times the mode of the noise lump ({}), to two figures, never below {} (a four-hundredth of the highest intensity when that is less); set min_height in --params to choose",
            mzlab_feat::params_height::UNIT_HEIGHT_FACTOR,
            shown(mode),
            mzlab_feat::recipe_lr::LR_MIN_HEIGHT
        );
        choice(o, "min_height", &d.min_height.to_string(), &why);
    }
}

/// The `choices` array of the report: the axis, the centroid switch of each unit-resolution or profile file and what the screening logged by itself.
fn choices_json(o: &mut Out, recipe: &Recipe, m: &[Member], log: &Log) {
    o.raw("],\"choices\":[");
    let mut first = true;
    let mut choice = |o: &mut Out, key: &str, value: &str, reason: &str| {
        o.raw(if first { "" } else { "," })
            .raw("{\"key\":")
            .str(key)
            .raw(",\"value\":")
            .str(value);
        o.raw(",\"reason\":").str(reason).raw("}");
        first = false;
    };
    if let Some(x) = m.first() {
        let why = if x.note.unit {
            format!(
                "{} is unit resolution: 1 Da channels centred on n{:+.3}",
                x.name,
                defect_of(recipe)
            )
        } else {
            format!("{} is high resolution", x.name)
        };
        choice(o, "axis", if x.note.unit { "Da" } else { "ppm" }, &why);
        if recipe.preset == Some("nominal") && !x.note.unit {
            let why = format!("preset nominal ignored: {} is high resolution, the profile applies to the unit axis only", x.name);
            choice(o, "preset", "ignored", &why);
        }
        if x.note.unit {
            // the profile the unit-resolution recipe runs with: `lr` from the data, `nominal` when the user asked for it with the numbers it writes
            let d = &recipe.detect;
            let nominal = recipe.preset == Some("nominal");
            let why = format!(
                "floor {}, min_height {}, min_snr {}, grid_touch {} Da{}",
                d.floor,
                d.min_height,
                d.min_snr,
                d.grid_touch,
                if nominal {
                    "; asked for with {\"preset\": \"nominal\"}"
                } else {
                    "; low-mass products under min_height are dropped and a scattering centroid can split one ion: {\"preset\": \"nominal\"} lowers floor and height and widens the grid merge"
                }
            );
            choice(o, "profile", if nominal { "nominal" } else { "lr" }, &why);
            measured_levels(o, recipe, &mut choice);
        }
    }
    // the signature the `nominal` profile addresses, with its numbers; the profile is the user's choice, so nothing is applied
    for x in m.iter() {
        if let Some(sig) = x.signature.as_ref().filter(|s| s.hint()) {
            choice(
                o,
                "nominal_hint",
                "nominal",
                &format!("{}: {}", x.name, sentence(sig)),
            );
        }
    }
    // a high-resolution file enters only when it is mostly profile or was centroided, so the report of a peak list keeps its bytes
    let screened =
        |x: &&Member| x.note.unit || is_profile(x.note.profile, x.note.scans) || x.centroid;
    for x in m.iter().filter(screened) {
        let why = centroid_why(x);
        choice(o, "centroid", if x.centroid { "on" } else { "off" }, &why);
    }
    // the label-check choice of a file is already said with that file's own numbers above: dropped per file, by its exact reason
    let said: Vec<String> = m
        .iter()
        .filter_map(label_of)
        .map(|c| label_reason(&c))
        .collect();
    for c in log
        .choices
        .iter()
        .filter(|c| !(c.key == "centroid" && said.contains(&c.reason)))
    {
        choice(o, &c.key, &c.value, &c.reason);
    }
}

/// `features-report/1`: `rows` = features detected in each member; the evidence of the recipe holds the shifts, the merged rows and the choices.
pub(crate) fn report_text(
    recipe: &Recipe,
    idxs: &[PathBuf],
    files: &[PathBuf],
    labels: &[String],
    rows: &[usize],
) -> String {
    let m = members(recipe, idxs, files, labels, true);
    let log: Log = recipe
        .screen
        .evidence
        .as_ref()
        .map(|e| e.take())
        .unwrap_or_default();
    for (x, f) in m.iter().zip(&log.offsets) {
        crate::said::say(&crate::mz_offset::lines(&x.name, f));
    }
    for (x, sh) in m.iter().zip(&log.rt_refs) {
        crate::said::say(&rt_ref_lines(&x.name, sh));
    }
    if let Some(n) = near_notice(&log) {
        crate::said::say(&format!("note: {}", crate::error_text::warning(&n)));
    }
    let mut o = Out::default();
    o.raw("{\"schema\":\"features-report/1\",\"recipe\":")
        .str(&recipe_line(recipe, m.first().map(|x| &x.note)));
    files_json(&mut o, recipe, &m, &log, rows);
    o.raw("],\"merged\":[");
    merged_json(&mut o, &log);
    o.raw(&format!("],\"near_total\":{},\"near\":[", log.near.len()));
    near_json(&mut o, &log);
    choices_json(&mut o, recipe, &m, &log);
    o.raw("]}\n");
    o.0
}
