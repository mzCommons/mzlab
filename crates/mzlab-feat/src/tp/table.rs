//! The table of the products (`tptab/1`): for every row the view `tp/2` keeps (formed products, formed and not explained, the parent) the numbers a feature
//! table shows next to the status: m/z, RT, the largest area and height, the time of the maximum, the kinetics as areas along the treatment, and whether the
//! ion is in the t0 and in the blank. It reads the `.mzfeat` and the metadata of the samples and nothing else; it computes no identity.
//!
//! The role of a sample (treated, t0, blank) is read in ONE place, `role_of`: a change of the model of the roles touches only that function.

use crate::sortc::SortC;
use mzlab_core::error::{Error, Result};
use mzlab_core::json::{round, Out};
use mzlab_core::smallint::rounded_one;

use super::*;
use crate::aligned::no_peak;
use crate::samples::Sample;

pub const TABLE_SCHEMA: &str = "tptab/1";

/// What a sample is for the table.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Role {
    /// Treated for this many minutes (> 0).
    Treated(f64),
    T0,
    /// A control that must not show the product: blank or dark.
    Blank,
    /// Treated, with no time.
    Untimed,
    /// Not used (standards, QC, calibration).
    Other,
}

/// The role of a sample: the only reader of `Sample::kind` and `Sample::time_min` for this table.
pub fn role_of(s: &Sample) -> Role {
    match s.kind.as_str() {
        "t0" => Role::T0,
        "blank" | "dark" => Role::Blank,
        "sample" => match s.time_min {
            Some(t) if t > 0.0 => Role::Treated(t),
            Some(_) => Role::T0,
            None => Role::Untimed,
        },
        _ => Role::Other,
    }
}

/// The area of the cell when the file has a peak there, else 0.
pub(crate) fn measured(t: &Aligned, row: usize, file: usize) -> f64 {
    t.measured(row, file).unwrap_or(0.0)
}

fn largest(t: &Aligned, row: usize, files: &[usize]) -> f64 {
    t.largest(row, files.iter().copied())
}

/// `tptab/1` of a table under the samples `s` (one per file). With `rows` (indices of the table) those rows, with the status of the block `tp/2` when the table
/// has one (`null` otherwise); without, the rows of status product, formed and not explained, or parent, in the order of the table, and a table with no
/// block is `error.tpNoBlock`. A row out of the table is `error.badView`.
pub fn table_json(t: &Aligned, s: &[Sample], rows: Option<&[usize]>) -> Result<String> {
    table_json_cond(t, s, rows, None)
}

/// The treated files with their times (in time order), the t0 files and the blank files, from the roles of the samples.
fn files_by_role(roles: &[Role]) -> (Vec<(f64, usize)>, Vec<usize>, Vec<usize>) {
    let mut treated: Vec<(f64, usize)> = roles
        .iter()
        .enumerate()
        .filter_map(|(k, r)| match *r {
            Role::Treated(m) => Some((m, k)),
            _ => None,
        })
        .collect();
    crate::sortc::by(&mut treated, |a, b| a.0.total_cmp(&b.0));
    (
        treated,
        files_of(roles, Role::T0),
        files_of(roles, Role::Blank),
    )
}

fn files_of(roles: &[Role], want: Role) -> Vec<usize> {
    (0..roles.len()).filter(|&k| roles[k] == want).collect()
}

/// `times`, and `untimed` when some treated files have no time.
fn times_json(o: &mut Out, treated: &[(f64, usize)], untimed: usize) {
    o.raw(",\"times\":")
        .floats(&treated.iter().map(|x| x.0).collect::<Vec<_>>());
    if untimed > 0 {
        o.raw(",\"untimed\":").int(untimed as i64);
    }
}

/// The rows of status product, formed and not explained, or parent, in the order of the table.
fn default_rows(t: &Aligned) -> Vec<usize> {
    (0..t.len())
        .filter(|&r| matches!(t.tp.status[r], ST_TP | ST_UNEXPLAINED | ST_PARENT))
        .collect()
}

/// The conditions of a table: the files each one uses and the controls that apply to it.
struct CondCx {
    id: String,
    /// The treated files of the condition, with or without a time.
    own: Vec<usize>,
    /// How many of them have a time.
    timed: usize,
    t0: Vec<usize>,
    blank: Vec<usize>,
}

/// `table_json` with the metadata `samples/1` of the files and what the caller knows of the best hypothesis of each row. With two or more conditions
/// `times` stays the time axis of all the treated files, `series` the areas of the row in every one of them and `time_series` the condition of each; a row's
/// `max_*`, `tmax`, `in_t0` and `in_blank` are the ones of the condition where the row is strongest (ties go to the first condition), and `groups` (`groups/1`)
/// holds the detail of every condition together with `network` (the times of each condition and whether the network read it). With fewer than two conditions
/// the text is the one of `table_json`.
pub fn table_json_cond(
    t: &Aligned,
    s: &[Sample],
    rows: Option<&[usize]>,
    cond: Option<(&[mzlab_core::samples::Sample], &[super::RowInfo])>,
) -> Result<String> {
    table_json_with(t, s, rows, cond, &[])
}

/// `controls` (how many files are t0 and blank) and, when the file keeps it, `scale`: the set of weights that scored the run.
fn controls_json(o: &mut Out, (t0, blank): (usize, usize), scale: Option<(bool, bool)>) {
    o.raw(",\"controls\":{\"t0\":")
        .int(t0 as i64)
        .raw(",\"blank\":")
        .int(blank as i64)
        .raw("}");
    if let Some((structure, ms2)) = scale {
        o.raw(&format!(
            ",\"scale\":{{\"structure\":{structure},\"ms2\":{ms2}}}"
        ));
    }
}

/// The rows asked are in the table; without a list the table needs the block.
fn check_rows(t: &Aligned, rows: Option<&[usize]>, has_block: bool) -> Result<()> {
    if rows.is_none() && !has_block {
        return Err(Error::new("error.tpNoBlock"));
    }
    if rows.is_some_and(|r| r.iter().any(|&x| x >= t.len())) {
        return Err(Error::new("error.badView"));
    }
    Ok(())
}

/// `table_json_cond` with the modification of the rows (`interp_read::changes`, by id): each goes after `blank_ratio`, and a row not in the list has no such key.
pub fn table_json_with(
    t: &Aligned,
    s: &[Sample],
    rows: Option<&[usize]>,
    cond: Option<(&[mzlab_core::samples::Sample], &[super::RowInfo])>,
    changes: &[(u32, String)],
) -> Result<String> {
    let has_block = !t.tp.is_empty() && t.tp.len() == t.len();
    check_rows(t, rows, has_block)?;
    let roles: Vec<Role> = s.iter().map(role_of).collect();
    let (treated, t0, blank) = files_by_role(&roles);
    let tr_files: Vec<usize> = treated.iter().map(|x| x.1).collect();
    let untimed = files_of(&roles, Role::Untimed);
    let every: Vec<usize> = tr_files.iter().chain(&untimed).copied().collect();
    let mut o = Out::default();
    o.raw("{\"schema\":").str(TABLE_SCHEMA).raw(",\"parent\":");
    o.opt(
        (has_block && t.tp.parent_row != NO_PARENT)
            .then(|| f64::from(t.id(t.tp.parent_row as usize))),
    );
    times_json(&mut o, &treated, untimed.len());
    controls_json(
        &mut o,
        (t0.len(), blank.len()),
        t.tp.scale.filter(|_| has_block),
    );
    o.raw(",\"rows\":[");
    let courses = super::tmax::courses(t, s);
    let mut first = true;
    let all = rows.is_none().then(|| default_rows(t));
    let list = rows.or(all.as_deref()).unwrap_or(&[]);
    let fgroups = if has_block {
        super::table_groups::formula_groups(t, list)
    } else {
        Vec::new()
    };
    let conds = match cond {
        Some((cs, _)) if cs.len() == t.n_files => cond_cx(cs, &roles),
        Some(_) => return Err(Error::new("error.badView")),
        None => Vec::new(),
    };
    for &r in list {
        let mut cx = Cx {
            has_block,
            treated: &treated,
            tr_files: &tr_files,
            t0: &t0,
            all_t0: &t0,
            blank: &blank,
            untimed: &untimed,
            own: &every,
            changes,
            courses: &courses,
            fgroup: super::table_groups::group_of(&fgroups, r),
        };
        if let Some(c) = strongest(t, r, &conds) {
            (cx.own, cx.t0, cx.blank) = (&c.own, &c.t0, &c.blank);
        }
        row_json(&mut o, t, r, &cx, first);
        first = false;
    }
    o.raw("]");
    if has_block {
        super::table_groups::groups_json(&mut o, t, &fgroups);
    }
    if let Some((cs, infos)) = cond.filter(|_| !conds.is_empty()) {
        let g = super::groups_json(t, cs, list, infos)?;
        o.raw(",\"groups\":").raw(g.as_deref().unwrap_or("null"));
        let files = |f: fn(&CondCx) -> &[usize], list: &[usize]| -> Vec<&str> {
            let of = |k| conds.iter().find(|c| f(c).contains(k));
            list.iter().map(|k| of(k).map_or("", |c| &c.id)).collect()
        };
        names_json(&mut o, "time_series", &files(|c| &c.own, &tr_files));
        names_json(&mut o, "t0_series", &files(|c| &c.t0, &t0));
        network_json(&mut o, &conds);
    }
    o.raw("}");
    Ok(o.0)
}

/// The condition of each file's role and controls (empty with fewer than two conditions).
fn cond_cx(cs: &[mzlab_core::samples::Sample], roles: &[Role]) -> Vec<CondCx> {
    super::group_conditions(cs)
        .into_iter()
        .map(|mut c| {
            c.files
                .retain(|&f| matches!(roles[f], Role::Treated(_) | Role::Untimed));
            let mut blank: Vec<usize> = c
                .controls
                .blank
                .iter()
                .chain(&c.controls.dark)
                .copied()
                .collect();
            blank.sortc();
            let timed = |f: &&usize| matches!(roles[**f], Role::Treated(_));
            CondCx {
                id: c.id,
                timed: c.files.iter().filter(timed).count(),
                own: c.files,
                t0: c.controls.t0,
                blank,
            }
        })
        .collect()
}

/// The condition where the row has its largest area (the first on a tie), `None` without conditions.
fn strongest<'a>(t: &Aligned, row: usize, conds: &'a [CondCx]) -> Option<&'a CondCx> {
    let mut top: Option<(&CondCx, f64)> = None;
    for c in conds {
        let a = largest(t, row, &c.own);
        if top.is_none_or(|(_, m)| a > m) {
            top = Some((c, a));
        }
    }
    top.map(|x| x.0)
}

/// `"time_series"` and `"t0_series"`: the condition of each treated file and of each t0 (empty for a file in none); no key without files.
fn names_json(o: &mut Out, key: &str, names: &[&str]) {
    for (i, id) in names.iter().enumerate() {
        if i == 0 {
            o.raw(",\"").raw(key).raw("\":[");
        } else {
            o.raw(",");
        }
        o.str(id);
    }
    o.raw(if names.is_empty() { "" } else { "]" });
}

/// `"network"`: the number of treated times of each condition and whether the network read its correlations (it needs at least `NetParams::points`).
fn network_json(o: &mut Out, conds: &[CondCx]) {
    let need = super::NetParams::default().points.max(2);
    o.raw(",\"network\":{\"min_times\":")
        .int(need as i64)
        .raw(",\"conditions\":[");
    for (i, c) in conds.iter().enumerate() {
        let n = c.timed;
        o.raw(if i > 0 { ",{\"id\":" } else { "{\"id\":" })
            .str(&c.id);
        o.raw(",\"times\":")
            .int(n as i64)
            .raw(",\"used\":")
            .raw(if n >= need { "true}" } else { "false}" });
    }
    o.raw("]}");
}

/// The largest area of the row in the control files (time 0, blank), 0 when they show no peak or there are none; `None` when there are and not one
/// measured the row, so nobody knows whether it is there.
fn control(t: &Aligned, row: usize, files: &[usize]) -> Option<f64> {
    let known = |&k: &usize| !t.point(row, k).is_nan();
    (files.is_empty() || files.iter().any(known)).then(|| largest(t, row, files))
}

/// What every row of the table shares: the block flag, the treated files in time order, and the t0 / blank files.
struct Cx<'a> {
    has_block: bool,
    treated: &'a [(f64, usize)],
    tr_files: &'a [usize],
    t0: &'a [usize],
    /// The t0 of every condition, the columns of `t0_areas`.
    all_t0: &'a [usize],
    blank: &'a [usize],
    /// The treated files with no time: they count for the maximum, never for the time course.
    untimed: &'a [usize],
    /// The treated files the row is read in: all of them, or those of its condition (the others are only in `series`).
    own: &'a [usize],
    changes: &'a [(u32, String)],
    /// The series where the parent has a half-life; empty = the rows have no `tmax_over_half_life`.
    courses: &'a [super::tmax::Course],
    /// The group of the row's formula (`formula_groups`), 0 for none.
    fgroup: u32,
}

/// The largest area of the row among the treated files that count and its time: `None` when it is in a file with no time.
fn maximum(t: &Aligned, r: usize, cx: &Cx, series: &[f64]) -> (f64, Option<f64>) {
    let (mut max_a, mut tmax) = (0.0, None);
    for (i, &a) in series.iter().enumerate() {
        if a > max_a && cx.own.contains(&cx.treated[i].1) {
            (max_a, tmax) = (a, Some(cx.treated[i].0));
        }
    }
    for &k in cx.untimed.iter().filter(|k| cx.own.contains(k)) {
        let a = rounded_one(measured(t, r, k));
        if a > max_a {
            (max_a, tmax) = (a, None);
        }
    }
    (max_a, tmax)
}

fn row_json(o: &mut Out, t: &Aligned, r: usize, cx: &Cx, first: bool) {
    let Cx {
        has_block,
        tr_files,
        untimed,
        t0,
        all_t0,
        blank,
        own,
        changes,
        courses,
        fgroup,
        ..
    } = *cx;
    let areas = |files: &[usize]| -> Vec<f64> {
        let area = |&k: &usize| rounded_one(t.point(r, k));
        files.iter().map(area).collect()
    };
    let series = areas(tr_files);
    let (max_a, tmax) = maximum(t, r, cx, &series);
    let max_h = max_height(t, r, own);
    let (m_t0, m_bl) = (control(t, r, t0), control(t, r, blank));
    let n_det = (0..t.n_files).filter(|&k| measured(t, r, k) > 0.0).count();
    o.raw(if first { "{" } else { ",{" });
    o.raw("\"row\":")
        .int(r as i64)
        .raw(",\"id\":")
        .int(i64::from(t.id(r)))
        .raw(",\"mz\":")
        .num(round(t.mz[r], 6))
        .raw(",\"rt\":")
        .num(round(t.rt[r], 3));
    let block = |v: &[u8]| has_block.then(|| f64::from(v[r]));
    o.raw(",\"status\":")
        .opt(block(&t.tp.status))
        .raw(",\"kinship\":")
        .opt(block(&t.tp.kinship));
    o.raw(",\"via\":")
        .opt(block(&t.tp.via))
        .raw(",\"notes\":")
        .opt(block(&t.tp.notes));
    o.raw(",\"n_det\":")
        .int(n_det as i64)
        .raw(",\"max_area\":")
        .num(max_a)
        .raw(",\"max_height\":")
        .num(rounded_one(max_h));
    o.raw(",\"tmax\":").opt(tmax);
    super::tmax::row_json(o, t, r, courses);
    o.raw(",\"in_t0\":")
        .raw(m_t0.map_or("null", |a| if a > 0.0 { "true" } else { "false" }));
    o.raw(",\"in_blank\":")
        .raw(m_bl.map_or("null", |a| if a > 0.0 { "true" } else { "false" }));
    let ratio = |m: Option<f64>| m.filter(|_| max_a > 0.0).map(|a| round(a / max_a, 4));
    o.raw(",\"t0_ratio\":").opt(ratio(m_t0));
    o.raw(",\"blank_ratio\":").opt(ratio(m_bl));
    if let Some((_, c)) = changes.iter().find(|x| x.0 == t.id(r)) {
        o.raw(c);
    }
    o.raw(",\"series\":").floats(&series);
    if !untimed.is_empty() {
        o.raw(",\"untimed_areas\":").floats(&areas(untimed));
    }
    if !all_t0.is_empty() {
        o.raw(",\"t0_areas\":").floats(&areas(all_t0));
    }
    if has_block {
        o.raw(",\"formula_group\":").int(i64::from(fgroup));
        if let Some(b) = t.tp.background_of(r) {
            o.raw(",\"local_evidence\":{\"height\":").num(b.height);
            o.raw(",\"flank_variation\":").num(b.flank_variation);
            o.raw(",\"apex_offset\":").num(b.apex_offset).raw("}");
        }
        o.raw(",\"fit_candidates\":");
        super::candidates::candidates_json(o, t.tp.fit_of(r));
    }
    o.raw("}");
}

/// The largest height of the row among the treated files that count.
fn max_height(t: &Aligned, r: usize, files: &[usize]) -> f64 {
    files.iter().fold(0.0f64, |m, &k| {
        let c = t.cell(r, k);
        if no_peak(t.state[c]) {
            m
        } else {
            m.max(f64::from(t.height[c]))
        }
    })
}
